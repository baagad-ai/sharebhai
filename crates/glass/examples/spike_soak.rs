use std::fs::File;

use sharebhai_glass::{Appearance, Glass, Surface};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::GetCurrentProcess;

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

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("fixtures dir");
    let frames: usize = args.next().expect("frames").parse().unwrap();
    let scale: f64 = args.next().expect("scale").parse().unwrap();
    let names: Vec<String> = args.collect();
    let surfaces: Vec<Surface> = names
        .iter()
        .map(|n| serde_json::from_reader(File::open(format!("{dir}/{n}.json")).unwrap()).unwrap())
        .collect();
    let mut glass = Glass::new(Appearance::default()).unwrap();
    let mut bmp = sharebhai_glass::Bitmap::empty();
    println!("start {:.2} MB", private_mb());
    for i in 0..frames {
        let surface = &surfaces[i % surfaces.len()];
        let scene = glass.layout(surface, scale);
        glass.paint_into(&scene, &mut bmp);
        assert!(bmp.width > 0);
        if i % 2000 == 1999 || i == 99 || i == 499 {
            println!("frame {:>6}: {:.2} MB", i + 1, private_mb());
        }
    }
}
