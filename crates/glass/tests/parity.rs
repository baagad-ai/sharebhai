#[path = "parity/floor.rs"]
mod floor;
#[path = "parity/freshness.rs"]
mod freshness;
#[path = "parity/golden.rs"]
mod golden;
#[path = "parity/metrics.rs"]
mod metrics;
#[path = "parity/report.rs"]
mod report;

use metrics::*;
use report::{CaseResult, Metrics};
use serde_json::Value;
use sharebhai_glass::{Appearance, Bitmap, DrawOp, Glass, Scene, StripState, StripTarget, Surface};
use sharebhai_island_model::{CardAction, StripFilter, StripTab};
use std::path::{Path, PathBuf};

const DARK: [u8; 3] = [0x05, 0x05, 0x07];
const LIGHT: [u8; 3] = [0xf3, 0xf3, 0xf3];
const MAX_LISTED: usize = 6;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the glass crate sits two folders below the repo root")
        .to_path_buf()
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>, bool), String> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|e| format!("{} is not a PNG: {e}", path.display()))?;
    let size = reader.output_buffer_size().ok_or("the PNG is too large")?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{} could not be decoded: {e}", path.display()))?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!("{} must be 8-bit", path.display()));
    }
    buf.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgba => Ok((info.width, info.height, buf, true)),
        png::ColorType::Rgb => Ok((info.width, info.height, buf, false)),
        other => Err(format!(
            "{} is {other:?}; only RGB and RGBA are read",
            path.display()
        )),
    }
}

fn read_image(path: &Path) -> Result<Image, String> {
    let (w, h, buf, alpha) = read_png(path)?;
    let rgba = if alpha {
        buf
    } else {
        buf.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    };
    Ok(Image::from_straight(w, h, &rgba))
}

fn read_backdrop(path: &Path) -> Result<Backdrop, String> {
    let (w, h, buf, alpha) = read_png(path)?;
    let step = if alpha { 4 } else { 3 };
    let rgb = buf.chunks_exact(step).map(|p| [p[0], p[1], p[2]]).collect();
    Ok(Backdrop::Photo {
        width: w,
        height: h,
        rgb,
    })
}

