use sharebhai_island_model::{BhaiState, IconName};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceShape {
    Eye {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        rot: Option<(f64, f64, f64)>,
    },
    Disc {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Light {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Stroke {
        d: &'static str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconShape {
    Path {
        d: &'static str,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
}

include!(concat!(env!("OUT_DIR"), "/shapes.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_face_has_two_eyes_and_two_lights() {
        let face = face_shapes(BhaiState::Rest);
        assert_eq!(face.len(), 4);
        assert!(matches!(face[0], FaceShape::Eye { x, .. } if x == 10.5));
    }

    #[test]
    fn the_worried_eyes_are_tilted() {
        let face = face_shapes(BhaiState::Worried);
        assert!(matches!(face[0], FaceShape::Eye { rot: Some((a, _, _)), .. } if a == -14.0));
    }

    #[test]
    fn the_plus_icon_is_one_path() {
        assert_eq!(icon_shapes(IconName::Plus).len(), 1);
    }
}
