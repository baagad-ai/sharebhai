use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::Value;
use sharebhai_glass::glyphs::MaskTuning;
use sharebhai_glass::render::TextTuning;
use sharebhai_glass::{Appearance, Bitmap, Glass, Surface};

struct Img {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

fn read_png(path: &Path) -> Img {
    let decoder = png::Decoder::new(BufReader::new(File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "{}", path.display());
    buf.truncate(info.buffer_size());
    Img {
        w: info.width as usize,
        h: info.height as usize,
        rgba: buf,
    }
}

fn write_png(path: &Path, img: &Img) {
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create(path).unwrap()),
        img.w as u32,
        img.h as u32,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&img.rgba)
        .unwrap();
}

fn straight(bmp: &Bitmap) -> Img {
    let mut rgba = Vec::with_capacity(bmp.premul_bgra.len());
    for p in bmp.premul_bgra.as_chunks::<4>().0 {
        let a = p[3] as f32 / 255.0;
        let un = |v: u8| {
            if a == 0.0 {
                0
            } else {
                ((v as f32 / a).round()).min(255.0) as u8
            }
        };
        rgba.extend_from_slice(&[un(p[2]), un(p[1]), un(p[0]), p[3]]);
    }
    Img {
        w: bmp.width as usize,
        h: bmp.height as usize,
        rgba,
    }
}

fn over(px: &[u8], bd: [u8; 3]) -> [f32; 3] {
    let a = px[3] as f32 / 255.0;
    [
        px[0] as f32 * a + bd[0] as f32 * (1.0 - a),
        px[1] as f32 * a + bd[1] as f32 * (1.0 - a),
        px[2] as f32 * a + bd[2] as f32 * (1.0 - a),
    ]
}

fn delta(a: [f32; 3], b: [f32; 3]) -> f32 {
    let yiq = |c: [f32; 3]| {
        let c = c.map(f64::from);
        (
            0.298_895_31 * c[0] + 0.586_622_47 * c[1] + 0.114_482_23 * c[2],
            0.595_977_99 * c[0] - 0.274_176_1 * c[1] - 0.321_801_89 * c[2],
            0.211_470_17 * c[0] - 0.522_617_11 * c[1] + 0.311_146_94 * c[2],
        )
    };
    let (y1, i1, q1) = yiq(a);
    let (y2, i2, q2) = yiq(b);
    (0.5053 * (y1 - y2).powi(2) + 0.299 * (i1 - i2).powi(2) + 0.1957 * (q1 - q2).powi(2)) as f32
}

fn differs(a: &[u8], b: &[u8], bd: [u8; 3], t: f32) -> bool {
    delta(over(a, bd), over(b, bd)) > 35215.0 * t * t
}

#[derive(Default, Clone, Copy)]
struct Metrics {
    text_pct: f64,
    outside_pct: f64,
    text_n: usize,
    outside_n: usize,
    shadow_mean: f64,
    shadow_max: u8,
}

struct Boxes {
    text: Vec<[f64; 4]>,
    shell: [f64; 4],
}

fn load_boxes(path: &Path) -> Boxes {
    let v: Value = serde_json::from_reader(File::open(path).unwrap()).unwrap();
    let mut text = Vec::new();
    for b in v["boxes"].as_array().unwrap() {
        if b["kind"] == "text" {
            let (x, y, w, h) = (
                b["x"].as_f64().unwrap(),
                b["y"].as_f64().unwrap(),
                b["w"].as_f64().unwrap(),
                b["h"].as_f64().unwrap(),
            );
            text.push([x - 2.0, y - 2.0, x + w + 2.0, y + h + 2.0]);
        }
    }
    Boxes {
        text,
        shell: [0.0; 4],
    }
}

fn in_any(boxes: &[[f64; 4]], x: usize, y: usize) -> bool {
    let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
    boxes
        .iter()
        .any(|b| fx >= b[0] && fx < b[2] && fy >= b[1] && fy < b[3])
}

