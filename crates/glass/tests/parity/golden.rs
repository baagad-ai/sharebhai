use super::metrics::*;
use super::report::{CaseResult, Metrics};
use super::{DARK, LIGHT, native_render, read_image, write_rgba};
use serde_json::Value;
use sharebhai_glass::{Glass, Surface};
use std::path::{Path, PathBuf};

pub const GOLDEN_SCALES: [&str; 2] = ["1", "2"];

pub fn golden_path(dir: &Path, scale_key: &str) -> PathBuf {
    dir.join(format!("golden@{scale_key}.png"))
}

pub fn load_golden(path: &Path) -> Result<Option<Image>, String> {
    match std::fs::metadata(path) {
        Ok(m) if m.len() > 0 => read_image(path).map(Some),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn compare_golden(
    state: &str,
    scale_key: &str,
    native: Option<&Image>,
    golden: Option<&Image>,
) -> CaseResult {
    let mut result = CaseResult {
        surface: "opening".into(),
        state: state.into(),
        scale: scale_key.into(),
        ..CaseResult::default()
    };
    let Some(golden) = golden else {
        result.pending = Some(
            "no golden yet: the glass builder renders it once and the owner approves it".into(),
        );
        return result;
    };
    let Some(native) = native else {
        result
            .failures
            .push("the native renderer returned an empty image".into());
        return result;
    };
    if (native.width, native.height) != (golden.width, golden.height) {
        result.failures.push(format!(
            "image size differs: golden {}x{}, native {}x{}",
            golden.width, golden.height, native.width, native.height
        ));
        return result;
    }
    let nowhere = Mask::from_boxes(golden.width, golden.height, &[], 0);
    let mut metrics = Metrics::default();
    let backdrops = [
        ("#050507", Backdrop::Solid(DARK)),
        ("#f3f3f3", Backdrop::Solid(LIGHT)),
    ];
    let mut shares: Vec<(&str, Share)> = backdrops
        .iter()
        .map(|(label, b)| {
            (
                *label,
                share_over(golden, native, b, &nowhere, false, OUTSIDE_THRESHOLD),
            )
        })
        .collect();
    shares.push((
        "premultiplied",
        share_premul(golden, native, &nowhere, false, OUTSIDE_THRESHOLD),
    ));
    for (label, share) in shares {
        metrics.outside_worst = metrics.outside_worst.max(share.fraction());
        if share.fraction() > OUTSIDE_MAX_FRACTION {
            result.failures.push(format!(
                "{label}: {:.3}% of pixels differ from the golden, allowed {:.2}%",
                share.fraction() * 100.0,
                OUTSIDE_MAX_FRACTION * 100.0
            ));
        }
    }
    result.metrics = Some(metrics);
    result
}

pub fn straight_rgba(image: &Image) -> Vec<u8> {
    image
        .premul
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let un = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
                }
            };
            [un(r), un(g), un(b), a]
        })
        .collect()
}

pub fn golden_cases(root: &Path, glass: &mut Glass, update: bool) -> Vec<CaseResult> {
    let mut states: Vec<PathBuf> = std::fs::read_dir(root)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.join("view.json").is_file())
                .collect()
        })
        .unwrap_or_default();
    states.sort();
    let mut cases = Vec::new();
    for dir in states {
        let state = dir.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(dir.join("view.json")).unwrap();
        let view: Surface = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("{state}/view.json is not a Surface: {e}"));
        let surface = serde_json::from_str::<Value>(&text).unwrap()["surface"]
            .as_str()
            .unwrap_or("?")
            .to_string();
        for key in GOLDEN_SCALES {
            let (_, native) = native_render(glass, &state, &view, key.parse().unwrap());
            let path = golden_path(&dir, key);
            let mut case = if update {
                write_golden(&path, native.as_ref(), &state, key)
            } else {
                let golden = load_golden(&path).unwrap_or_else(|e| panic!("{e}"));
                compare_golden(&state, key, native.as_ref(), golden.as_ref())
            };
            case.surface = surface.clone();
            cases.push(case);
        }
    }
    cases
}

fn write_golden(path: &Path, native: Option<&Image>, state: &str, key: &str) -> CaseResult {
    let mut result = CaseResult {
        state: state.into(),
        scale: key.into(),
        ..CaseResult::default()
    };
    match native {
        None => result
            .failures
            .push("the native renderer returned an empty image, so no golden was written".into()),
        Some(image) => match write_rgba(path, image.width, image.height, &straight_rgba(image)) {
            Ok(()) => {
                result.pending = Some(format!(
                    "golden written to {}; the owner reviews it before it is committed",
                    path.display()
                ))
            }
            Err(e) => result.failures.push(e),
        },
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(rgba: [u8; 4]) -> Image {
        Image {
            width: 4,
            height: 4,
            premul: vec![rgba; 16],
        }
    }

    #[test]
    fn a_missing_or_empty_golden_is_pending_not_a_failure() {
        let dir = std::env::temp_dir().join(format!("golden-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load_golden(&golden_path(&dir, "1")).unwrap().is_none());
        std::fs::write(golden_path(&dir, "2"), b"").unwrap();
        assert!(load_golden(&golden_path(&dir, "2")).unwrap().is_none());
        let r = compare_golden("opening", "1", Some(&flat([9, 9, 9, 255])), None);
        assert!(r.failures.is_empty());
        assert!(r.pending.as_deref().unwrap().contains("no golden yet"));
        assert!(!r.passed());
    }

    #[test]
    fn a_pending_golden_does_not_care_whether_native_drew_anything() {
        let r = compare_golden("opening", "1", None, None);
        assert!(r.failures.is_empty());
        assert!(r.pending.is_some());
    }

    #[test]
    fn an_unreadable_golden_is_an_error_naming_the_file() {
        let dir = std::env::temp_dir().join(format!("golden-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = golden_path(&dir, "1");
        std::fs::write(&path, b"not a png").unwrap();
        let e = load_golden(&path).unwrap_err();
        assert!(e.contains("golden@1.png"));
    }

    #[test]
    fn an_empty_native_image_fails_against_a_real_golden() {
        let g = flat([20, 20, 24, 255]);
        let r = compare_golden("opening", "1", None, Some(&g));
        assert_eq!(r.failures.len(), 1);
        assert!(r.pending.is_none());
    }

    #[test]
    fn a_matching_render_passes_and_a_different_one_fails() {
        let g = flat([20, 20, 24, 255]);
        assert!(compare_golden("opening", "1", Some(&g), Some(&g)).passed());
        let other = flat([200, 40, 40, 255]);
        assert!(
            !compare_golden("opening", "1", Some(&other), Some(&g))
                .failures
                .is_empty()
        );
    }

    #[test]
    fn a_size_mismatch_is_reported() {
        let g = flat([20, 20, 24, 255]);
        let small = Image {
            width: 2,
            height: 2,
            premul: vec![[20, 20, 24, 255]; 4],
        };
        let r = compare_golden("opening", "1", Some(&small), Some(&g));
        assert!(r.failures[0].contains("size differs"));
    }

    #[test]
    fn un_premultiplying_restores_straight_colour() {
        let image = Image {
            width: 3,
            height: 1,
            premul: vec![[128, 0, 0, 128], [0, 0, 0, 0], [10, 20, 30, 255]],
        };
        let straight = straight_rgba(&image);
        assert_eq!(&straight[0..4], &[255, 0, 0, 128]);
        assert_eq!(&straight[4..8], &[0, 0, 0, 0]);
        assert_eq!(&straight[8..12], &[10, 20, 30, 255]);
    }
}
