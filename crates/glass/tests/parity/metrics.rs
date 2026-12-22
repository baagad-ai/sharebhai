pub const OUTSIDE_THRESHOLD: f64 = 0.08;
pub const OUTSIDE_MAX_FRACTION: f64 = 0.0025;
pub const INSIDE_THRESHOLD: f64 = 0.15;
pub const INSIDE_MAX_FRACTION: f64 = 0.04;
pub const SHADOW_MEAN_MAX: f64 = 2.0;
pub const SHADOW_PIXEL_MAX: f64 = 6.0;
pub const SHADOW_CORNER_PIXEL_MAX: f64 = 12.0;
pub const CORNER_BAND_CSS_PX: f64 = 2.0;
pub const INK_THRESHOLD: f64 = 0.1;
pub const TEXT_DILATE: i32 = 2;
pub const LAYOUT_TOLERANCE: f64 = 1.0;
pub const WIDTH_TOLERANCE_PX: f64 = 1.0;
pub const WIDTH_TOLERANCE_FRACTION: f64 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> IRect {
        IRect { x0, y0, x1, y1 }
    }

    pub fn width(&self) -> i32 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> i32 {
        self.y1 - self.y0
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    pub fn dilate(&self, by: i32) -> IRect {
        IRect::new(self.x0 - by, self.y0 - by, self.x1 + by, self.y1 + by)
    }

    pub fn clamp(&self, width: u32, height: u32) -> IRect {
        IRect::new(
            self.x0.clamp(0, width as i32),
            self.y0.clamp(0, height as i32),
            self.x1.clamp(0, width as i32),
            self.y1.clamp(0, height as i32),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub premul: Vec<[u8; 4]>,
}

impl Image {
    pub fn from_straight(width: u32, height: u32, rgba: &[u8]) -> Image {
        let premul = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                let a = p[3] as u32;
                let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
                [m(p[0]), m(p[1]), m(p[2]), p[3]]
            })
            .collect();
        Image {
            width,
            height,
            premul,
        }
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.premul[(y * self.width + x) as usize]
    }

    pub fn over(&self, x: u32, y: u32, backdrop: &Backdrop) -> [u8; 3] {
        composite_over(self.at(x, y), backdrop.at(x, y))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Solid([u8; 3]),
    Photo {
        width: u32,
        height: u32,
        rgb: Vec<[u8; 3]>,
    },
}

impl Backdrop {
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        match self {
            Backdrop::Solid(c) => *c,
            Backdrop::Photo { width, height, rgb } => {
                rgb[((y % height) * width + x % width) as usize]
            }
        }
    }
}

pub fn composite_over(px: [u8; 4], backdrop: [u8; 3]) -> [u8; 3] {
    let inv = 255 - px[3] as u32;
    let mix = |c: u8, b: u8| (c as u32 + (b as u32 * inv + 127) / 255).min(255) as u8;
    [
        mix(px[0], backdrop[0]),
        mix(px[1], backdrop[1]),
        mix(px[2], backdrop[2]),
    ]
}

pub fn max_delta(threshold: f64) -> f64 {
    35215.0 * threshold * threshold
}

fn rgb2y(c: [u8; 3]) -> f64 {
    c[0] as f64 * 0.29889531 + c[1] as f64 * 0.58662247 + c[2] as f64 * 0.11448223
}

fn rgb2i(c: [u8; 3]) -> f64 {
    c[0] as f64 * 0.59597799 - c[1] as f64 * 0.2741761 - c[2] as f64 * 0.32180189
}

fn rgb2q(c: [u8; 3]) -> f64 {
    c[0] as f64 * 0.21147017 - c[1] as f64 * 0.52261711 + c[2] as f64 * 0.31114694
}

pub fn yiq_delta(a: [u8; 3], b: [u8; 3]) -> f64 {
    let y = rgb2y(a) - rgb2y(b);
    let i = rgb2i(a) - rgb2i(b);
    let q = rgb2q(a) - rgb2q(b);
    0.5053 * y * y + 0.299 * i * i + 0.1957 * q * q
}

pub fn differs(a: [u8; 3], b: [u8; 3], threshold: f64) -> bool {
    yiq_delta(a, b) > max_delta(threshold)
}

pub fn premul_differs(a: [u8; 4], b: [u8; 4], threshold: f64) -> bool {
    differs([a[0], a[1], a[2]], [b[0], b[1], b[2]], threshold)
        || (a[3] as f64 - b[3] as f64).abs() > 255.0 * threshold
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    bits: Vec<bool>,
}

