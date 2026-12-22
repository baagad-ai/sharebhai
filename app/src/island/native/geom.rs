use phone_share::island::{Rect, place_top_center};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> PxRect {
        PxRect {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_empty(&self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    pub fn union(self, other: PxRect) -> PxRect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        PxRect::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    pub fn clamp_to(self, bounds: PxRect) -> PxRect {
        PxRect::new(
            self.left.clamp(bounds.left, bounds.right),
            self.top.clamp(bounds.top, bounds.bottom),
            self.right.clamp(bounds.left, bounds.right),
            self.bottom.clamp(bounds.top, bounds.bottom),
        )
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

pub const LARGEST_SHELL: (f64, f64) = (960.0, 300.0);
pub const SHADOW_REACH: (f64, f64, f64, f64) = (56.0, 30.0, 56.0, 82.0);
pub const DRAG_BAND: (f64, f64) = (720.0, 80.0);

pub fn envelope_logical() -> (f64, f64) {
    let w = LARGEST_SHELL.0 + SHADOW_REACH.0 + SHADOW_REACH.2;
    let h = LARGEST_SHELL.1 + SHADOW_REACH.1 + SHADOW_REACH.3;
    (w.max(DRAG_BAND.0), h.max(DRAG_BAND.1))
}

pub fn envelope(work: PxRect, scale: f64) -> PxRect {
    let area = Rect::new(
        f64::from(work.left),
        f64::from(work.top),
        f64::from(work.width()),
        f64::from(work.height()),
    );
    let placed = place_top_center(area, scale, envelope_logical());
    PxRect::new(
        placed.x as i32,
        placed.y as i32,
        (placed.x + placed.w) as i32,
        (placed.y + placed.h) as i32,
    )
}

pub fn scene_offset(envelope_w: i32, scene_w: i32) -> i32 {
    ((envelope_w - scene_w) / 2).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_envelope_is_the_same_size_for_every_scene_on_a_monitor() {
        let work = PxRect::new(0, 0, 2560, 1400);
        let a = envelope(work, 1.5);
        assert_eq!(a, envelope(work, 1.5));
        assert_eq!((a.width(), a.height()), (1608, 618));
        assert_eq!(a.left, (2560 - 1608) / 2);
        assert_eq!(a.top, 0);
    }

    #[test]
    fn the_envelope_is_clamped_to_a_small_work_area() {
        let work = PxRect::new(0, 0, 800, 300);
        let e = envelope(work, 2.0);
        assert!(e.width() <= 800 && e.height() <= 300);
    }

    #[test]
    fn the_envelope_covers_the_halo_and_the_top_band() {
        let (w, h) = envelope_logical();
        assert!(w >= DRAG_BAND.0 && h >= DRAG_BAND.1);
    }

    #[test]
    fn a_scene_is_centred_across_the_envelope() {
        assert_eq!(scene_offset(1000, 600), 200);
        assert_eq!(scene_offset(500, 600), 0);
    }

    #[test]
    fn union_ignores_an_empty_rect() {
        let a = PxRect::new(0, 0, 10, 10);
        assert_eq!(a.union(PxRect::default()), a);
        assert_eq!(PxRect::default().union(a), a);
        assert_eq!(
            a.union(PxRect::new(5, 5, 20, 12)),
            PxRect::new(0, 0, 20, 12)
        );
    }
}
