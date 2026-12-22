use std::ffi::c_void;
use std::fs::File;
use std::time::Instant;

use sharebhai_glass::{Appearance, Bitmap, Glass, Surface, Target};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    SelectObject,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::GetCurrentProcess;

fn faults() -> u32 {
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    // SAFETY: `c` is a correctly sized out struct for GetProcessMemoryInfo.
    unsafe {
        let _ = GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        );
    }
    c.PageFaultCount
}

fn load(dir: &str, name: &str) -> Surface {
    serde_json::from_reader(File::open(format!("{dir}/{name}.json")).unwrap()).unwrap()
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn report(label: &str, laps: &mut [f64], faults: u32) {
    laps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "{label:<34} median {:5.2} p95 {:5.2} max {:5.2} ms  page faults/frame {:.1}",
        pct(laps, 0.5),
        pct(laps, 0.95),
        laps[laps.len() - 1],
        faults as f64 / laps.len() as f64
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("fixtures dir");
    let scale: f64 = args.next().expect("scale").parse().unwrap();
    let names: Vec<String> = args.collect();
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let rest = load(&dir, "rest");
    let rest_shape = glass.shell_shape(&rest);
    let mut bmp = Bitmap::empty();
    for name in &names {
        let surface = load(&dir, name);
        let scene = glass.layout(&surface, scale);
        let to = glass.shell_shape(&surface);
        let rest_scene = glass.layout(&rest, scale);

        let (w, h) = scene.device_size();
        // SAFETY: a plain memory DC with a 32-bit top-down DIB section selected into it, kept alive to the end of the loop body.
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

        for _ in 0..3 {
            glass.paint_into(&rest_scene, &mut bmp);
            glass.paint_into(&scene, &mut bmp);
        }

        let mut laps = Vec::new();
        let f0 = faults();
        for _ in 0..60 {
            for step in 0..=24 {
                let shape = rest_shape.lerp(to, step as f64 / 24.0);
                let t = Instant::now();
                glass.paint_into_morph(&scene, shape, &mut bmp);
                laps.push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        report(&format!("{name} morph (Bitmap)"), &mut laps, faults() - f0);

        let mut laps = Vec::new();
        let f0 = faults();
        for _ in 0..60 {
            for step in 0..=24 {
                let shape = rest_shape.lerp(to, step as f64 / 24.0);
                let t = Instant::now();
                // SAFETY: the DIB and its DC outlive the call and match the scene size.
                unsafe {
                    glass
                        .paint_to_target(&scene, Some(shape), &target, None)
                        .unwrap();
                }
                laps.push(t.elapsed().as_secs_f64() * 1000.0);
            }
        }
        report(&format!("{name} morph (target)"), &mut laps, faults() - f0);

        let mut laps = Vec::new();
        let f0 = faults();
        for _ in 0..200 {
            glass.paint_into(&rest_scene, &mut bmp);
            let t = Instant::now();
            glass.paint_into(&scene, &mut bmp);
            laps.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        report(
            &format!("{name} switch from rest (Bitmap)"),
            &mut laps,
            faults() - f0,
        );

        let mut laps = Vec::new();
        let f0 = faults();
        for _ in 0..200 {
            let t = Instant::now();
            // SAFETY: as above.
            unsafe {
                glass.paint_to_target(&scene, None, &target, None).unwrap();
            }
            laps.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        report(&format!("{name} static (target)"), &mut laps, faults() - f0);
    }
}
