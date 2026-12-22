use crate::LogicalRect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellShape {
    pub width: f64,
    pub height: f64,
    pub radius: f64,
}

impl ShellShape {
    pub fn of(rect: LogicalRect, radius: f64) -> ShellShape {
        ShellShape {
            width: rect.width(),
            height: rect.height(),
            radius,
        }
    }

    pub fn lerp(self, to: ShellShape, t: f64) -> ShellShape {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        ShellShape {
            width: mix(self.width, to.width),
            height: mix(self.height, to.height),
            radius: mix(self.radius, to.radius),
        }
    }

    pub fn rect_at(self, centre_x: f64, top: f64) -> LogicalRect {
        LogicalRect::new(
            centre_x - self.width / 2.0,
            top,
            centre_x + self.width / 2.0,
            top + self.height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ShellShape = ShellShape {
        width: 200.0,
        height: 60.0,
        radius: 30.0,
    };
    const B: ShellShape = ShellShape {
        width: 460.0,
        height: 172.0,
        radius: 28.0,
    };

    #[test]
    fn progress_zero_is_the_start_and_one_is_the_end() {
        assert_eq!(A.lerp(B, 0.0), A);
        assert_eq!(A.lerp(B, 1.0), B);
    }

    #[test]
    fn progress_outside_zero_to_one_is_held_at_the_ends() {
        assert_eq!(A.lerp(B, -0.5), A);
        assert_eq!(A.lerp(B, 3.0), B);
    }

    #[test]
    fn the_middle_is_halfway_and_the_shell_stays_top_centred() {
        let mid = A.lerp(B, 0.5);
        assert_eq!(mid.width, 330.0);
        assert_eq!(mid.height, 116.0);
        assert_eq!(mid.radius, 29.0);
        let rect = mid.rect_at(500.0, 30.0);
        assert_eq!(
            (rect.x0, rect.x1, rect.y0, rect.y1),
            (335.0, 665.0, 30.0, 146.0)
        );
    }
}