fn compare(web: &Img, native: &Img, boxes: &Boxes, bd: [u8; 3]) -> Metrics {
    let mut m = Metrics::default();
    let (mut text_bad, mut out_bad) = (0usize, 0usize);
    let (mut sh_sum, mut sh_n) = (0f64, 0usize);
    let s = boxes.shell;
    for y in 0..web.h.min(native.h) {
        for x in 0..web.w.min(native.w) {
            let i = (y * web.w + x) * 4;
            let (a, b) = (&web.rgba[i..i + 4], &native.rgba[i..i + 4]);
            if in_any(&boxes.text, x, y) {
                m.text_n += 1;
                if differs(a, b, bd, 0.15) {
                    text_bad += 1;
                }
            } else {
                m.outside_n += 1;
                if differs(a, b, bd, 0.08) {
                    out_bad += 1;
                }
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                if fx < s[0] || fx >= s[2] || fy < s[1] || fy >= s[3] {
                    let d = (a[3] as i32 - b[3] as i32).unsigned_abs() as u8;
                    sh_sum += d as f64;
                    sh_n += 1;
                    m.shadow_max = m.shadow_max.max(d);
                }
            }
        }
    }
    m.text_pct = text_bad as f64 * 100.0 / m.text_n.max(1) as f64;
    m.outside_pct = out_bad as f64 * 100.0 / m.outside_n.max(1) as f64;
    m.shadow_mean = sh_sum / sh_n.max(1) as f64;
    m
}

fn side_by_side(web: &Img, native: &Img) -> Img {
    let (w, h) = (web.w, web.h);
    let mut out = Img {
        w: w * 3,
        h,
        rgba: vec![255; w * 3 * h * 4],
    };
    let grey = [128u8, 128, 128];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let a = &web.rgba[i..i + 4];
            let b = &native.rgba[i..i + 4];
            let ca = over(a, grey);
            let cb = over(b, grey);
            let bad = differs(a, b, [5, 5, 7], 0.08) || differs(a, b, [243, 243, 243], 0.08);
            let put = |out: &mut Img, panel: usize, c: [f32; 3]| {
                let o = (y * w * 3 + panel * w + x) * 4;
                out.rgba[o] = c[0] as u8;
                out.rgba[o + 1] = c[1] as u8;
                out.rgba[o + 2] = c[2] as u8;
            };
            put(&mut out, 0, ca);
            put(&mut out, 1, cb);
            if bad {
                put(&mut out, 2, [255.0, 40.0, 40.0]);
            } else {
                put(
                    &mut out,
                    2,
                    [
                        ca[0] * 0.35 + 90.0,
                        ca[1] * 0.35 + 90.0,
                        ca[2] * 0.35 + 90.0,
                    ],
                );
            }
        }
    }
    out
}

struct Case {
    name: String,
    scale: f64,
    surface: Surface,
    web: Img,
    boxes: Boxes,
}

