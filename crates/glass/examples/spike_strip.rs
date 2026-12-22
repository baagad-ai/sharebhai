use std::ffi::c_void;
use std::fs::File;

use sharebhai_glass::{Appearance, DrawOp, Glass, StripState, StripView, Surface, Target};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    SelectObject,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};
use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;

fn cycles() -> u64 {
    let mut c = 0u64;
    // SAFETY: `c` is a valid out pointer for the current thread's cycle counter.
    unsafe {
        let _ = QueryThreadCycleTime(GetCurrentThread(), &mut c);
    }
    c
}

fn private_mb() -> f64 {
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    // SAFETY: `c` is a correctly sized out struct for GetProcessMemoryInfo.
    unsafe {
        let _ = GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        );
    }
    c.PrivateUsage as f64 / 1024.0 / 1024.0
}

fn stats(label: &str, laps: &mut [f64]) {
    laps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |p: f64| laps[((laps.len() - 1) as f64 * p).round() as usize];
    println!(
        "{label:<34} Mcycles min {:6.2} median {:6.2} p95 {:6.2}",
        laps[0],
        at(0.5),
        at(0.95)
    );
}

type OpTest = dyn Fn(&DrawOp) -> bool;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("strip-views.json");
    let scale: f64 = args.next().expect("scale").parse().unwrap();
    let items: usize = args.next().expect("items").parse().unwrap();
    let frames: usize = args.next().expect("frames").parse().unwrap();
    let thumb = std::fs::read(args.next().expect("thumbnail png")).unwrap();
    let all: serde_json::Value = serde_json::from_reader(File::open(path).unwrap()).unwrap();
    let surface: Surface = serde_json::from_value(all["strip"].clone()).unwrap();
    let Surface::Strip(base) = surface else {
        panic!("the strip fixture is a strip")
    };
    let mut view: StripView = base.clone();
    let template = base.cards.clone();
    view.cards = (0..items)
        .map(|i| {
            let mut card = template[i % template.len()].clone();
            card.item_id = i as u64 + 1;
            if card.thumb.is_some() {
                card.thumb = Some(100 + i as u64);
            }
            card
        })
        .collect();

    let mut glass = Glass::new(Appearance::default()).unwrap();
    let feed = |glass: &mut Glass| {
        for id in glass.take_missing_thumbnails() {
            glass.set_thumbnail(id, &thumb).unwrap();
        }
    };
    let closed = {
        let rest: Surface = serde_json::from_str(
            r#"{"surface":"rest","view":{"lead":{"kind":"bhai","state":"rest"},"text":"Ready","tone":"normal","right":"none","rotates":false,"transfer":false,"error":false}}"#,
        )
        .unwrap();
        let scene = glass.layout(&rest, scale);
        let mut bmp = sharebhai_glass::Bitmap::empty();
        for _ in 0..20 {
            glass.paint_into(&scene, &mut bmp);
        }
        private_mb()
    };

    let first = glass.layout_strip(&view, StripState::default(), scale);
    let (w, h) = first.scene.device_size();
    // SAFETY: a plain memory DC with a 32-bit top-down DIB section selected into it, alive to the end of main.
    let (hdc, bits) = unsafe {
        let hdc = CreateCompatibleDC(None);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w as i32;
        info.bmiHeader.biHeight = -(h as i32);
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
        (hdc, bits.cast::<u8>())
    };
    let target = Target {
        hdc: hdc.0 as isize,
        bits,
        width: w,
        height: h,
    };
    let mega = |c: u64| c as f64 / 1e6;

    let t0 = cycles();
    let cold = glass.layout_strip(&view, StripState::default(), scale);
    // SAFETY: the DIB and its DC outlive the call and match the scene size.
    unsafe {
        glass
            .paint_to_target(&cold.scene, None, &target, None)
            .unwrap()
    };
    println!(
        "strip open, cold (layout+paint)    Mcycles {:.2}  scene ops {}  cached cards {}",
        mega(cycles() - t0),
        cold.scene.ops.len(),
        cold.visible.len()
    );

    let mut open = Vec::new();
    let mut open_layout = Vec::new();
    for _ in 0..frames {
        let a = cycles();
        let s = glass.layout_strip(&view, StripState::default(), scale);
        let b = cycles();
        // SAFETY: as above.
        unsafe {
            glass
                .paint_to_target(&s.scene, None, &target, None)
                .unwrap()
        };
        let c = cycles();
        open_layout.push(mega(b - a));
        open.push(mega(c - a));
    }
    stats("strip open, warm (layout+paint)", &mut open);
    stats("  of which layout", &mut open_layout);

    let before = glass.thumbnail_stats();
    let mut total = Vec::new();
    let mut lay = Vec::new();
    let mut paint = Vec::new();
    let max = cold.max_scroll;
    let mut x = 0.0;
    let mut dir = 1.0;
    for _ in 0..frames.max(600) {
        x += 7.0 * dir;
        if !(0.0..=max).contains(&x) {
            dir = -dir;
            x = x.clamp(0.0, max);
        }
        let a = cycles();
        let s = glass.layout_strip(&view, StripState::scrolled(x), scale);
        let b = cycles();
        // SAFETY: as above.
        unsafe {
            glass
                .paint_to_target(&s.scene, None, &target, Some(s.feed_damage()))
                .unwrap()
        };
        let c = cycles();
        feed(&mut glass);
        lay.push(mega(b - a));
        paint.push(mega(c - b));
        total.push(mega(c - a));
    }
    stats("scroll frame (layout+paint)", &mut total);
    stats("  of which layout", &mut lay);
    stats("  of which paint", &mut paint);

    let scrolled = glass.thumbnail_stats();
    let draws = |a: sharebhai_glass::thumbs::ThumbStats, b: sharebhai_glass::thumbs::ThumbStats| {
        let hits = (b.hits - a.hits) as f64;
        let all = hits + (b.scaled_builds - a.scaled_builds) as f64 + (b.absent - a.absent) as f64;
        100.0 * hits / all.max(1.0)
    };
    println!(
        "thumbnail hit rate while scrolling {:.1}% (absent draws {}, scaled builds {})",
        draws(before, scrolled),
        scrolled.absent - before.absent,
        scrolled.scaled_builds - before.scaled_builds
    );
    let sample = glass.layout_strip(&view, StripState::scrolled(733.0), scale);
    let damage = sample.feed_damage();
    let time = |glass: &mut Glass, keep: &dyn Fn(&DrawOp) -> bool| {
        let mut scene = sample.scene.clone();
        scene
            .ops
            .retain(|o| matches!(o, DrawOp::Shell { .. }) || keep(o));
        let mut laps = Vec::new();
        for _ in 0..40 {
            let a = cycles();
            // SAFETY: as above.
            unsafe {
                glass
                    .paint_to_target(&scene, None, &target, Some(damage))
                    .unwrap()
            };
            laps.push(mega(cycles() - a));
        }
        laps.sort_by(|a, b| a.partial_cmp(b).unwrap());
        laps[laps.len() / 2]
    };
    let base = time(&mut glass, &|_| false);
    let kinds: [(&str, &OpTest); 8] = [
        ("text", &|o| matches!(o, DrawOp::Text { .. })),
        ("icon", &|o| matches!(o, DrawOp::Icon { .. })),
        ("button", &|o| matches!(o, DrawOp::Button { .. })),
        ("panel", &|o| matches!(o, DrawOp::Panel { .. })),
        ("shape", &|o| matches!(o, DrawOp::Shape { .. })),
        ("thumb", &|o| matches!(o, DrawOp::Thumb { .. })),
        ("bhai", &|o| matches!(o, DrawOp::Bhai { .. })),
        ("progress", &|o| matches!(o, DrawOp::Progress { .. })),
    ];
    print!("paint by op kind, median Mcycles over empty {base:.2}:");
    for (name, keep) in kinds {
        let n = sample.scene.ops.iter().filter(|o| keep(o)).count();
        print!(" {name}x{n} {:.2}", time(&mut glass, keep) - base);
    }
    println!();
    let mut swept = 0.0;
    let mut x = 0.0;
    while x < max {
        let s = glass.layout_strip(&view, StripState::scrolled(x), scale);
        // SAFETY: as above.
        unsafe {
            glass
                .paint_to_target(&s.scene, None, &target, Some(s.feed_damage()))
                .unwrap()
        };
        feed(&mut glass);
        x += 245.0;
        swept += 1.0;
    }
    let end = glass.thumbnail_stats();
    println!(
        "thumbnail caches after the sweep: encoded {:.1} MB, scaled {:.1} MB; sweep hit rate {:.1}%",
        end.encoded_bytes as f64 / 1048576.0,
        end.scaled_bytes as f64 / 1048576.0,
        draws(scrolled, end)
    );
    println!(
        "private MB: closed {closed:.1}, strip open on {items} items (after sweeping all {swept} pages) {:.1}",
        private_mb()
    );
}
