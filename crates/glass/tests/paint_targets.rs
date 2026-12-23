use std::ffi::c_void;
use std::fs::File;

use sharebhai_glass::{Appearance, Bitmap, Glass, Rect, Surface, Target};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, HDC, SelectObject,
};

struct Dib {
    hdc: HDC,
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl Dib {
    fn new(width: u32, height: u32) -> Dib {
        // SAFETY: a plain memory DC with a 32-bit top-down DIB section selected into it.
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width as i32;
            info.bmiHeader.biHeight = -(height as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(hdc),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                None::<HANDLE>,
                0,
            )
            .unwrap();
            SelectObject(hdc, bitmap.into());
            Dib {
                hdc,
                bitmap,
                bits: bits.cast(),
                width,
                height,
            }
        }
    }

    fn target(&self) -> Target {
        Target {
            hdc: self.hdc.0 as isize,
            bits: self.bits,
            width: self.width,
            height: self.height,
        }
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: the section holds width * height * 4 bytes while `self` lives.
        unsafe {
            std::slice::from_raw_parts(self.bits, self.width as usize * self.height as usize * 4)
        }
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above, and `&mut self` gives exclusive access.
        unsafe {
            std::slice::from_raw_parts_mut(
                self.bits,
                self.width as usize * self.height as usize * 4,
            )
        }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: both handles were created in `new` and are released once.
        unsafe {
            let _ = DeleteDC(self.hdc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn fixture(name: &str) -> Surface {
    let path = format!(
        "{}/tests/fixtures/surfaces/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_reader(File::open(path).unwrap()).unwrap()
}

#[test]
fn painting_into_the_callers_dib_gives_the_same_pixels_as_painting_into_a_bitmap() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let scene = glass.layout(&fixture("peek-text"), 1.5);
    let mut bitmap = Bitmap::empty();
    glass.paint_into(&scene, &mut bitmap);
    let mut dib = Dib::new(bitmap.width, bitmap.height);
    // SAFETY: the DIB outlives the call and matches the scene size.
    unsafe {
        glass
            .paint_to_target(&scene, None, &dib.target(), None)
            .unwrap();
    }
    assert_eq!(dib.bytes(), &bitmap.premul_bgra[..]);
    let _ = dib.bytes_mut();
}

#[test]
fn a_damage_rect_repaints_only_inside_itself() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let scene = glass.layout(&fixture("peek-text"), 1.5);
    let mut bitmap = Bitmap::empty();
    glass.paint_into(&scene, &mut bitmap);
    let mut dib = Dib::new(bitmap.width, bitmap.height);
    dib.bytes_mut().fill(0x5a);
    let damage = Rect::new(300.0, 100.0, 500.0, 200.0);
    // SAFETY: the DIB outlives the call and matches the scene size.
    unsafe {
        glass
            .paint_to_target(&scene, None, &dib.target(), Some(damage))
            .unwrap();
    }
    let w = bitmap.width as usize;
    let mut inside = 0;
    for y in 0..bitmap.height as usize {
        for x in 0..w {
            let got = &dib.bytes()[(y * w + x) * 4..(y * w + x) * 4 + 4];
            let want = &bitmap.premul_bgra[(y * w + x) * 4..(y * w + x) * 4 + 4];
            let in_damage = (300..500).contains(&x) && (100..200).contains(&y);
            if in_damage {
                assert_eq!(got, want, "inside the damage at {x},{y}");
                inside += 1;
            } else {
                assert_eq!(got, [0x5a; 4], "outside the damage at {x},{y}");
            }
        }
    }
    assert_eq!(inside, 200 * 100);
}

#[test]
fn a_morph_frame_at_the_full_shape_matches_the_normal_frame() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let surface = fixture("peek-text");
    let scene = glass.layout(&surface, 1.5);
    let shape = glass.shell_shape(&surface);
    let mut normal = Bitmap::empty();
    glass.paint_into(&scene, &mut normal);
    let mut morph = Bitmap::empty();
    glass.paint_into_morph(&scene, shape, &mut morph);
    assert_eq!((morph.width, morph.height), (normal.width, normal.height));
    let worst = morph
        .premul_bgra
        .iter()
        .zip(&normal.premul_bgra)
        .map(|(a, b)| (*a as i32 - *b as i32).abs())
        .max()
        .unwrap();
    assert!(worst <= 2, "worst {worst}");
}

#[test]
fn a_morph_frame_clips_the_content_to_the_shell_it_draws() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let surface = fixture("peek-text");
    let scene = glass.layout(&surface, 1.5);
    let mut shape = glass.shell_shape(&surface);
    shape.height = 60.0;
    let mut with_content = Bitmap::empty();
    glass.paint_into_morph(&scene, shape, &mut with_content);
    let mut only_shell = scene.clone();
    only_shell
        .ops
        .retain(|op| matches!(op, sharebhai_glass::DrawOp::Shell { .. }));
    let mut empty = Bitmap::empty();
    glass.paint_into_morph(&only_shell, shape, &mut empty);
    let w = with_content.width as usize;
    let below = ((scene.shell.y0 + shape.height) * 1.5).ceil() as usize + 2;
    let a = &with_content.premul_bgra[below * w * 4..];
    let b = &empty.premul_bgra[below * w * 4..];
    assert_eq!(a, b);
}

#[test]
fn a_smaller_morph_shape_draws_a_different_frame() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let surface = fixture("peek-text");
    let scene = glass.layout(&surface, 1.5);
    let shape = glass.shell_shape(&surface);
    let mut out = Bitmap::empty();
    glass.paint_into_morph(&scene, shape, &mut out);
    let mut small = shape;
    small.height = 100.0;
    let mut out_small = Bitmap::empty();
    glass.paint_into_morph(&scene, small, &mut out_small);
    assert_ne!(out.premul_bgra, out_small.premul_bgra);
}