fn load_cases(fixtures: &Path, web_dir: &Path, states: &[String], scales: &[f64]) -> Vec<Case> {
    let mut cases = Vec::new();
    for scale in scales {
        for state in states {
            let surface: Surface = serde_json::from_reader(
                File::open(fixtures.join(format!("{state}.json"))).unwrap(),
            )
            .unwrap();
            let tag = format!("{state}@{scale}");
            let web = read_png(&web_dir.join(format!("{tag}.png")));
            let mut boxes = load_boxes(&web_dir.join(format!("{tag}.boxes.json")));
            let reach_x = (56.0 * *scale).ceil();
            let reach_y = (30.0 * *scale).ceil();
            boxes.shell = [
                reach_x,
                reach_y,
                reach_x + 400.0 * *scale,
                reach_y + 48.0 * *scale,
            ];
            cases.push(Case {
                name: state.clone(),
                scale: *scale,
                surface,
                web,
                boxes,
            });
        }
    }
    cases
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fixtures = PathBuf::from(&args[0]);
    let web_dir = PathBuf::from(&args[1]);
    let out_dir = PathBuf::from(&args[2]);
    let scales: Vec<f64> = args
        .get(3)
        .map_or("1,1.5", |s| s.as_str())
        .split(',')
        .map(|s| s.parse().unwrap())
        .collect();
    let states: Vec<String> = args
        .get(4)
        .map_or("rest,sleepy-nophone,busy-many,worried", |s| s.as_str())
        .split(',')
        .map(String::from)
        .collect();
    let sweep = args.iter().any(|a| a == "--sweep");
    fs::create_dir_all(&out_dir).unwrap();
    let cases = load_cases(&fixtures, &web_dir, &states, &scales);

    if sweep {
        let mut rows = Vec::new();
        let mut glass = Glass::new(Appearance::default()).unwrap();
        for contrast in [0.0f32, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0] {
            for gamma in [1.0f32, 1.2, 1.4, 1.8, 2.2] {
                for steps in [1u32, 4, 16] {
                    let m = MaskTuning {
                        contrast,
                        gamma,
                        subpixel_steps: steps,
                        ..MaskTuning::default()
                    };
                    glass.renderer_mut().set_mask_tuning(m);
                    let mut sum = 0.0;
                    for c in &cases {
                        let scene = glass.layout(&c.surface, c.scale);
                        let native = straight(&glass.paint(&scene));
                        sum += compare(&c.web, &native, &c.boxes, [5, 5, 7]).text_pct;
                    }
                    rows.push((
                        sum / cases.len() as f64,
                        format!("contrast {contrast} gamma {gamma} steps {steps}"),
                    ));
                }
            }
        }
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (score, name) in rows.iter().take(12) {
            println!("{score:6.2}%  {name}");
        }
        return;
    }

    let cleartype = std::env::var("GLASS_CLEARTYPE").is_ok();
    let mut glass = Glass::with_tuning(
        Appearance::default(),
        TextTuning {
            cleartype,
            ..TextTuning::default()
        },
    )
    .unwrap();
    if let Ok(png) = std::fs::read("crates/glass/tests/fixtures/thumb-cafe.png") {
        for id in [4, 7] {
            glass.set_thumbnail(id, &png).unwrap();
        }
    }
    println!(
        "{:<18} {:>5} {:>8} {:>9} {:>8} {:>8} {:>8} {:>8}",
        "state", "scale", "text%", "outside%", "shadMean", "shadMax", "layout", "paint"
    );
    for c in &cases {
        let t0 = Instant::now();
        let scene = glass.layout(&c.surface, c.scale);
        let t1 = Instant::now();
        let bmp = glass.paint(&scene);
        let t2 = Instant::now();
        let native = straight(&bmp);
        assert_eq!(
            (native.w, native.h),
            (c.web.w, c.web.h),
            "size mismatch {} @{}",
            c.name,
            c.scale
        );
        let tag = format!("{}@{}", c.name, c.scale);
        write_png(&out_dir.join(format!("{tag}.native.png")), &native);
        write_png(
            &out_dir.join(format!("{tag}.sbs.png")),
            &side_by_side(&c.web, &native),
        );
        let dark = compare(&c.web, &native, &c.boxes, [5, 5, 7]);
        let light = compare(&c.web, &native, &c.boxes, [243, 243, 243]);
        println!(
            "{:<18} {:>5} {:>4.2}/{:<4.2} {:>4.2}/{:<4.2} {:>8.2} {:>8} {:>6.1}ms {:>6.1}ms",
            c.name,
            c.scale,
            dark.text_pct,
            light.text_pct,
            dark.outside_pct,
            light.outside_pct,
            dark.shadow_mean,
            dark.shadow_max,
            (t1 - t0).as_secs_f64() * 1000.0,
            (t2 - t1).as_secs_f64() * 1000.0
        );
    }
}
