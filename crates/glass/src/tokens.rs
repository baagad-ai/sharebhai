#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: f64) -> Color {
        Color { r, g, b, a }
    }

    pub fn with_alpha(self, a: f64) -> Color {
        Color { a, ..self }
    }

    pub fn premultiplied(self) -> [f32; 4] {
        let a = self.a as f32;
        [
            self.r as f32 / 255.0 * a,
            self.g as f32 / 255.0 * a,
            self.b as f32 / 255.0 * a,
            a,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub inset: bool,
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub spread: f64,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub pos: f64,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radial {
    pub rx: f64,
    pub ry: f64,
    pub cx: f64,
    pub cy: f64,
    pub stops: &'static [Stop],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    pub angle: f64,
    pub stops: &'static [Stop],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeToken {
    pub weight: u16,
    pub size: f64,
    pub line: f64,
    pub mono: bool,
}

include!(concat!(env!("OUT_DIR"), "/tokens.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_colour_comes_from_the_tokens_file() {
        assert_eq!((SHELL.r, SHELL.g, SHELL.b), (12, 13, 16));
        assert_eq!(SHELL.a, 0.96);
    }

    #[test]
    fn the_resting_pill_radius_is_built_from_two_tokens() {
        assert_eq!(R_XL - SPACE_1, 24.0);
    }

    #[test]
    fn the_drop_shadow_has_two_layers_and_the_second_is_the_big_one() {
        assert_eq!(SHELL_DROP.len(), 2);
        assert_eq!(SHELL_DROP[1].blur, 70.0);
        assert_eq!(SHELL_DROP[1].spread, -14.0);
    }

    #[test]
    fn the_body_type_is_14_over_20() {
        assert_eq!((TYPE_BODY.size, TYPE_BODY.line), (14.0, 20.0));
    }
}
