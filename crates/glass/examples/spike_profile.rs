use std::fs::File;
use std::time::Instant;

use sharebhai_glass::{Appearance, DrawOp, Glass, Scene, Surface};

fn kind(op: &DrawOp) -> &'static str {
    match op {
        DrawOp::Shell { .. } => "shell",
        DrawOp::Bhai { .. } => "bhai",
        DrawOp::Text { .. } => "text",
        DrawOp::Icon { .. } => "icon",
        DrawOp::Button { .. } => "button",
        DrawOp::Panel { .. } => "panel",
        DrawOp::Target { .. } => "target",
        DrawOp::Progress { .. } => "progress",
        DrawOp::Thumb { .. } => "thumb",
        DrawOp::Chip { .. } => "chip",
        DrawOp::Highlight { .. } => "highlight",
        DrawOp::Shape { .. } => "shape",
        DrawOp::Clip { .. } => "clip",
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[0]
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("fixtures dir");
    let scale: f64 = args.next().expect("scale").parse().unwrap();
    let names: Vec<String> = args.collect();
    let mut glass = Glass::new(Appearance::default()).unwrap();
    for name in names {
        let surface: Surface =
            serde_json::from_reader(File::open(format!("{dir}/{name}.json")).unwrap()).unwrap();
        let full = glass.layout(&surface, scale);
        let mut lay = Vec::new();
        for _ in 0..60 {
            let t = Instant::now();
            let _ = glass.layout(&surface, scale);
            lay.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let (fw, fh) = full.device_size();
        let shell_dev = full.shell.device(scale);
        let radius = full
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Shell { radius, .. } => Some(*radius * scale),
                _ => None,
            })
            .unwrap_or(0.0);
        let t = Instant::now();
        let px = sharebhai_glass::geom::shell_shadow_bgra(
            fw as usize,
            fh as usize,
            shell_dev,
            radius,
            &sharebhai_glass::tokens::SHELL_DROP,
            scale,
            full.shadow,
        );
        let shadow_ms = t.elapsed().as_secs_f64() * 1000.0;
        drop(px);
        let mut bare = full.clone();
        bare.ops.retain(|o| matches!(o, DrawOp::Shell { .. }));
        let t = Instant::now();
        glass.paint(&bare);
        let cold_base = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        glass.paint(&full);
        let cold = t.elapsed().as_secs_f64() * 1000.0;
        let time = |glass: &mut Glass, scene: &Scene| {
            let mut v = Vec::new();
            for _ in 0..60 {
                let t = Instant::now();
                glass.paint(scene);
                v.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            median(v)
        };
        let all = time(&mut glass, &full);
        let mut empty = full.clone();
        empty.ops.clear();
        let base = time(&mut glass, &empty);
        let mut line = format!(
            "{name:<14} @{scale}: layout {:.2} shadow-fn {shadow_ms:.0} cold-base {cold_base:.0} cold-rest {cold:.0} full {all:.2} base(shadow copy+dib) {base:.2} |",
            median(lay)
        );
        for k in [
            "shell", "bhai", "text", "icon", "button", "panel", "target", "progress", "thumb",
        ] {
            let mut only = full.clone();
            only.ops.retain(|o| kind(o) == k);
            if only.ops.is_empty() {
                continue;
            }
            let n = only.ops.len();
            let ms = time(&mut glass, &only) - base;
            line.push_str(&format!(" {k}x{n} {ms:.2}"));
        }
        println!("{line}");
    }
}