fn write_rgba(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, out).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn number(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn fbox(v: &Value) -> FBox {
    FBox {
        x: number(v, "x"),
        y: number(v, "y"),
        w: number(v, "w"),
        h: number(v, "h"),
    }
}

fn device_rect(b: &FBox, scale: f64) -> IRect {
    IRect::new(
        (b.x * scale).floor() as i32,
        (b.y * scale).floor() as i32,
        ((b.x + b.w) * scale).ceil() as i32,
        ((b.y + b.h) * scale).ceil() as i32,
    )
}

fn native_controls(scene: &Scene) -> Vec<(String, FBox)> {
    let to_box = |r: &sharebhai_glass::LogicalRect| {
        FBox {
            x: r.x0,
            y: r.y0,
            w: r.width(),
            h: r.height(),
        }
        .scaled(scene.scale)
    };
    scene
        .ops
        .iter()
        .flat_map(|op| match op {
            DrawOp::Target { rect, .. } => vec![("option", rect), ("button", rect)],
            DrawOp::Button { rect, .. } => vec![("button", rect)],
            DrawOp::Chip { rect, .. } => vec![("chip", rect)],
            DrawOp::Progress { rect, .. } => vec![("progress", rect)],
            DrawOp::Bhai { rect, .. } => vec![("bhai", rect)],
            DrawOp::Icon { rect, .. } => vec![("icon", rect)],
            DrawOp::Thumb { rect, .. } => vec![("image", rect)],
            _ => vec![],
        })
        .map(|(kind, rect)| (kind.to_string(), to_box(rect)))
        .collect()
}

fn diff_strip(
    web: &Image,
    native: &Image,
    backdrop: &Backdrop,
    text: &Mask,
) -> (u32, u32, Vec<u8>) {
    let (w, h) = (web.width, web.height);
    let mut out = vec![0u8; (w * 3 * h * 4) as usize];
    let mut put = |x: u32, y: u32, c: [u8; 3]| {
        let i = ((y * w * 3 + x) * 4) as usize;
        out[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    };
    for y in 0..h {
        for x in 0..w {
            let a = web.over(x, y, backdrop);
            let b = native.over(x, y, backdrop);
            let inside = text.has(x, y);
            let t = if inside {
                INSIDE_THRESHOLD
            } else {
                OUTSIDE_THRESHOLD
            };
            let marked = if differs(a, b, t) {
                if inside { [255, 160, 0] } else { [255, 0, 0] }
            } else {
                [a[0] / 4, a[1] / 4, a[2] / 4]
            };
            put(x, y, a);
            put(w + x, y, b);
            put(2 * w + x, y, marked);
        }
    }
    (w * 3, h, out)
}

struct Fixtures {
    backdrops: Vec<(&'static str, Backdrop)>,
}

struct Case<'a> {
    surface: &'a str,
    state: &'a str,
    scale_key: &'a str,
    scale: f64,
    web: &'a Image,
    native: Option<&'a Image>,
    boxes: &'a Value,
    native_boxes: &'a [(String, FBox)],
}

fn compare(case: &Case, fixtures: &Fixtures, diff_dir: &Path) -> CaseResult {
    let Case {
        surface,
        state,
        scale_key,
        scale,
        web,
        boxes,
        native_boxes,
        ..
    } = *case;
    let mut result = CaseResult {
        surface: surface.into(),
        state: state.into(),
        scale: scale_key.into(),
        ..CaseResult::default()
    };
    let Some(native) = case.native else {
        result
            .failures
            .push("the native renderer returned an empty image".into());
        return result;
    };
    if (native.width, native.height) != (web.width, web.height) {
        result.failures.push(format!(
            "image size differs: web {}x{}, native {}x{}",
            web.width, web.height, native.width, native.height
        ));
        return result;
    }

    let runs: Vec<(String, IRect)> = boxes["text"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|t| {
                    (
                        t["text"].as_str().unwrap_or("").to_string(),
                        device_rect(&fbox(t), scale),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let run_rects: Vec<IRect> = runs.iter().map(|(_, r)| *r).collect();
    let text = Mask::from_boxes(web.width, web.height, &run_rects, TEXT_DILATE);
    let shell = device_rect(&fbox(&boxes["shell"]), scale);

    let mut metrics = Metrics {
        text_runs: runs.len(),
        ..Metrics::default()
    };
    for inside in [false, true] {
        let (threshold, limit) = if inside {
            (INSIDE_THRESHOLD, INSIDE_MAX_FRACTION)
        } else {
            (OUTSIDE_THRESHOLD, OUTSIDE_MAX_FRACTION)
        };
        let mut shares: Vec<(&str, Share)> = fixtures
            .backdrops
            .iter()
            .map(|(label, backdrop)| {
                (
                    *label,
                    share_over(web, native, backdrop, &text, inside, threshold),
                )
            })
            .collect();
        shares.push((
            "premultiplied",
            share_premul(web, native, &text, inside, threshold),
        ));
        for (label, share) in shares {
            let worst = if inside {
                &mut metrics.inside_worst
            } else {
                &mut metrics.outside_worst
            };
            *worst = worst.max(share.fraction());
            if share.fraction() > limit {
                result.failures.push(format!(
                    "{} text, {label}: {:.3}% of pixels differ, allowed {:.2}%",
                    if inside { "inside" } else { "outside" },
                    share.fraction() * 100.0,
                    limit * 100.0
                ));
            }
        }
    }

    let radius = number(&boxes["shell"], "radius") * scale;
    let alpha = shadow_alpha_error(web, native, shell, radius, CORNER_BAND_CSS_PX * scale);
    metrics.shadow_mean = alpha.mean;
    metrics.shadow_max = alpha.max;
    metrics.shadow_corner_max = alpha.corner_max;
    if alpha.mean > SHADOW_MEAN_MAX {
        result.failures.push(format!(
            "shadow alpha error: mean {:.2}/255 (allowed {SHADOW_MEAN_MAX})",
            alpha.mean
        ));
    }
    if alpha.max > SHADOW_PIXEL_MAX {
        result.failures.push(format!(
            "shadow alpha error outside the corners: worst pixel {:.0}/255 (allowed {SHADOW_PIXEL_MAX})",
            alpha.max
        ));
    }
    if alpha.corner_max > SHADOW_CORNER_PIXEL_MAX {
        result.failures.push(format!(
            "shadow alpha error at the rounded corners: worst pixel {:.0}/255 (allowed {SHADOW_CORNER_PIXEL_MAX})",
            alpha.corner_max
        ));
    }

    let mut ink_failures = Vec::new();
    for (words, rect) in &runs {
        let region = rect.dilate(TEXT_DILATE);
        if let Err(why) = ink_within(ink_bbox(web, region), ink_bbox(native, region)) {
            ink_failures.push(format!("text \"{words}\": {why}"));
        }
    }
    let hidden = ink_failures.len().saturating_sub(MAX_LISTED);
    result
        .failures
        .extend(ink_failures.into_iter().take(MAX_LISTED));
    if hidden > 0 {
        result
            .failures
            .push(format!("and {hidden} more text runs out of place"));
    }

    let expected: Vec<(String, FBox)> = boxes["controls"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    (
                        c["kind"].as_str().unwrap_or("").to_string(),
                        fbox(c).scaled(scale),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    metrics.controls = expected.len();
    result
        .failures
        .extend(match_layout(&expected, native_boxes, LAYOUT_TOLERANCE));

    if let Some((_, wallpaper)) = fixtures.backdrops.last() {
        let (w, h, rgba) = diff_strip(web, native, wallpaper, &text);
        let name = format!("{state}@{scale_key}.diff.png");
        if write_rgba(&diff_dir.join(&name), w, h, &rgba).is_ok() {
            result.diff = Some(name);
        }
    }
    result.metrics = Some(metrics);
    result
}

fn commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(repo_root())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn bitmap_image(bitmap: &Bitmap) -> Option<Image> {
    let ok = bitmap.width > 0
        && bitmap.height > 0
        && bitmap.premul_bgra.len() == (bitmap.width * bitmap.height * 4) as usize;
    ok.then(|| Image {
        width: bitmap.width,
        height: bitmap.height,
        premul: bitmap
            .premul_bgra
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[2], p[1], p[0], p[3]])
            .collect(),
    })
}

fn interaction(state: &str, view: &Surface) -> StripState {
    let Surface::Strip(v) = view else {
        return StripState::default();
    };
    let first = |action: CardAction| {
        v.cards
            .iter()
            .find(|c| c.actions.contains(&action))
            .map(|c| StripTarget::CardAction {
                item_id: c.item_id,
                action,
            })
    };
    let mut s = StripState::default();
    match state {
        "strip-hover-copy" => s.hover = first(CardAction::Copy),
        "strip-hover-tab" => s.hover = Some(StripTarget::Tab(StripTab::Pinned)),
        "strip-hover-chip" => s.hover = Some(StripTarget::Filter(StripFilter::Media)),
        "strip-press-copy" => {
            s.hover = first(CardAction::Copy);
            s.pressed = s.hover;
        }
        "strip-focus-card" => {
            s.focus = v
                .cards
                .first()
                .map(|c| StripTarget::Card { item_id: c.item_id });
        }
        "strip-focus-chip" => s.focus = Some(StripTarget::Filter(StripFilter::Media)),
        _ => {}
    }
    s
}

fn native_render(
    glass: &mut Glass,
    state: &str,
    view: &Surface,
    scale: f64,
) -> (Scene, Option<Image>) {
    let scene = match view {
        Surface::Strip(v) => glass.layout_strip(v, interaction(state, view), scale).scene,
        _ => glass.layout(view, scale),
    };
    let image = bitmap_image(&glass.paint(&scene));
    (scene, image)
}

#[test]
#[ignore = "needs target/native-oracle from `npm --prefix web run native:oracle`"]
fn the_native_island_matches_the_web_oracle() {
    let root = repo_root();
    let oracle = std::env::var_os("SHAREBHAI_ORACLE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target/native-oracle"));
    let diff_dir = root.join("target/native-diff");
    let table = std::env::var_os("SHAREBHAI_NATIVE_DIFF_JSON")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("../../hubs/phone-share/perf/native-diff.json"));
    assert!(
        oracle.is_dir(),
        "no oracle output at {}. Run: npm --prefix web run native:oracle",
        oracle.display()
    );
    if let Err(stale) = freshness::check(&oracle, &root.join("web")) {
        panic!("{stale}");
    }
    std::fs::create_dir_all(&diff_dir).unwrap();

    let fixtures = Fixtures {
        backdrops: vec![
            ("#050507", Backdrop::Solid(DARK)),
            ("#f3f3f3", Backdrop::Solid(LIGHT)),
            (
                "wallpaper",
                read_backdrop(&root.join("web/scripts/fixtures/wallpaper.png")).unwrap(),
            ),
        ],
    };

    let mut states: Vec<PathBuf> = std::fs::read_dir(&oracle)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("view.json").is_file())
        .collect();
    states.sort();
    assert!(!states.is_empty(), "{} has no states", oracle.display());

    let mut glass = Glass::new(Appearance::default()).expect("the glass renderer starts");
    let thumb = std::fs::read(repo_root().join("crates/glass/tests/fixtures/thumb-cafe.png"))
        .expect("the oracle's thumbnail is checked in");
    for id in [4, 7] {
        glass
            .set_thumbnail(id, &thumb)
            .expect("the thumbnail decodes");
    }
    let dosa = std::fs::read(repo_root().join("crates/glass/tests/fixtures/thumb-dosa.png"))
        .expect("the strip oracle's thumbnail is checked in");
    glass
        .set_thumbnail(2, &dosa)
        .expect("the thumbnail decodes");
    let mut cases = Vec::new();
    for dir in &states {
        let state = dir.file_name().unwrap().to_string_lossy().to_string();
        let view_text = std::fs::read_to_string(dir.join("view.json")).unwrap();
        let view: Surface = serde_json::from_str(&view_text)
            .unwrap_or_else(|e| panic!("{state}/view.json is not a Surface: {e}"));
        let surface = serde_json::from_str::<Value>(&view_text).unwrap()["surface"]
            .as_str()
            .unwrap_or("?")
            .to_string();
        let boxes: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("boxes.json")).unwrap())
                .unwrap();
        let scales = boxes["scales"]
            .as_object()
            .expect("boxes.json has a scales map");
        let mut keys: Vec<&String> = scales.keys().collect();
        keys.sort_by(|a, b| {
            a.parse::<f64>()
                .unwrap()
                .total_cmp(&b.parse::<f64>().unwrap())
        });
        for key in keys {
            let scale: f64 = key.parse().unwrap();
            let web = read_image(&dir.join(format!("{state}@{key}.png"))).unwrap();
            let (scene, native) = native_render(&mut glass, &state, &view, scale);
            let found = native_controls(&scene);
            cases.push(compare(
                &Case {
                    surface: &surface,
                    state: &state,
                    scale_key: key,
                    scale,
                    web: &web,
                    native: native.as_ref(),
                    boxes: &scales[key],
                    native_boxes: &found,
                },
                &fixtures,
                &diff_dir,
            ));
        }
    }

    let sha = commit();
    std::fs::write(diff_dir.join("report.html"), report::html(&cases, &sha)).unwrap();
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    report::append_row(&table, report::summary_row(&cases, &sha, at)).unwrap();

    let failed: Vec<&CaseResult> = cases.iter().filter(|c| c.failed()).collect();
    for c in &cases {
        match c.failures.first() {
            None if c.pending.is_some() => println!(
                "none  {}@{}: {}",
                c.state,
                c.scale,
                c.pending.as_deref().unwrap_or("")
            ),
            None => println!("pass  {}@{}", c.state, c.scale),
            Some(why) => println!("FAIL  {}@{}: {why}", c.state, c.scale),
        }
    }
    let mut surfaces: Vec<&str> = cases.iter().map(|c| c.surface.as_str()).collect();
    surfaces.sort_unstable();
    surfaces.dedup();
    for surface in surfaces {
        let of: Vec<&CaseResult> = cases.iter().filter(|c| c.surface == surface).collect();
        let ok = of.iter().filter(|c| c.passed()).count();
        println!("  {surface}: {ok} of {} pass", of.len());
    }
    println!(
        "native parity: {} of {} cases pass. Report: {}",
        cases.iter().filter(|c| c.passed()).count(),
        cases.len(),
        diff_dir.join("report.html").display()
    );
    let mut family_counts = std::collections::BTreeMap::new();
    for c in &cases {
        *family_counts.entry(c.surface.clone()).or_insert(0usize) += usize::from(c.passed());
    }
    let floor_path = repo_root().join("crates/glass/tests/parity-floor.json");
    let floor_json: Value = serde_json::from_str(
        &std::fs::read_to_string(&floor_path).expect("crates/glass/tests/parity-floor.json exists"),
    )
    .expect("the parity floor is JSON");
    let dropped = floor::below_floor(&family_counts, &floor_json);
    let improved = floor::raised(&family_counts, &floor_json);
    if !improved.is_empty() {
        println!(
            "parity improved: raise parity-floor.json in this commit ({})",
            improved.join(", ")
        );
    }
    assert!(
        dropped.is_empty(),
        "{}. Floor file: {}",
        dropped.join("; "),
        floor_path.display()
    );
    assert!(
        failed.is_empty(),
        "native parity failed in {} of {} cases; see {}",
        failed.len(),
        cases.len(),
        diff_dir.join("report.html").display()
    );
}

