use sharebhai_glass::{DrawOp, Rect, Scene, ShellShape};

pub const MORPH_MS: i64 = 520;
pub const FRAME_MS: u32 = 16;
pub const BLINK_MS: u32 = 120;

const SPRING: [(f64, f64); 13] = [
    (0.0, 0.0),
    (0.02, 0.034),
    (0.042, 0.13),
    (0.102, 0.475),
    (0.154, 0.735),
    (0.205, 0.886),
    (0.265, 0.979),
    (0.326, 1.019),
    (0.373, 1.028),
    (0.434, 1.024),
    (0.56, 1.005),
    (0.69, 0.999),
    (1.0, 1.0),
];

pub fn spring(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let at = SPRING.iter().position(|(x, _)| *x >= t).unwrap_or(12);
    if at == 0 {
        return 0.0;
    }
    let ((x0, y0), (x1, y1)) = (SPRING[at - 1], SPRING[at]);
    y0 + (y1 - y0) * (t - x0) / (x1 - x0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    pub from: ShellShape,
    pub to: ShellShape,
    pub started: i64,
}

impl Morph {
    pub fn progress(&self, now: i64) -> f64 {
        ((now - self.started) as f64 / MORPH_MS as f64).clamp(0.0, 1.0)
    }

    pub fn done(&self, now: i64) -> bool {
        now - self.started >= MORPH_MS
    }

    pub fn shape(&self, now: i64) -> ShellShape {
        let e = spring(self.progress(now));
        let mix = |a: f64, b: f64| {
            let v = a + (b - a) * e;
            v.clamp(0.0, a.max(b))
        };
        ShellShape {
            width: mix(self.from.width, self.to.width),
            height: mix(self.from.height, self.to.height),
            radius: mix(self.from.radius, self.to.radius),
        }
    }
}

pub fn needs_morph(from: ShellShape, to: ShellShape) -> bool {
    (from.width - to.width).abs() >= 0.5 || (from.height - to.height).abs() >= 0.5
}

pub fn area(scene: &Scene) -> f64 {
    scene.shell.width() * scene.shell.height()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Damage {
    Same,
    Region(Rect),
    Full,
}

const SPILL_PX: f64 = 24.0;

fn op_rect(op: &DrawOp) -> Option<Rect> {
    match op {
        DrawOp::Shell { .. } | DrawOp::Clip { .. } => None,
        DrawOp::Bhai { rect, .. }
        | DrawOp::Text { rect, .. }
        | DrawOp::Progress { rect, .. }
        | DrawOp::Button { rect, .. }
        | DrawOp::Panel { rect, .. }
        | DrawOp::Shape { rect, .. }
        | DrawOp::Target { rect, .. }
        | DrawOp::Icon { rect, .. }
        | DrawOp::Chip { rect, .. }
        | DrawOp::Highlight { rect, .. }
        | DrawOp::Thumb { rect, .. } => Some(rect.0),
    }
}

pub fn damage(old: &Scene, new: &Scene) -> Damage {
    if old.scale != new.scale
        || old.shell != new.shell
        || old.reach != new.reach
        || old.shadow != new.shadow
        || old.ops.len() != new.ops.len()
    {
        return Damage::Full;
    }
    let mut region: Option<Rect> = None;
    for (a, b) in old.ops.iter().zip(&new.ops) {
        if a == b {
            continue;
        }
        let (Some(ra), Some(rb)) = (op_rect(a), op_rect(b)) else {
            return Damage::Full;
        };
        let both = ra.union(rb);
        region = Some(region.map_or(both, |r| r.union(both)));
    }
    let Some(r) = region else {
        return Damage::Same;
    };
    let grow = SPILL_PX;
    let s = new.scale;
    let shell = new.shell.0;
    Damage::Region(Rect::new(
        (r.x0 - grow).max(shell.x0) * s,
        (r.y0 - grow).max(shell.y0) * s,
        (r.x1 + grow).min(shell.x1) * s,
        (r.y1 + grow).min(shell.y1) * s,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sharebhai_glass::{BhaiState, LogicalRect};

    fn shape(w: f64, h: f64, r: f64) -> ShellShape {
        ShellShape {
            width: w,
            height: h,
            radius: r,
        }
    }

    fn bhai(state: BhaiState) -> DrawOp {
        DrawOp::Bhai {
            rect: LogicalRect::new(10.0, 10.0, 34.0, 34.0),
            state,
        }
    }

    fn text(s: &str) -> DrawOp {
        DrawOp::Chip {
            rect: LogicalRect::new(50.0, 12.0, 200.0, 30.0),
            label: s.into(),
        }
    }

    fn scene(ops: Vec<DrawOp>) -> Scene {
        let mut s = Scene::empty(1.5);
        s.shell = LogicalRect::new(0.0, 0.0, 400.0, 48.0);
        s.ops = ops;
        s
    }

    #[test]
    fn the_spring_starts_at_zero_and_ends_at_one() {
        assert_eq!(spring(0.0), 0.0);
        assert_eq!(spring(1.0), 1.0);
        assert_eq!(spring(5.0), 1.0);
        assert_eq!(spring(-1.0), 0.0);
    }

    #[test]
    fn the_spring_passes_the_stops_of_the_web_curve() {
        assert!((spring(0.102) - 0.475).abs() < 1e-9);
        assert!((spring(0.373) - 1.028).abs() < 1e-9);
        let mid = spring(0.0710);
        assert!(mid > 0.13 && mid < 0.475);
    }

    #[test]
    fn a_morph_runs_for_the_web_duration() {
        let m = Morph {
            from: shape(400.0, 48.0, 22.0),
            to: shape(460.0, 92.0, 28.0),
            started: 1000,
        };
        assert_eq!(MORPH_MS, 520);
        assert!(!m.done(1519));
        assert!(m.done(1520));
        assert_eq!(m.shape(1000), m.from);
        assert_eq!(m.shape(1520), m.to);
    }

    #[test]
    fn a_growing_morph_never_exceeds_the_target_box() {
        let m = Morph {
            from: shape(400.0, 48.0, 22.0),
            to: shape(460.0, 92.0, 28.0),
            started: 0,
        };
        for t in (0..=520).step_by(8) {
            let s = m.shape(t);
            assert!(s.width <= 460.0 && s.height <= 92.0, "{t}: {s:?}");
        }
    }

    #[test]
    fn a_shrinking_morph_dips_under_the_target_like_the_web_clip() {
        let m = Morph {
            from: shape(460.0, 92.0, 28.0),
            to: shape(400.0, 48.0, 22.0),
            started: 0,
        };
        let low = (0..=520)
            .step_by(8)
            .map(|t| m.shape(t).height)
            .fold(f64::MAX, f64::min);
        assert!(low < 48.0 && low > 40.0, "{low}");
        for t in (0..=520).step_by(8) {
            assert!(m.shape(t).height <= 92.0);
        }
    }

    #[test]
    fn only_a_size_change_needs_a_morph() {
        let a = shape(400.0, 48.0, 22.0);
        assert!(!needs_morph(a, shape(400.2, 48.0, 30.0)));
        assert!(needs_morph(a, shape(460.0, 48.0, 22.0)));
        assert!(needs_morph(a, shape(400.0, 92.0, 22.0)));
    }

    #[test]
    fn identical_scenes_have_no_damage() {
        let a = scene(vec![bhai(BhaiState::Rest), text("hello")]);
        assert_eq!(damage(&a, &a.clone()), Damage::Same);
    }

    #[test]
    fn a_blink_damages_only_around_bhai() {
        let a = scene(vec![bhai(BhaiState::Rest), text("hello")]);
        let b = scene(vec![bhai(BhaiState::Blink), text("hello")]);
        let Damage::Region(r) = damage(&a, &b) else {
            panic!("region")
        };
        assert!(r.x0 <= 10.0 * 1.5 && r.x1 >= 34.0 * 1.5);
        assert!(r.x1 < 50.0 * 1.5 + 40.0, "{r:?}");
    }

    #[test]
    fn damage_never_leaves_the_shell() {
        let a = scene(vec![bhai(BhaiState::Rest)]);
        let b = scene(vec![bhai(BhaiState::Blink)]);
        let Damage::Region(r) = damage(&a, &b) else {
            panic!("region")
        };
        assert!(r.x0 >= 0.0 && r.y0 >= 0.0);
        assert!(r.x1 <= 400.0 * 1.5 && r.y1 <= 48.0 * 1.5, "{r:?}");
    }

    #[test]
    fn a_changed_line_damages_the_text_and_nothing_else_changes() {
        let a = scene(vec![bhai(BhaiState::Rest), text("hello")]);
        let b = scene(vec![bhai(BhaiState::Rest), text("world")]);
        let Damage::Region(r) = damage(&a, &b) else {
            panic!("region")
        };
        assert!(r.x0 > 10.0 * 1.5);
        assert!(r.x1 >= 200.0 * 1.5);
    }

    #[test]
    fn a_changed_shell_or_op_count_repaints_everything() {
        let a = scene(vec![bhai(BhaiState::Rest)]);
        let mut b = a.clone();
        b.shell = LogicalRect::new(0.0, 0.0, 460.0, 92.0);
        assert_eq!(damage(&a, &b), Damage::Full);
        let c = scene(vec![bhai(BhaiState::Rest), text("x")]);
        assert_eq!(damage(&a, &c), Damage::Full);
    }

    #[test]
    fn a_changed_shell_op_repaints_everything() {
        let shell = |r| DrawOp::Shell {
            rect: LogicalRect::new(0.0, 0.0, 400.0, 48.0),
            radius: r,
        };
        let a = scene(vec![shell(22.0)]);
        let b = scene(vec![shell(24.0)]);
        assert_eq!(damage(&a, &b), Damage::Full);
    }
}
