use phone_share::island::Shape;

use super::geom::PxRect;

const MARGIN: f64 = 90.0;
const BAND_H: f64 = 80.0;
const BAND_HALF_W: f64 = 360.0;

pub fn catch_rect(shape: &Shape, window_css_w: f64, scale: f64, bounds: PxRect) -> PxRect {
    let near = (
        shape.x - MARGIN,
        shape.y - MARGIN,
        shape.x + shape.w + MARGIN,
        shape.y + shape.h + MARGIN,
    );
    let band = (
        window_css_w / 2.0 - BAND_HALF_W,
        0.0,
        window_css_w / 2.0 + BAND_HALF_W,
        BAND_H,
    );
    let px = |v: f64| (v * scale).round() as i32;
    PxRect::new(
        px(near.0.min(band.0)),
        px(near.1.min(band.1)),
        px(near.2.max(band.2)),
        px(near.3.max(band.3)),
    )
    .clamp_to(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use phone_share::island::drag_zone;

    fn shape() -> Shape {
        Shape {
            x: 216.0,
            y: 30.0,
            w: 400.0,
            h: 48.0,
            mode: "rest".into(),
            targets: Vec::new(),
        }
    }

    #[test]
    fn every_point_the_drag_zone_arms_is_inside_the_catcher() {
        let (s, w, scale) = (shape(), 832.0, 1.5);
        let bounds = PxRect::new(0, 0, (w * scale) as i32, (332.0 * scale) as i32);
        let rect = catch_rect(&s, w, scale, bounds);
        for y in 0..332 {
            for x in 0..832 {
                if drag_zone((f64::from(x), f64::from(y)), &s, w) {
                    let (px, py) = ((f64::from(x) * scale) as i32, (f64::from(y) * scale) as i32);
                    assert!(rect.contains(px, py), "({x},{y}) arms but is not caught");
                }
            }
        }
    }

    #[test]
    fn the_catcher_stays_inside_the_window() {
        let bounds = PxRect::new(0, 0, 500, 100);
        let rect = catch_rect(&shape(), 832.0, 1.5, bounds);
        assert!(rect.right <= 500 && rect.bottom <= 100);
    }
}