#[test]
fn native_only_surfaces_match_their_checked_in_goldens() {
    let root = repo_root().join("crates/glass/tests/golden");
    let update = std::env::var_os("SHAREBHAI_UPDATE_GOLDEN").is_some();
    let mut glass = Glass::new(Appearance::default()).expect("the glass renderer starts");
    let cases = golden::golden_cases(&root, &mut glass, update);
    assert!(
        cases.len() >= 6,
        "expected three opening states at two scales, found {}",
        cases.len()
    );
    for c in &cases {
        match (&c.pending, c.failures.first()) {
            (Some(note), _) => println!("none  {}@{}: {note}", c.state, c.scale),
            (None, None) => println!("pass  {}@{}", c.state, c.scale),
            (None, Some(why)) => println!("FAIL  {}@{}: {why}", c.state, c.scale),
        }
    }
    let failed: Vec<&CaseResult> = cases.iter().filter(|c| c.failed()).collect();
    assert!(
        failed.is_empty(),
        "{} golden comparisons failed",
        failed.len()
    );
}

#[cfg(test)]
mod synthetic {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_target_tile_counts_as_an_option_and_as_the_button_the_web_also_reports() {
        use sharebhai_glass::LogicalRect;
        let mut scene = Scene::empty(1.0);
        scene.ops.push(DrawOp::Target {
            rect: LogicalRect::new(0.0, 0.0, 100.0, 50.0),
            title: String::new(),
            sub: String::new(),
            icon: sharebhai_glass::IconName::Phone,
            tone: sharebhai_glass::TargetTone::Default,
            hot: false,
            focused: false,
        });
        let kinds: Vec<String> = native_controls(&scene)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(kinds, vec!["option".to_string(), "button".to_string()]);
    }

