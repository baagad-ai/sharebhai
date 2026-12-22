use super::geom::PxRect;

pub const CATCH: u32 = 0x0100_0000;

pub struct Scene<'a> {
    pub pixels: &'a [u32],
    pub width: usize,
    pub rect: PxRect,
}

fn changed_span(dst: &[u32], want: &[u32]) -> Option<(usize, usize)> {
    let first = dst.iter().zip(want).position(|(a, b)| a != b)?;
    let last = dst.iter().zip(want).rposition(|(a, b)| a != b)?;
    Some((first, last + 1))
}

pub fn write(
    dst: &mut [u32],
    stride: usize,
    bounds: PxRect,
    scene: Option<&Scene<'_>>,
    catch: Option<PxRect>,
    touched: PxRect,
) -> (Option<PxRect>, PxRect) {
    let new_scene = scene.map(|s| s.rect.clamp_to(bounds)).unwrap_or_default();
    let new_catch = catch.map(|c| c.clamp_to(bounds)).unwrap_or_default();
    let region = touched.union(new_scene).union(new_catch);
    if region.is_empty() {
        return (None, new_scene.union(new_catch));
    }
    let width = region.width() as usize;
    let mut want = vec![0u32; width];
    let mut dirty: Option<PxRect> = None;
    for y in region.top..region.bottom {
        want.fill(0);
        if new_catch.contains(new_catch.left, y) {
            let from = (new_catch.left - region.left) as usize;
            let to = (new_catch.right - region.left) as usize;
            want[from..to].fill(CATCH);
        }
        if let Some(s) = scene
            && new_scene.contains(new_scene.left, y)
        {
            let row = (y - s.rect.top) as usize * s.width;
            let skip = (new_scene.left - s.rect.left) as usize;
            let n = new_scene.width() as usize;
            let from = (new_scene.left - region.left) as usize;
            for (w, p) in want[from..from + n]
                .iter_mut()
                .zip(&s.pixels[row + skip..row + skip + n])
            {
                if *p != 0 {
                    *w = *p;
                }
            }
        }
        let at = y as usize * stride + region.left as usize;
        let row = &mut dst[at..at + width];
        if let Some((a, b)) = changed_span(row, &want) {
            row[a..b].copy_from_slice(&want[a..b]);
            let px = PxRect::new(region.left + a as i32, y, region.left + b as i32, y + 1);
            dirty = Some(dirty.map_or(px, |d| d.union(px)));
        }
    }
    (dirty, new_scene.union(new_catch))
}

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ULW_ALPHA, UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect,
};

pub struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub width: i32,
    pub height: i32,
}

