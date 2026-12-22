use std::fs::File;
use std::time::Instant;

use sharebhai_glass::{Appearance, Glass, Surface};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};
use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;

fn cycles() -> u64 {
    let mut c = 0u64;
    // SAFETY: the pseudo handle of the current thread is always valid and `c` is a valid out pointer.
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

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn load(dir: &str, name: &str) -> Surface {
    serde_json::from_reader(File::open(format!("{dir}/{name}.json")).unwrap()).unwrap()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("fixtures dir");
    let names: Vec<String> = args.collect();
    let mut frames = 0;
    let start = private_mb();
    let t = Instant::now();
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let new_ms = t.elapsed().as_secs_f64() * 1000.0;
    let after_new = private_mb();
    println!("process private memory at start: {start:.1} MB");
    println!(
        "after Glass::new (Direct2D, DirectWrite, 5 fonts): {after_new:.1} MB ({new_ms:.1} ms)"
    );

    let mut after_first = 0.0;
    let mut bmp = sharebhai_glass::Bitmap::empty();
    for scale in [1.0, 1.5] {
        for name in &names {
            let surface = load(&dir, name);
            let t = Instant::now();
            let scene = glass.layout(&surface, scale);
            glass.paint_into(&scene, &mut bmp);
            let cold = t.elapsed().as_secs_f64() * 1000.0;
            assert!(bmp.width > 0);
            if after_first == 0.0 {
                after_first = private_mb();
            }
            let mut laps = Vec::new();
            let mut cyc: Vec<(u64, f64)> = Vec::new();
            for _ in 0..300 {
                let c0 = cycles();
                let t = Instant::now();
                let scene = glass.layout(&surface, scale);
                glass.paint_into(&scene, &mut bmp);
                let wall = t.elapsed().as_secs_f64() * 1000.0;
                cyc.push((cycles() - c0, wall));
                laps.push(wall);
                assert!(bmp.width > 0);
                frames += 1;
            }
            let mut mc: Vec<f64> = cyc.iter().map(|c| c.0 as f64 / 1.0e6).collect();
            mc.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "scale {scale} {name:<15} Mcycles/frame min {:6.2} median {:6.2} p95 {:6.2}",
                mc[0],
                percentile(&mc, 0.5),
                percentile(&mc, 0.95)
            );
            laps.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "scale {scale} {name:<15} first {cold:7.1} ms | warm median {:5.2} p95 {:5.2} max {:5.2} ms",
                percentile(&laps, 0.5),
                percentile(&laps, 0.95),
                laps[laps.len() - 1]
            );
        }
    }
    println!("after the first frame: {after_first:.1} MB");
    println!(
        "after {frames} frames at two scales: {:.1} MB",
        private_mb()
    );
}
