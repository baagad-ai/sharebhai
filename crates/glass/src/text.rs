#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    pub ascent: f64,
    pub descent: f64,
    pub baseline: f64,
    pub height: f64,
}

pub fn chromium_line(
    ascent_units: f64,
    descent_units: f64,
    units_per_em: f64,
    size_px: f64,
    line_px: f64,
) -> LineBox {
    let ascent = (ascent_units * size_px / units_per_em).round();
    let descent = (descent_units * size_px / units_per_em).round();
    let half_leading = ((line_px - (ascent + descent)) / 2.0).floor();
    LineBox {
        ascent,
        descent,
        baseline: half_leading + ascent,
        height: line_px,
    }
}

pub fn device_baseline(top_device: f64, scale: f64, css_baseline: f64) -> f64 {
    ((top_device / scale + css_baseline) * scale).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_baseline_is_the_css_baseline_scaled_then_snapped() {
        assert_eq!(device_baseline(167.5, 1.25, 15.0), 186.0);
        assert_eq!(device_baseline(201.0, 1.5, 15.0), 224.0);
        assert_eq!(device_baseline(268.0, 2.0, 15.0), 298.0);
        assert_eq!(device_baseline(134.0, 1.0, 15.0), 149.0);
    }

    #[test]
    fn the_content_area_is_rounded_ascent_plus_rounded_descent() {
        let line = chromium_line(1000.0, 260.0, 1000.0, 14.0, 20.0);
        assert_eq!((line.ascent, line.descent), (14.0, 4.0));
    }

    #[test]
    fn the_leftover_of_the_line_is_split_with_the_top_half_floored() {
        let line = chromium_line(1000.0, 260.0, 1000.0, 14.0, 21.0);
        assert_eq!(line.baseline, 1.0 + 14.0);
    }

    #[test]
    fn a_line_shorter_than_its_content_pulls_the_baseline_up() {
        let line = chromium_line(1000.0, 260.0, 1000.0, 14.0, 16.0);
        assert_eq!(line.baseline, -1.0 + 14.0);
    }
}