impl Dib {
    pub fn new(width: i32, height: i32) -> windows::core::Result<Dib> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: the DC and DIB section are owned by the Dib and released in Drop.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(dc, bmp.into());
            Ok(Dib {
                dc,
                bmp,
                old,
                bits: bits as *mut u32,
                width,
                height,
            })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the DIB section holds width * height 32-bit pixels for the life of self.
        unsafe {
            std::slice::from_raw_parts_mut(self.bits, self.width as usize * self.height as usize)
        }
    }

    pub fn pixels_ref(&self) -> &[u32] {
        // SAFETY: the DIB section holds width * height 32-bit pixels for the life of self.
        unsafe { std::slice::from_raw_parts(self.bits, self.width as usize * self.height as usize) }
    }

    pub fn target(&self) -> sharebhai_glass::Target {
        sharebhai_glass::Target {
            hdc: self.dc.0 as isize,
            bits: self.bits.cast(),
            width: self.width as u32,
            height: self.height as u32,
        }
    }

    pub fn bounds(&self) -> PxRect {
        PxRect::new(0, 0, self.width, self.height)
    }

    pub fn show(&self, hwnd: HWND, at: (i32, i32), dirty: Option<PxRect>) {
        let dst = POINT { x: at.0, y: at.1 };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let rc = dirty.map(|d| windows::Win32::Foundation::RECT {
            left: d.left,
            top: d.top,
            right: d.right,
            bottom: d.bottom,
        });
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: HDC::default(),
            pptDst: &dst,
            psize: &size,
            hdcSrc: self.dc,
            pptSrc: &src,
            crKey: COLORREF(0),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: rc.as_ref().map_or(std::ptr::null(), |r| r as *const _),
        };
        // SAFETY: every pointer in info refers to a local that lives across the call.
        let _ = unsafe { UpdateLayeredWindowIndirect(hwnd, &info) };
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: restores the DC's original bitmap, then frees what this Dib created.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRIDE: usize = 8;
    const BOUNDS: PxRect = PxRect {
        left: 0,
        top: 0,
        right: 8,
        bottom: 6,
    };

    fn scene(px: &[u32], w: usize, at: PxRect) -> Scene<'_> {
        Scene {
            pixels: px,
            width: w,
            rect: at,
        }
    }

    fn put(
        dst: &mut [u32],
        s: Option<&Scene<'_>>,
        catch: Option<PxRect>,
        touched: PxRect,
    ) -> (Option<PxRect>, PxRect) {
        write(dst, STRIDE, BOUNDS, s, catch, touched)
    }

    #[test]
    fn the_first_write_dirties_only_what_the_scene_covers() {
        let mut dst = vec![0u32; STRIDE * 6];
        let px = [0xff00_0001; 6];
        let s = scene(&px, 3, PxRect::new(2, 1, 5, 3));
        let (dirty, touched) = put(&mut dst, Some(&s), None, PxRect::default());
        assert_eq!(dirty, Some(PxRect::new(2, 1, 5, 3)));
        assert_eq!(touched, PxRect::new(2, 1, 5, 3));
        assert_eq!(dst[STRIDE + 2], 0xff00_0001);
    }

    #[test]
    fn an_identical_frame_is_clean() {
        let mut dst = vec![0u32; STRIDE * 6];
        let px = [7u32; 6];
        let s = scene(&px, 3, PxRect::new(0, 0, 3, 2));
        let (_, touched) = put(&mut dst, Some(&s), None, PxRect::default());
        let (dirty, _) = put(&mut dst, Some(&s), None, touched);
        assert_eq!(dirty, None);
    }

    #[test]
    fn one_changed_pixel_is_a_one_pixel_dirty_rect() {
        let mut dst = vec![0u32; STRIDE * 6];
        let mut px = [7u32; 6];
        let a = scene(&px, 3, PxRect::new(0, 0, 3, 2));
        let (_, touched) = put(&mut dst, Some(&a), None, PxRect::default());
        px[4] = 9;
        let b = scene(&px, 3, PxRect::new(0, 0, 3, 2));
        let (dirty, _) = put(&mut dst, Some(&b), None, touched);
        assert_eq!(dirty, Some(PxRect::new(1, 1, 2, 2)));
    }

    #[test]
    fn a_smaller_scene_clears_the_old_pixels() {
        let mut dst = vec![0u32; STRIDE * 6];
        let big = [7u32; 12];
        let a = scene(&big, 4, PxRect::new(0, 0, 4, 3));
        let (_, touched) = put(&mut dst, Some(&a), None, PxRect::default());
        let small = [7u32; 2];
        let b = scene(&small, 2, PxRect::new(0, 0, 2, 1));
        let (dirty, _) = put(&mut dst, Some(&b), None, touched);
        assert_eq!(dirty, Some(PxRect::new(0, 0, 4, 3)));
        assert_eq!(dst[STRIDE * 2 + 3], 0);
    }

    #[test]
    fn arming_paints_the_catcher_only_where_nothing_is_drawn() {
        let mut dst = vec![0u32; STRIDE * 6];
        let px = [7u32; 2];
        let s = scene(&px, 2, PxRect::new(0, 0, 2, 1));
        let zone = PxRect::new(0, 0, 4, 2);
        let (dirty, touched) = put(&mut dst, Some(&s), Some(zone), PxRect::default());
        assert_eq!(dirty, Some(PxRect::new(0, 0, 4, 2)));
        assert_eq!(dst[0], 7);
        assert_eq!(dst[2], CATCH);
        let (off, _) = put(&mut dst, Some(&s), None, touched);
        assert_eq!(off, Some(PxRect::new(0, 0, 4, 2)));
        assert_eq!(dst[2], 0);
    }

    #[test]
    fn a_scene_outside_the_window_is_clipped() {
        let mut dst = vec![0u32; STRIDE * 6];
        let px = [7u32; 4];
        let s = scene(&px, 2, PxRect::new(7, 5, 9, 7));
        let (dirty, _) = put(&mut dst, Some(&s), None, PxRect::default());
        assert_eq!(dirty, Some(PxRect::new(7, 5, 8, 6)));
    }
}