    fn picture(shift: i32) -> Image {
        let (w, h) = (120u32, 60u32);
        let mut premul = vec![[0, 0, 0, 0]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let inside = (20..100).contains(&x) && (10..40).contains(&y);
                let px = if inside {
                    let ink =
                        (30 + shift..60 + shift).contains(&(x as i32)) && (20..30).contains(&y);
                    if ink {
                        [240, 240, 240, 255]
                    } else {
                        [20, 20, 24, 255]
                    }
                } else if (40..55).contains(&y) && (18..102).contains(&x) {
                    [0, 0, 0, 40]
                } else {
                    [0, 0, 0, 0]
                };
                premul[(y * w + x) as usize] = px;
            }
        }
        Image {
            width: w,
            height: h,
            premul,
        }
    }

    fn boxes() -> Value {
        json!({
            "shell": {"x": 20, "y": 10, "w": 80, "h": 30, "radius": 12},
            "text": [{"text": "hello", "x": 30, "y": 20, "w": 30, "h": 10}],
            "controls": [{"kind": "button", "x": 70, "y": 15, "w": 20, "h": 20}],
        })
    }

    fn fixtures() -> Fixtures {
        Fixtures {
            backdrops: vec![
                ("#050507", Backdrop::Solid(DARK)),
                ("#f3f3f3", Backdrop::Solid(LIGHT)),
            ],
        }
    }

    fn run(native: Option<&Image>, found: &[(String, FBox)]) -> CaseResult {
        let dir = std::env::temp_dir().join(format!("parity-synthetic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let web = picture(0);
        let spec = boxes();
        compare(
            &Case {
                surface: "rest",
                state: "s",
                scale_key: "1",
                scale: 1.0,
                web: &web,
                native,
                boxes: &spec,
                native_boxes: found,
            },
            &fixtures(),
            &dir,
        )
    }

    fn button() -> Vec<(String, FBox)> {
        vec![(
            "button".into(),
            FBox {
                x: 70.0,
                y: 15.0,
                w: 20.0,
                h: 20.0,
            },
        )]
    }

    #[test]
    fn a_bgra_bitmap_reads_with_red_and_blue_in_the_right_places() {
        let bitmap = Bitmap {
            width: 2,
            height: 1,
            premul_bgra: vec![0, 0, 255, 255, 128, 0, 0, 128],
        };
        let image = bitmap_image(&bitmap).unwrap();
        assert_eq!(image.at(0, 0), [255, 0, 0, 255]);
        assert_eq!(image.at(1, 0), [0, 0, 128, 128]);
        assert!(bitmap_image(&Bitmap::empty()).is_none());
        let torn = Bitmap {
            width: 2,
            height: 2,
            premul_bgra: vec![0; 4],
        };
        assert!(bitmap_image(&torn).is_none());
    }

    #[test]
    fn an_identical_render_passes_every_check() {
        let r = run(Some(&picture(0)), &button());
        assert!(r.failures.is_empty(), "{:?}", r.failures);
        assert!(r.metrics.is_some());
        assert!(r.diff.is_some());
    }

    #[test]
    fn an_empty_native_image_fails_cleanly() {
        let r = run(None, &[]);
        assert_eq!(
            r.failures,
            vec!["the native renderer returned an empty image".to_string()]
        );
        assert!(r.metrics.is_none());
    }

    #[test]
    fn a_size_mismatch_is_reported_without_a_pixel_compare() {
        let small = Image {
            width: 1,
            height: 1,
            premul: vec![[0; 4]],
        };
        let r = run(Some(&small), &button());
        assert_eq!(r.failures.len(), 1);
        assert!(r.failures[0].contains("image size differs"));
    }

    #[test]
    fn moved_text_and_missing_controls_are_caught() {
        let r = run(Some(&picture(5)), &[]);
        assert!(
            r.failures.iter().any(|f| f.contains("ink box moved")),
            "{:?}",
            r.failures
        );
        assert!(
            r.failures.iter().any(|f| f.contains("no native button")),
            "{:?}",
            r.failures
        );
    }

    fn boxes_2x() -> Value {
        json!({
            "shell": {"x": 10, "y": 5, "w": 40, "h": 15, "radius": 6},
            "text": [{"text": "hello", "x": 15, "y": 10, "w": 15, "h": 5}],
            "controls": [{"kind": "button", "x": 35, "y": 7.5, "w": 10, "h": 10}],
        })
    }

    fn run_2x(native: &Image) -> CaseResult {
        let dir = std::env::temp_dir().join(format!("parity-synthetic2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let web = picture(0);
        let spec = boxes_2x();
        let found = vec![(
            "button".to_string(),
            FBox {
                x: 70.0,
                y: 15.0,
                w: 20.0,
                h: 20.0,
            },
        )];
        compare(
            &Case {
                surface: "rest",
                state: "s",
                scale_key: "2",
                scale: 2.0,
                web: &web,
                native: Some(native),
                boxes: &spec,
                native_boxes: &found,
            },
            &fixtures(),
            &dir,
        )
    }

    fn bump(x: u32, y: u32, delta: u8) -> Image {
        let mut native = picture(0);
        let at = (y * native.width + x) as usize;
        assert_eq!(native.premul[at][3], 40);
        native.premul[at] = [0, 0, 0, 40 + delta];
        native
    }

    #[test]
    fn at_2x_a_10_of_255_error_2_6_device_px_from_the_arc_passes() {
        let r = run_2x(&bump(24, 40, 10));
        assert!(
            !r.failures.iter().any(|f| f.contains("shadow alpha error")),
            "{:?}",
            r.failures
        );
        assert_eq!(r.metrics.unwrap().shadow_corner_max, 10.0);
    }

    #[test]
    fn at_1x_the_same_distance_is_outside_the_band_and_fails() {
        let r = with_shadow_error(|x, y, _| x == 24 && y == 40, 10);
        assert!(
            r.failures.iter().any(|f| f.contains("outside the corners")),
            "{:?}",
            r.failures
        );
    }

    #[test]
    fn at_2x_a_10_of_255_error_on_a_straight_edge_still_fails() {
        let r = run_2x(&bump(60, 45, 10));
        assert!(
            r.failures.iter().any(|f| f.contains("outside the corners")),
            "{:?}",
            r.failures
        );
    }

    fn with_shadow_error(at: impl Fn(u32, u32, &Image) -> bool, delta: u8) -> CaseResult {
        let mut native = picture(0);
        let (w, h) = (native.width, native.height);
        for y in 0..h {
            for x in 0..w {
                if at(x, y, &native) && native.premul[(y * w + x) as usize][3] == 40 {
                    native.premul[(y * w + x) as usize] = [0, 0, 0, 40 + delta];
                    return run(Some(&native), &button());
                }
            }
        }
        panic!("no shadow pixel at that place");
    }

    #[test]
    fn a_10_of_255_error_on_a_straight_edge_still_fails() {
        let r = with_shadow_error(|x, y, _| x == 60 && y == 45, 10);
        assert!(
            r.failures.iter().any(|f| f.contains("outside the corners")),
            "{:?}",
            r.failures
        );
    }

    #[test]
    fn a_10_of_255_error_at_a_rounded_corner_passes_the_shadow_rule() {
        let r = with_shadow_error(|x, y, _| x == 26 && y == 40, 10);
        assert!(
            !r.failures.iter().any(|f| f.contains("shadow alpha error")),
            "{:?}",
            r.failures
        );
        let m = r.metrics.unwrap();
        assert_eq!(m.shadow_corner_max, 10.0);
        assert_eq!(m.shadow_max, 0.0);
    }

    #[test]
    fn a_13_of_255_error_at_a_rounded_corner_fails_the_corner_limit() {
        let r = with_shadow_error(|x, y, _| x == 26 && y == 40, 13);
        assert!(
            r.failures
                .iter()
                .any(|f| f.contains("at the rounded corners")),
            "{:?}",
            r.failures
        );
    }

    #[test]
    fn a_weaker_shadow_is_caught() {
        let mut native = picture(0);
        for p in native.premul.iter_mut().filter(|p| p[3] == 40) {
            *p = [0, 0, 0, 20];
        }
        let r = run(Some(&native), &button());
        assert!(
            r.failures.iter().any(|f| f.contains("shadow alpha error")),
            "{:?}",
            r.failures
        );
    }
}