impl Mask {
    pub fn from_boxes(width: u32, height: u32, boxes: &[IRect], dilate: i32) -> Mask {
        let mut bits = vec![false; (width * height) as usize];
        for b in boxes {
            let r = b.dilate(dilate).clamp(width, height);
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    bits[(y as u32 * width + x as u32) as usize] = true;
                }
            }
        }
        Mask {
            width,
            height,
            bits,
        }
    }

    pub fn has(&self, x: u32, y: u32) -> bool {
        self.bits[(y * self.width + x) as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share {
    pub differing: u64,
    pub total: u64,
}

impl Share {
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.differing as f64 / self.total as f64
        }
    }
}

pub fn share_over(
    a: &Image,
    b: &Image,
    backdrop: &Backdrop,
    text: &Mask,
    inside: bool,
    threshold: f64,
) -> Share {
    let mut share = Share::default();
    for y in 0..a.height {
        for x in 0..a.width {
            if text.has(x, y) != inside {
                continue;
            }
            share.total += 1;
            if differs(a.over(x, y, backdrop), b.over(x, y, backdrop), threshold) {
                share.differing += 1;
            }
        }
    }
    share
}

pub fn share_premul(a: &Image, b: &Image, text: &Mask, inside: bool, threshold: f64) -> Share {
    let mut share = Share::default();
    for y in 0..a.height {
        for x in 0..a.width {
            if text.has(x, y) != inside {
                continue;
            }
            share.total += 1;
            if premul_differs(a.at(x, y), b.at(x, y), threshold) {
                share.differing += 1;
            }
        }
    }
    share
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AlphaError {
    pub mean: f64,
    pub max: f64,
    pub corner_max: f64,
    pub pixels: u64,
}

pub fn in_corner_zone(shell: IRect, radius: f64, band: f64, x: i32, y: i32) -> bool {
    if radius <= 0.0 {
        return false;
    }
    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
    let corners = [
        (
            shell.x0 as f64 + radius,
            shell.y0 as f64 + radius,
            -1.0,
            -1.0,
        ),
        (
            shell.x1 as f64 - radius,
            shell.y0 as f64 + radius,
            1.0,
            -1.0,
        ),
        (
            shell.x0 as f64 + radius,
            shell.y1 as f64 - radius,
            -1.0,
            1.0,
        ),
        (shell.x1 as f64 - radius, shell.y1 as f64 - radius, 1.0, 1.0),
    ];
    corners.iter().any(|&(cx, cy, sx, sy)| {
        let (dx, dy) = (px - cx, py - cy);
        dx * sx >= 0.0 && dy * sy >= 0.0 && ((dx * dx + dy * dy).sqrt() - radius).abs() <= band
    })
}

pub fn shadow_alpha_error(
    a: &Image,
    b: &Image,
    shell: IRect,
    radius: f64,
    band: f64,
) -> AlphaError {
    let mut sum = 0.0;
    let mut out = AlphaError::default();
    for y in 0..a.height {
        for x in 0..a.width {
            if shell.contains(x as i32, y as i32) {
                continue;
            }
            let (pa, pb) = (a.at(x, y)[3], b.at(x, y)[3]);
            if pa == 0 && pb == 0 {
                continue;
            }
            let e = (pa as f64 - pb as f64).abs();
            sum += e;
            if in_corner_zone(shell, radius, band, x as i32, y as i32) {
                out.corner_max = out.corner_max.max(e);
            } else {
                out.max = out.max.max(e);
            }
            out.pixels += 1;
        }
    }
    if out.pixels > 0 {
        out.mean = sum / out.pixels as f64;
    }
    out
}

pub fn ink_bbox(img: &Image, region: IRect) -> Option<IRect> {
    let r = region.clamp(img.width, img.height);
    if r.width() <= 0 || r.height() <= 0 {
        return None;
    }
    let mut channels: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            if x != r.x0 && x != r.x1 - 1 && y != r.y0 && y != r.y1 - 1 {
                continue;
            }
            let p = img.at(x as u32, y as u32);
            for (c, list) in channels.iter_mut().enumerate() {
                list.push(p[c]);
            }
        }
    }
    let mut bg = [0u8; 3];
    for (c, list) in channels.iter_mut().enumerate() {
        list.sort_unstable();
        bg[c] = list[list.len() / 2];
    }
    let mut found: Option<IRect> = None;
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let p = img.at(x as u32, y as u32);
            if differs([p[0], p[1], p[2]], bg, INK_THRESHOLD) {
                found = Some(match found {
                    None => IRect::new(x, y, x + 1, y + 1),
                    Some(f) => {
                        IRect::new(f.x0.min(x), f.y0.min(y), f.x1.max(x + 1), f.y1.max(y + 1))
                    }
                });
            }
        }
    }
    found
}

