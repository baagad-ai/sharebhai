use std::ffi::c_void;
use std::fs::File;

use sharebhai_glass::{Appearance, Glass, StripState, StripView, Surface, Target};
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

    #[allow(dead_code, reason = "used by some tests")]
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

fn strip(items: usize) -> StripView {
    let path = format!(
        "{}/tests/fixtures/strip-views.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let all: serde_json::Value = serde_json::from_reader(File::open(path).unwrap()).unwrap();
    let Surface::Strip(mut view) = serde_json::from_value(all["strip"].clone()).unwrap() else {
        panic!("the strip fixture is a strip")
    };
    let template = view.cards.clone();
    view.cards = (0..items)
        .map(|i| {
            let mut card = template[i % template.len()].clone();
            card.item_id = i as u64 + 1;
            card
        })
        .collect();
    view
}

#[test]
fn laying_out_two_thousand_items_costs_the_same_as_laying_out_twenty() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let few = glass.layout_strip(&strip(20), StripState::default(), 1.5);
    let many = glass.layout_strip(&strip(2000), StripState::default(), 1.5);
    assert_eq!(few.scene.ops.len(), many.scene.ops.len());
    assert_eq!(few.visible, many.visible);
    assert!(many.visible.len() <= 6, "{:?}", many.visible);
}

#[test]
fn scrolling_moves_the_window_and_the_card_cache_stays_bounded() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let view = strip(2000);
    let first = glass.layout_strip(&view, StripState::default(), 1.0);
    let mut x = 0.0;
    while x < first.max_scroll {
        let s = glass.layout_strip(&view, StripState::scrolled(x), 1.0);
        assert!(s.visible.len() <= 7);
        assert!(s.visible.start <= (x / 245.0) as usize);
        x += 300.0;
    }
    assert!(
        glass.cached_strip_cards() <= 256,
        "{}",
        glass.cached_strip_cards()
    );
    let end = glass.layout_strip(&view, StripState::scrolled(1e9), 1.0);
    assert_eq!(end.scroll_x, end.max_scroll);
    assert_eq!(end.visible.end, 2000);
}

#[test]
fn laying_out_the_same_frame_again_reuses_the_cached_cards() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let view = strip(2000);
    let a = glass.layout_strip(&view, StripState::scrolled(500.0), 1.5);
    let cached = glass.cached_strip_cards();
    let b = glass.layout_strip(&view, StripState::scrolled(500.0), 1.5);
    assert_eq!(glass.cached_strip_cards(), cached);
    assert_eq!(a.scene, b.scene);
}

#[test]
fn a_scroll_frame_painted_with_damage_equals_a_full_frame_at_that_scroll() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let view = strip(2000);
    let open = glass.layout_strip(&view, StripState::default(), 1.5);
    let (w, h) = open.scene.device_size();
    let incremental = Dib::new(w, h);
    // SAFETY: the DIB and its DC outlive the calls and match the scene size.
    unsafe {
        glass
            .paint_to_target(&open.scene, None, &incremental.target(), None)
            .unwrap();
    }
    let scrolled = glass.layout_strip(&view, StripState::scrolled(733.0), 1.5);
    // SAFETY: as above.
    unsafe {
        glass
            .paint_to_target(
                &scrolled.scene,
                None,
                &incremental.target(),
                Some(scrolled.feed_damage()),
            )
            .unwrap();
    }
    let mut fresh = Glass::new(Appearance::default()).unwrap();
    let again = fresh.layout_strip(&view, StripState::scrolled(733.0), 1.5);
    let full = Dib::new(w, h);
    // SAFETY: as above.
    unsafe {
        fresh
            .paint_to_target(&again.scene, None, &full.target(), None)
            .unwrap();
    }
    let differing = incremental
        .bytes()
        .iter()
        .zip(full.bytes())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "{differing} bytes differ");
}

#[test]
fn cards_scrolled_under_the_edge_do_not_paint_outside_the_feed() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let mut view = strip(2000);
    let at = glass.layout_strip(&view, StripState::scrolled(120.0), 1.0);
    view.cards.clear();
    let bare = glass.layout_strip(&view, StripState::default(), 1.0);
    let (w, h) = at.scene.device_size();
    let a = Dib::new(w, h);
    let b = Dib::new(w, h);
    // SAFETY: the DIBs and their DCs outlive the calls and match the scene size.
    unsafe {
        glass
            .paint_to_target(&at.scene, None, &a.target(), None)
            .unwrap();
        glass
            .paint_to_target(&bare.scene, None, &b.target(), None)
            .unwrap();
    }
    let feed = at.feed.device(1.0);
    let row = (feed.y0 as usize + 40) * w as usize * 4;
    let left = (at.scene.shell.x0 + 2.0) as usize * 4;
    let edge = feed.x0 as usize * 4;
    assert_eq!(
        &a.bytes()[row + left..row + edge],
        &b.bytes()[row + left..row + edge]
    );
}

#[test]
fn releasing_the_strip_caches_empties_the_card_and_thumbnail_caches() {
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let view = strip(40);
    glass
        .set_thumbnail(2, include_bytes!("fixtures/thumb-cafe.png"))
        .unwrap();
    glass.layout_strip(&view, StripState::scrolled(0.0), 1.5);
    assert!(glass.cached_strip_cards() > 0);
    assert!(glass.thumbnail_stats().encoded_bytes > 0);
    glass.release_strip_caches();
    assert_eq!(glass.cached_strip_cards(), 0);
    let stats = glass.thumbnail_stats();
    assert_eq!(stats.encoded_bytes, 0);
    assert_eq!(stats.scaled_bytes, 0);
}
