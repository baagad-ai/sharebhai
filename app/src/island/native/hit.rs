use phone_share::island::Shape;
use sharebhai_glass::{HitTarget, Point, Scene};

pub fn target_at(scene: &Scene, offset: (i32, i32), point: (i32, i32)) -> Option<&HitTarget> {
    let local = Point::new(f64::from(point.0 - offset.0), f64::from(point.1 - offset.1));
    scene
        .hits
        .iter()
        .rev()
        .find(|h| h.rect.device(scene.scale).contains(local))
        .map(|h| &h.target)
}

pub fn shape_of(scene: &Scene, offset: (i32, i32), mode: &str) -> Shape {
    let r = scene.shell.device(scene.scale);
    let s = scene.scale;
    Shape {
        x: (r.x0 + f64::from(offset.0)) / s,
        y: (r.y0 + f64::from(offset.1)) / s,
        w: r.width() / s,
        h: r.height() / s,
        mode: mode.to_string(),
        targets: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sharebhai_glass::{ActionId, HitRegion, LogicalRect};

    fn scene() -> Scene {
        let mut s = Scene::empty(2.0);
        s.shell = LogicalRect::new(10.0, 4.0, 210.0, 52.0);
        s.hits.push(HitRegion {
            rect: LogicalRect::new(10.0, 4.0, 210.0, 52.0),
            target: HitTarget::Body,
        });
        s.hits.push(HitRegion {
            rect: LogicalRect::new(150.0, 10.0, 200.0, 40.0),
            target: HitTarget::Action(ActionId::Allow),
        });
        s
    }

    #[test]
    fn the_topmost_region_wins() {
        let s = scene();
        assert_eq!(
            target_at(&s, (0, 0), (320, 40)),
            Some(&HitTarget::Action(ActionId::Allow))
        );
        assert_eq!(target_at(&s, (0, 0), (60, 20)), Some(&HitTarget::Body));
    }

    #[test]
    fn a_point_outside_every_region_is_nothing() {
        assert_eq!(target_at(&scene(), (0, 0), (2, 2)), None);
    }

    #[test]
    fn the_window_offset_is_taken_off_first() {
        assert_eq!(
            target_at(&scene(), (100, 0), (160, 20)),
            Some(&HitTarget::Body)
        );
    }

    #[test]
    fn the_shape_is_in_css_px_in_the_window() {
        let shape = shape_of(&scene(), (100, 0), "rest");
        assert_eq!(
            (shape.x, shape.y, shape.w, shape.h),
            (60.0, 4.0, 200.0, 48.0)
        );
    }
}