pub fn ink_within(web: Option<IRect>, native: Option<IRect>) -> Result<(), String> {
    match (web, native) {
        (None, None) => Ok(()),
        (Some(_), None) => Err("the native run has no ink".into()),
        (None, Some(_)) => Err("the web run has no ink".into()),
        (Some(w), Some(n)) => {
            let off = [
                (w.x0 - n.x0).abs(),
                (w.y0 - n.y0).abs(),
                (w.y1 - n.y1).abs(),
            ];
            if off.iter().any(|d| *d as f64 > LAYOUT_TOLERANCE) {
                return Err(format!(
                    "ink box moved: web {:?}, native {:?}",
                    (w.x0, w.y0, w.x1, w.y1),
                    (n.x0, n.y0, n.x1, n.y1)
                ));
            }
            let allowed = WIDTH_TOLERANCE_PX + WIDTH_TOLERANCE_FRACTION * w.width() as f64;
            let delta = (w.width() - n.width()).abs() as f64;
            if delta > allowed {
                return Err(format!(
                    "ink width differs by {delta} px, allowed {allowed:.2}"
                ));
            }
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl FBox {
    pub fn scaled(&self, k: f64) -> FBox {
        FBox {
            x: self.x * k,
            y: self.y * k,
            w: self.w * k,
            h: self.h * k,
        }
    }

    fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn within(&self, other: &FBox, tolerance: f64) -> bool {
        (self.x - other.x).abs() <= tolerance
            && (self.y - other.y).abs() <= tolerance
            && ((self.x + self.w) - (other.x + other.w)).abs() <= tolerance
            && ((self.y + self.h) - (other.y + other.h)).abs() <= tolerance
    }
}

pub fn match_layout(
    expected: &[(String, FBox)],
    found: &[(String, FBox)],
    tolerance: f64,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut taken = vec![false; found.len()];
    for (name, want) in expected {
        let (cx, cy) = want.centre();
        let best = found
            .iter()
            .enumerate()
            .filter(|(i, (kind, _))| !taken[*i] && kind == name)
            .min_by(|(_, (_, a)), (_, (_, b))| {
                let da = (a.centre().0 - cx).hypot(a.centre().1 - cy);
                let db = (b.centre().0 - cx).hypot(b.centre().1 - cy);
                da.total_cmp(&db)
            });
        match best {
            None => problems.push(format!("no native {name} near {:?}", (want.x, want.y))),
            Some((i, (_, got))) => {
                taken[i] = true;
                if !got.within(want, tolerance) {
                    problems.push(format!(
                        "{name} box is off by more than {tolerance} px: web {:?}, native {:?}",
                        (want.x, want.y, want.w, want.h),
                        (got.x, got.y, got.w, got.h)
                    ));
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Image {
        Image {
            width: w,
            height: h,
            premul: vec![px; (w * h) as usize],
        }
    }

    #[test]
    fn identical_colours_have_no_delta() {
        assert_eq!(yiq_delta([10, 20, 30], [10, 20, 30]), 0.0);
        assert!(!differs([10, 20, 30], [10, 20, 30], 0.0));
    }

    #[test]
    fn black_against_white_is_near_the_full_scale() {
        let d = yiq_delta([255, 255, 255], [0, 0, 0]);
        assert!((d - 32857.13).abs() < 1.0, "{d}");
    }

    #[test]
    fn the_threshold_squares_into_the_max_delta() {
        assert!((max_delta(0.1) - 352.15).abs() < 1e-9);
        assert!(differs([255, 255, 255], [0, 0, 0], 0.5));
        assert!(!differs([128, 128, 128], [129, 128, 128], 0.08));
        assert!(differs([128, 128, 128], [200, 128, 128], 0.08));
    }

    #[test]
    fn straight_alpha_converts_to_premultiplied() {
        let img = Image::from_straight(1, 1, &[200, 100, 50, 128]);
        assert_eq!(img.at(0, 0), [100, 50, 25, 128]);
    }

    #[test]
    fn compositing_over_a_backdrop_fills_the_missing_alpha() {
        assert_eq!(composite_over([0, 0, 0, 0], [5, 5, 7]), [5, 5, 7]);
        assert_eq!(
            composite_over([10, 20, 30, 255], [200, 200, 200]),
            [10, 20, 30]
        );
        assert_eq!(
            composite_over([0, 0, 0, 128], [255, 255, 255]),
            [127, 127, 127]
        );
    }

    #[test]
    fn dilation_grows_every_edge_and_clamps() {
        let r = IRect::new(5, 5, 10, 8).dilate(2);
        assert_eq!(r, IRect::new(3, 3, 12, 10));
        assert_eq!(IRect::new(-1, -1, 4, 4).clamp(3, 3), IRect::new(0, 0, 3, 3));
    }

    #[test]
    fn a_mask_covers_the_dilated_boxes_only() {
        let m = Mask::from_boxes(20, 10, &[IRect::new(5, 4, 8, 6)], 2);
        assert!(m.has(3, 2) && m.has(9, 7));
        assert!(!m.has(2, 2) && !m.has(10, 4) && !m.has(5, 8));
    }

    #[test]
    fn outside_and_inside_shares_split_on_the_mask() {
        let a = solid(10, 1, [0, 0, 0, 255]);
        let mut b = a.clone();
        b.premul[1] = [255, 255, 255, 255];
        b.premul[8] = [255, 255, 255, 255];
        let mask = Mask::from_boxes(10, 1, &[IRect::new(7, 0, 9, 1)], 0);
        let out = share_over(&a, &b, &Backdrop::Solid([0, 0, 0]), &mask, false, 0.08);
        let inn = share_over(&a, &b, &Backdrop::Solid([0, 0, 0]), &mask, true, 0.08);
        assert_eq!((out.differing, out.total), (1, 8));
        assert_eq!((inn.differing, inn.total), (1, 2));
        assert_eq!(out.fraction(), 0.125);
        let pm = share_premul(&a, &b, &mask, false, 0.08);
        assert_eq!(pm.differing, 1);
    }

    #[test]
    fn a_photo_backdrop_wraps_in_both_directions() {
        let photo = Backdrop::Photo {
            width: 2,
            height: 2,
            rgb: vec![[1, 1, 1], [2, 2, 2], [3, 3, 3], [4, 4, 4]],
        };
        assert_eq!(photo.at(0, 0), [1, 1, 1]);
        assert_eq!(photo.at(3, 0), [2, 2, 2]);
        assert_eq!(photo.at(1, 5), [4, 4, 4]);
        assert_eq!(Backdrop::Solid([9, 9, 9]).at(100, 100), [9, 9, 9]);
    }

    #[test]
    fn an_alpha_difference_counts_in_the_premultiplied_compare() {
        assert!(premul_differs([0, 0, 0, 0], [0, 0, 0, 100], 0.08));
        assert!(!premul_differs([0, 0, 0, 0], [0, 0, 0, 10], 0.08));
    }

    #[test]
    fn the_shadow_error_skips_the_shell_and_empty_pixels() {
        let a = solid(4, 1, [0, 0, 0, 10]);
        let mut b = a.clone();
        b.premul[0] = [0, 0, 0, 14];
        b.premul[3] = [0, 0, 0, 40];
        let e = shadow_alpha_error(&a, &b, IRect::new(3, 0, 4, 1), 0.0, 2.0);
        assert_eq!(e.pixels, 3);
        assert!((e.mean - 4.0 / 3.0).abs() < 1e-9);
        assert_eq!(e.max, 4.0);
        let empty = shadow_alpha_error(
            &solid(2, 2, [0; 4]),
            &solid(2, 2, [0; 4]),
            IRect::new(0, 0, 0, 0),
            0.0,
            2.0,
        );
        assert_eq!(empty, AlphaError::default());
    }

    #[test]
    fn the_corner_zone_is_the_arc_band_of_each_corner_and_nothing_else() {
        let shell = IRect::new(100, 50, 300, 150);
        let r = 20.0;
        assert!(in_corner_zone(shell, r, 2.0, 105, 55));
        assert!(in_corner_zone(shell, r, 2.0, 294, 55));
        assert!(in_corner_zone(shell, r, 2.0, 105, 144));
        assert!(in_corner_zone(shell, r, 2.0, 294, 144));
        assert!(in_corner_zone(shell, r, 2.0, 99, 69));
        assert!(!in_corner_zone(shell, r, 2.0, 200, 49));
        assert!(!in_corner_zone(shell, r, 2.0, 99, 100));
        assert!(!in_corner_zone(shell, r, 2.0, 200, 150));
        assert!(!in_corner_zone(shell, r, 2.0, 300, 100));
        assert!(!in_corner_zone(shell, r, 2.0, 108, 58));
        assert!(!in_corner_zone(shell, r, 2.0, 60, 20));
        assert!(!in_corner_zone(shell, 0.0, 2.0, 105, 55));
    }

    #[test]
    fn the_corner_band_reaches_two_device_pixels_either_side_of_the_arc() {
        let shell = IRect::new(0, 0, 200, 100);
        let r = 40.0;
        let on_arc = |d: f64| {
            let a = std::f64::consts::FRAC_PI_4;
            let (cx, cy) = (r, r);
            (
                (cx - (r + d) * a.cos() - 0.5).round() as i32,
                (cy - (r + d) * a.sin() - 0.5).round() as i32,
            )
        };
        let (x, y) = on_arc(1.5);
        assert!(in_corner_zone(shell, r, 2.0, x, y));
        let (x, y) = on_arc(-1.5);
        assert!(in_corner_zone(shell, r, 2.0, x, y));
        let (x, y) = on_arc(4.0);
        assert!(!in_corner_zone(shell, r, 2.0, x, y));
        let (x, y) = on_arc(-4.0);
        assert!(!in_corner_zone(shell, r, 2.0, x, y));
    }

    #[test]
    fn the_shadow_error_splits_the_worst_pixel_into_corner_and_rest() {
        let shell = IRect::new(10, 10, 30, 20);
        let mut a = solid(40, 30, [0, 0, 0, 40]);
        let mut b = a.clone();
        b.premul[(12 * 40 + 9) as usize] = [0, 0, 0, 52];
        b.premul[(25 * 40 + 20) as usize] = [0, 0, 0, 47];
        let e = shadow_alpha_error(&a, &b, shell, 6.0, 2.0);
        assert_eq!(e.corner_max, 12.0);
        assert_eq!(e.max, 7.0);
        a.premul[0] = [0, 0, 0, 0];
        assert!(e.mean > 0.0);
    }

    #[test]
    fn the_ink_box_wraps_pixels_unlike_the_background() {
        let mut img = solid(20, 10, [20, 20, 20, 255]);
        for x in 6..12 {
            img.premul[(4 * 20 + x) as usize] = [240, 240, 240, 255];
        }
        img.premul[(6 * 20 + 14) as usize] = [240, 240, 240, 255];
        let ink = ink_bbox(&img, IRect::new(2, 1, 18, 9)).unwrap();
        assert_eq!(ink, IRect::new(6, 4, 15, 7));
        assert_eq!(
            ink_bbox(&solid(5, 5, [1, 2, 3, 255]), IRect::new(0, 0, 5, 5)),
            None
        );
    }

    #[test]
    fn ink_boxes_pass_within_one_pixel_and_a_half_percent_of_width() {
        let w = IRect::new(10, 5, 110, 17);
        assert!(ink_within(Some(w), Some(IRect::new(11, 5, 111, 17))).is_ok());
        assert!(ink_within(Some(w), Some(IRect::new(10, 5, 111, 17))).is_ok());
        assert!(ink_within(Some(w), Some(IRect::new(10, 5, 112, 17))).is_err());
        assert!(ink_within(Some(w), Some(IRect::new(12, 5, 112, 17))).is_err());
        assert!(ink_within(Some(w), Some(IRect::new(10, 7, 110, 19))).is_err());
        assert!(ink_within(Some(w), None).is_err());
        assert!(ink_within(None, None).is_ok());
    }

    #[test]
    fn layout_matches_each_expected_box_to_its_nearest_native_one() {
        let b = |x, y, w, h| FBox { x, y, w, h };
        let want = vec![
            ("button".to_string(), b(100.0, 10.0, 60.0, 30.0)),
            ("button".to_string(), b(10.0, 10.0, 60.0, 30.0)),
        ];
        let got = vec![
            ("button".to_string(), b(10.5, 10.0, 60.0, 30.0)),
            ("button".to_string(), b(100.0, 10.0, 60.0, 30.0)),
        ];
        assert!(match_layout(&want, &got, 1.0).is_empty());
        let off = vec![
            ("button".to_string(), b(13.0, 10.0, 60.0, 30.0)),
            ("button".to_string(), b(100.0, 10.0, 60.0, 30.0)),
        ];
        assert_eq!(match_layout(&want, &off, 1.0).len(), 1);
        assert_eq!(match_layout(&want, &got[..1], 1.0).len(), 2);
        assert_eq!(match_layout(&want, &[], 1.0).len(), 2);
    }
}
