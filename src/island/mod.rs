//! The Island window's pure logic: the shape the page reports, the hit test
//! behind click-through, window placement and the full-screen check. No window
//! types here, so every rule can be unit tested.

use std::path::PathBuf;

pub mod arrival;
pub mod bhai;
pub mod capsule;
pub mod cards;
#[cfg(test)]
mod cases;
#[cfg(windows)]
pub mod clock;
pub mod facts;
pub mod feed;
pub mod input;
pub mod link;
pub mod modes;
pub mod peek;
pub mod public;
pub mod setup;
pub mod strip;
pub mod targets;
pub mod time;
pub mod view;
#[cfg(test)]
mod view_cases;
pub mod web;

use serde::Deserialize;

/// A rectangle. Units depend on the caller (CSS px or physical px).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

const MODES: [&str; 7] = ["rest", "peek", "strip", "panel", "drop", "pick", "setup"];
const MAX_TARGETS: usize = 32;
const MAX_CSS: f64 = 10_000.0;

/// What the page reports: where the visible shape is, in CSS px from the top
/// left of the window, and which state it is in.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub mode: String,
    /// In the drop tray: where each drop target is, so a drop can be matched
    /// to a target here, without the page ever naming a file.
    #[serde(default)]
    pub targets: Vec<Target>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Target {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Target {
    fn sane(&self) -> bool {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let nums = [self.x, self.y, self.w, self.h];
        id_ok
            && nums
                .iter()
                .all(|n| n.is_finite() && (0.0..=MAX_CSS).contains(n))
            && self.w > 0.0
            && self.h > 0.0
    }
}

impl Shape {
    /// The page is untrusted input: refuse anything that is not a sane box.
    pub fn validated(self) -> Option<Shape> {
        let nums = [self.x, self.y, self.w, self.h];
        let sane = nums
            .iter()
            .all(|n| n.is_finite() && (0.0..=MAX_CSS).contains(n));
        let targets_ok = self.targets.len() <= MAX_TARGETS && self.targets.iter().all(Target::sane);
        (sane && targets_ok && self.w > 0.0 && self.h > 0.0 && MODES.contains(&self.mode.as_str()))
            .then_some(self)
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }
}

/// Is the cursor (physical screen px) over the visible shape? `origin` is the
/// window's client area on screen, `scale` the monitor's DPI scale. `margin`
/// (CSS px) widens the shape a little so its edge is easy to reach.
pub fn hit(cursor: (f64, f64), origin: (f64, f64), scale: f64, shape: &Shape, margin: f64) -> bool {
    if scale <= 0.0 {
        return false;
    }
    let cx = (cursor.0 - origin.0) / scale;
    let cy = (cursor.1 - origin.1) / scale;
    Rect::new(
        shape.x - margin,
        shape.y - margin,
        shape.w + 2.0 * margin,
        shape.h + 2.0 * margin,
    )
    .contains(cx, cy)
}

/// Which drop target a point (CSS px in the window) is over, if any.
pub fn target_at(point: (f64, f64), targets: &[Target]) -> Option<&str> {
    targets
        .iter()
        .find(|t| Rect::new(t.x, t.y, t.w, t.h).contains(point.0, point.1))
        .map(|t| t.id.as_str())
}

pub fn drag_files_json(paths: &[PathBuf]) -> String {
    let files: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
    let name = files
        .first()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    match name {
        Some(name) => serde_json::json!({ "name": name, "more": files.len() - 1 }).to_string(),
        None => "null".to_string(),
    }
}

/// While the left button is down, where a drag toward the island makes the
/// window take the pointer: near the shape, or in a band along the top.
/// `cursor` is in CSS px in the window; `width` is the window's CSS width.
pub fn drag_zone(cursor: (f64, f64), shape: &Shape, width: f64) -> bool {
    let (near, band) = zones(shape, width);
    near.contains(cursor.0, cursor.1) || band.contains(cursor.0, cursor.1)
}

const ZONE_MARGIN: f64 = 90.0;
const BAND_H: f64 = 80.0;
const BAND_HALF_W: f64 = 360.0;

fn zones(shape: &Shape, width: f64) -> (Rect, Rect) {
    let near = Rect::new(
        shape.x - ZONE_MARGIN,
        shape.y - ZONE_MARGIN,
        shape.w + 2.0 * ZONE_MARGIN,
        shape.h + 2.0 * ZONE_MARGIN,
    );
    let band = Rect::new(width / 2.0 - BAND_HALF_W, 0.0, 2.0 * BAND_HALF_W, BAND_H);
    (near, band)
}

fn distance_to_rect(p: (f64, f64), r: Rect) -> f64 {
    let dx = (r.x - p.0).max(p.0 - (r.x + r.w)).max(0.0);
    let dy = (r.y - p.1).max(p.1 - (r.y + r.h)).max(0.0);
    dx.hypot(dy)
}

pub fn distance_to_zone(cursor: (f64, f64), shape: &Shape, width: f64) -> f64 {
    let (near, band) = zones(shape, width);
    distance_to_rect(cursor, near).min(distance_to_rect(cursor, band))
}

pub const POLL_FAST: std::time::Duration = std::time::Duration::from_millis(30);
pub const POLL_SLOW: std::time::Duration = std::time::Duration::from_millis(250);
pub const POINTER_TOP_SPEED: f64 = 5.0;

pub fn poll_delay(
    cursor: (f64, f64),
    shape: &Shape,
    width: f64,
    urgent: bool,
) -> std::time::Duration {
    if urgent {
        return POLL_FAST;
    }
    let ms = distance_to_zone(cursor, shape, width) / POINTER_TOP_SPEED;
    std::time::Duration::from_secs_f64(ms / 1000.0).clamp(POLL_FAST, POLL_SLOW)
}

/// The island window's box on a monitor: its largest size (logical px, times
/// the monitor scale), clamped to the work area, centred at the top of it.
pub fn place_top_center(work: Rect, scale: f64, logical: (f64, f64)) -> Rect {
    let w = (logical.0 * scale).min(work.w).max(1.0).round();
    let h = (logical.1 * scale).min(work.h).max(1.0).round();
    Rect::new((work.x + (work.w - w) / 2.0).round(), work.y, w, h)
}

/// A window that fills its whole monitor is a full-screen app. A maximised
/// window stops at the taskbar, so it does not match.
pub fn covers(window: Rect, monitor: Rect) -> bool {
    const SLACK: f64 = 1.0;
    window.x <= monitor.x + SLACK
        && window.y <= monitor.y + SLACK
        && window.x + window.w >= monitor.x + monitor.w - SLACK
        && window.y + window.h >= monitor.y + monitor.h - SLACK
}

/// Windows' own verdict (`SHQueryUserNotificationState`) says a full-screen
/// app runs only for busy, Direct3D full screen and presentation mode. A
/// borderless desktop replacement that covers the monitor reports "accepts
/// notifications", so geometry alone is not enough.
pub fn hides_for_fullscreen(notification_state: i32, foreground_covers_monitor: bool) -> bool {
    matches!(notification_state, 2..=4) && foreground_covers_monitor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(x: f64, y: f64, w: f64, h: f64) -> Shape {
        Shape {
            x,
            y,
            w,
            h,
            mode: "rest".into(),
            targets: vec![],
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sharebhai-chip-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file_in(dir: &std::path::Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, b"x").unwrap();
        p
    }

    fn rest_shape() -> Shape {
        shape(600.0, 0.0, 160.0, 36.0)
    }

    #[test]
    fn poll_is_fast_while_the_pointer_is_over_or_pressing() {
        let s = rest_shape();
        assert_eq!(poll_delay((5000.0, 5000.0), &s, 1360.0, true), POLL_FAST);
        assert_eq!(poll_delay((680.0, 20.0), &s, 1360.0, false), POLL_FAST);
        assert_eq!(poll_delay((680.0, 120.0), &s, 1360.0, false), POLL_FAST);
    }

    #[test]
    fn poll_slows_with_distance_and_is_capped() {
        let s = rest_shape();
        let near = poll_delay((680.0, 400.0), &s, 1360.0, false);
        let far = poll_delay((680.0, 1200.0), &s, 1360.0, false);
        assert!(near > POLL_FAST && far > near, "{near:?} {far:?}");
        assert_eq!(poll_delay((680.0, 20_000.0), &s, 1360.0, false), POLL_SLOW);
    }

    #[test]
    fn a_pointer_at_top_speed_cannot_reach_the_island_between_polls() {
        let s = rest_shape();
        for &(x, y) in &[
            (680.0, 300.0),
            (100.0, 900.0),
            (1300.0, 500.0),
            (-400.0, 50.0),
            (680.0, 3000.0),
        ] {
            let d = distance_to_zone((x, y), &s, 1360.0);
            let wait = poll_delay((x, y), &s, 1360.0, false).as_secs_f64() * 1000.0;
            assert!(
                wait * POINTER_TOP_SPEED
                    <= d.max(POLL_FAST.as_secs_f64() * 1000.0 * POINTER_TOP_SPEED) + 1e-9,
                "({x},{y}) waits {wait} ms, {d} px away"
            );
        }
    }

    #[test]
    fn the_chip_names_the_first_file_and_counts_the_rest() {
        let dir = scratch("count");
        let paths = [
            file_in(&dir, "report.pdf"),
            file_in(&dir, "a.png"),
            file_in(&dir, "b.png"),
        ];
        let v: serde_json::Value = serde_json::from_str(&drag_files_json(&paths)).unwrap();
        assert_eq!(v["name"], "report.pdf");
        assert_eq!(v["more"], 2);
        let one: serde_json::Value = serde_json::from_str(&drag_files_json(&paths[..1])).unwrap();
        assert_eq!(one["more"], 0);
    }

    #[test]
    fn folders_are_not_counted_and_never_named() {
        let dir = scratch("folders");
        let folder = dir.join("Photos");
        std::fs::create_dir_all(&folder).unwrap();
        let paths = [
            folder.clone(),
            file_in(&dir, "report.pdf"),
            file_in(&dir, "a.png"),
        ];
        let v: serde_json::Value = serde_json::from_str(&drag_files_json(&paths)).unwrap();
        assert_eq!(v["name"], "report.pdf");
        assert_eq!(v["more"], 1);
        assert_eq!(drag_files_json(&[folder]), "null");
    }

    #[test]
    fn a_drag_without_paths_has_no_chip() {
        assert_eq!(drag_files_json(&[]), "null");
    }

    #[test]
    fn a_name_with_quotes_stays_valid_json() {
        let dir = scratch("quotes");
        let paths = [file_in(&dir, "it's odd.txt")];
        let v: serde_json::Value = serde_json::from_str(&drag_files_json(&paths)).unwrap();
        assert_eq!(v["name"], "it's odd.txt");
        assert!(drag_files_json(&paths).starts_with('{'));
    }

    #[test]
    fn every_mode_the_page_can_be_in_is_accepted() {
        for mode in ["rest", "peek", "strip", "panel", "drop", "pick", "setup"] {
            let mut s = shape(0.0, 0.0, 300.0, 40.0);
            s.mode = mode.into();
            assert!(s.validated().is_some(), "{mode} was refused");
        }
    }

    #[test]
    fn validates_the_reported_shape() {
        assert!(shape(10.0, 10.0, 300.0, 40.0).validated().is_some());
        assert!(shape(f64::NAN, 0.0, 10.0, 10.0).validated().is_none());
        assert!(shape(0.0, 0.0, 0.0, 10.0).validated().is_none());
        assert!(shape(0.0, 0.0, 20_000.0, 10.0).validated().is_none());
        let mut bad = shape(0.0, 0.0, 10.0, 10.0);
        bad.mode = "evil".into();
        assert!(bad.validated().is_none());
    }

    #[test]
    fn drop_targets_are_matched_by_position_and_checked() {
        let t = |id: &str, x: f64| Target {
            id: id.into(),
            x,
            y: 40.0,
            w: 100.0,
            h: 100.0,
        };
        let targets = vec![t("all", 10.0), t("dev-1", 120.0), t("shelf", 230.0)];
        assert_eq!(target_at((130.0, 90.0), &targets), Some("dev-1"));
        assert_eq!(target_at((115.0, 90.0), &targets), None);
        assert_eq!(target_at((50.0, 10.0), &targets), None);
        let mut s = shape(0.0, 0.0, 800.0, 196.0);
        s.mode = "drop".into();
        s.targets = targets.clone();
        assert!(s.clone().validated().is_some());
        s.targets.push(t("bad id!", 0.0));
        assert!(s.clone().validated().is_none());
        s.targets = (0..40).map(|i| t(&format!("t{i}"), 0.0)).collect();
        assert!(s.validated().is_none());
    }

    #[test]
    fn a_drag_toward_the_capsule_arms_the_window() {
        let capsule = shape(490.0, 10.0, 320.0, 40.0);
        // Over the capsule, just beside it, and in the top band.
        assert!(drag_zone((600.0, 30.0), &capsule, 1300.0));
        assert!(drag_zone((420.0, 60.0), &capsule, 1300.0));
        assert!(drag_zone((900.0, 70.0), &capsule, 1300.0));
        // Far down the window, or far to the side, it stays click-through.
        assert!(!drag_zone((650.0, 400.0), &capsule, 1300.0));
        assert!(!drag_zone((100.0, 30.0), &capsule, 1300.0));
        assert!(!drag_zone((1250.0, 70.0), &capsule, 1300.0));
    }

    #[test]
    fn hit_test_follows_scale_and_origin() {
        // Window at (1000, 0) on a 150% monitor; shape at CSS (100, 10) 200x40.
        let s = shape(100.0, 10.0, 200.0, 40.0);
        let origin = (1000.0, 0.0);
        // CSS (150, 30) is physical (1000 + 225, 45).
        assert!(hit((1225.0, 45.0), origin, 1.5, &s, 0.0));
        // Just left of the shape (CSS 99).
        assert!(!hit((1000.0 + 99.0 * 1.5, 45.0), origin, 1.5, &s, 0.0));
        // The margin makes the same point reachable.
        assert!(hit((1000.0 + 99.0 * 1.5, 45.0), origin, 1.5, &s, 2.0));
        // Below the shape.
        assert!(!hit((1225.0, 90.0), origin, 1.5, &s, 0.0));
        assert!(!hit((0.0, 0.0), origin, 0.0, &s, 0.0));
    }

    #[test]
    fn places_at_the_top_centre_of_the_work_area() {
        // 2560x1400 work area starting below nothing, 150% scale.
        let work = Rect::new(0.0, 0.0, 2560.0, 1400.0);
        let r = place_top_center(work, 1.5, (1300.0, 860.0));
        assert_eq!((r.w, r.h), (1950.0, 1290.0));
        assert_eq!((r.x, r.y), (305.0, 0.0));
        // A second monitor to the right, with a taskbar-sized offset at the top.
        let work2 = Rect::new(2560.0, 40.0, 1920.0, 1000.0);
        let r2 = place_top_center(work2, 1.0, (1300.0, 860.0));
        assert_eq!((r2.x, r2.y, r2.w, r2.h), (2870.0, 40.0, 1300.0, 860.0));
    }

    #[test]
    fn clamps_to_a_small_work_area() {
        let work = Rect::new(0.0, 0.0, 1024.0, 700.0);
        let r = place_top_center(work, 1.0, (1300.0, 860.0));
        assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, 1024.0, 700.0));
    }

    #[test]
    fn a_1366_by_768_screen_gets_the_whole_window_at_100_and_a_clamp_at_125() {
        let work = Rect::new(0.0, 0.0, 1366.0, 728.0);
        let r = place_top_center(work, 1.0, (1360.0, 860.0));
        assert_eq!((r.x, r.y, r.w, r.h), (3.0, 0.0, 1360.0, 728.0));
        let r = place_top_center(work, 1.25, (1360.0, 860.0));
        assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, 1366.0, 728.0));
    }

    #[test]
    fn full_screen_means_covering_the_monitor() {
        let mon = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(covers(Rect::new(0.0, 0.0, 1920.0, 1080.0), mon));
        assert!(covers(Rect::new(-8.0, -8.0, 1936.0, 1096.0), mon));
        // Maximised: stops above the taskbar.
        assert!(!covers(Rect::new(0.0, 0.0, 1920.0, 1040.0), mon));
        assert!(!covers(Rect::new(100.0, 100.0, 800.0, 600.0), mon));
    }

    const QUNS_NOT_PRESENT: i32 = 1;
    const QUNS_BUSY: i32 = 2;
    const QUNS_D3D: i32 = 3;
    const QUNS_PRESENTATION: i32 = 4;
    const QUNS_ACCEPTS: i32 = 5;
    const QUNS_QUIET: i32 = 6;

    #[test]
    fn a_full_screen_app_on_the_islands_monitor_hides_it() {
        assert!(hides_for_fullscreen(QUNS_BUSY, true));
        assert!(hides_for_fullscreen(QUNS_D3D, true));
        assert!(hides_for_fullscreen(QUNS_PRESENTATION, true));
    }

    #[test]
    fn a_desktop_replacement_that_covers_the_monitor_does_not_hide_it() {
        assert!(!hides_for_fullscreen(QUNS_ACCEPTS, true));
    }

    #[test]
    fn a_full_screen_app_on_another_monitor_does_not_hide_it() {
        assert!(!hides_for_fullscreen(QUNS_BUSY, false));
        assert!(!hides_for_fullscreen(QUNS_D3D, false));
    }

    #[test]
    fn other_notification_states_never_hide_it() {
        assert!(!hides_for_fullscreen(QUNS_NOT_PRESENT, true));
        assert!(!hides_for_fullscreen(QUNS_QUIET, true));
        assert!(!hides_for_fullscreen(0, true));
        assert!(!hides_for_fullscreen(-1, true));
    }
}
