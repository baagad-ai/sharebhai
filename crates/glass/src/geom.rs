use crate::tokens::Shadow;
use kurbo::Rect;

pub fn rrect_cover(px: f64, py: f64, rect: Rect, radius: f64) -> f32 {
    let cx = (rect.x0 + rect.x1) / 2.0;
    let cy = (rect.y0 + rect.y1) / 2.0;
    let hw = rect.width() / 2.0;
    let hh = rect.height() / 2.0;
    let r = radius.min(hw).min(hh).max(0.0);
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let d = outside + qx.max(qy).min(0.0) - r;
    (0.5 - d).clamp(0.0, 1.0) as f32
}

pub fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    if sigma <= 0.0 {
        return vec![1.0];
    }
    let radius = (sigma * 3.0).ceil() as i32;
    let mut k: Vec<f32> = (-radius..=radius)
        .map(|i| (-(i as f64).powi(2) / (2.0 * sigma * sigma)).exp() as f32)
        .collect();
    let sum: f32 = k.iter().sum();
    for v in &mut k {
        *v /= sum;
    }
    k
}

pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

impl Mask {
    pub fn zeros(width: usize, height: usize) -> Mask {
        Mask {
            width,
            height,
            data: vec![0.0; width * height],
        }
    }

    pub fn from_rrect(width: usize, height: usize, rect: Rect, radius: f64) -> Mask {
        let mut m = Mask::zeros(width, height);
        let y0 = (rect.y0.floor() as isize - 1).max(0) as usize;
        let y1 = ((rect.y1.ceil() as isize + 1).max(0) as usize).min(height);
        let x0 = (rect.x0.floor() as isize - 1).max(0) as usize;
        let x1 = ((rect.x1.ceil() as isize + 1).max(0) as usize).min(width);
        for y in y0..y1 {
            for x in x0..x1 {
                m.data[y * width + x] = rrect_cover(x as f64 + 0.5, y as f64 + 0.5, rect, radius);
            }
        }
        m
    }

    pub fn blur(&mut self, sigma: f64) {
        if sigma <= 0.0 {
            return;
        }
        let kernel = gaussian_kernel(sigma);
        let radius = kernel.len() / 2;
        let (w, h) = (self.width, self.height);
        let mut tmp = vec![0.0f32; w * h];
        let mut live = vec![false; h];
        let mut padded = vec![0.0f32; w + 2 * radius];
        for y in 0..h {
            let row = &self.data[y * w..(y + 1) * w];
            if row.iter().all(|v| *v == 0.0) {
                continue;
            }
            live[y] = true;
            padded[radius..radius + w].copy_from_slice(row);
            let out = &mut tmp[y * w..(y + 1) * w];
            for (k, weight) in kernel.iter().enumerate() {
                for (o, s) in out.iter_mut().zip(&padded[k..k + w]) {
                    *o += weight * s;
                }
            }
        }
        for y in 0..h {
            let out = &mut self.data[y * w..(y + 1) * w];
            out.fill(0.0);
            for (k, weight) in kernel.iter().enumerate() {
                let Some(sy) = (y + k).checked_sub(radius) else {
                    continue;
                };
                if sy >= h || !live[sy] {
                    continue;
                }
                for (o, s) in out.iter_mut().zip(&tmp[sy * w..(sy + 1) * w]) {
                    *o += weight * s;
                }
            }
        }
    }

    pub fn sample(&self, u: f64, v: f64) -> f32 {
        let x0 = u.floor();
        let y0 = v.floor();
        let (fx, fy) = ((u - x0) as f32, (v - y0) as f32);
        let at = |x: f64, y: f64| -> f32 {
            let xi = (x as isize).clamp(0, self.width as isize - 1) as usize;
            let yi = (y as isize).clamp(0, self.height as isize - 1) as usize;
            self.data[yi * self.width + xi]
        };
        let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1.0, y0) * fx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - fx) + at(x0 + 1.0, y0 + 1.0) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

pub fn shadow_rect(shell: Rect, shadow: &Shadow, scale: f64) -> (Rect, f64) {
    let spread = shadow.spread * scale;
    let rect = Rect::new(
        shell.x0 - spread + shadow.x * scale,
        shell.y0 - spread + shadow.y * scale,
        shell.x1 + spread + shadow.x * scale,
        shell.y1 + spread + shadow.y * scale,
    );
    (rect, spread)
}

pub fn raw_reach_of(shadows: &[Shadow], scale: f64) -> crate::Reach {
    let mut reach = crate::Reach::default();
    for s in shadows.iter().filter(|s| !s.inset) {
        let extent = (s.blur + s.spread) * scale;
        reach.left = reach.left.max(extent - s.x * scale);
        reach.right = reach.right.max(extent + s.x * scale);
        reach.top = reach.top.max(extent - s.y * scale);
        reach.bottom = reach.bottom.max(extent + s.y * scale);
    }
    reach
}

pub fn reach_of(shadows: &[Shadow], scale: f64) -> crate::Reach {
    let reach = raw_reach_of(shadows, scale);
    let left = reach.left.round();
    let top = reach.top.round();
    crate::Reach {
        left,
        top,
        right: (reach.left + reach.right).round() - left,
        bottom: (reach.top + reach.bottom).round() - top,
    }
}

pub fn over_premultiplied(dst: &mut [f32; 4], src: [f32; 4]) {
    let k = 1.0 - src[3];
    for i in 0..4 {
        dst[i] = src[i] + dst[i] * k;
    }
}

const MIN_BLUR_SIGMA_PX: f64 = 6.0;

fn downscale_factor(sigma: f64, max_factor: usize) -> usize {
    let mut f = 1;
    while f * 2 <= max_factor && sigma / (f * 2) as f64 >= MIN_BLUR_SIGMA_PX {
        f *= 2;
    }
    f
}

fn shadow_mask(
    width: usize,
    height: usize,
    rect: Rect,
    radius: f64,
    sigma: f64,
    max_factor: usize,
) -> impl Fn(usize, usize) -> f32 {
    let f = downscale_factor(sigma, max_factor);
    let fd = f as f64;
    let (dw, dh) = (width.div_ceil(f) + 2, height.div_ceil(f) + 2);
    let small = Rect::new(rect.x0 / fd, rect.y0 / fd, rect.x1 / fd, rect.y1 / fd);
    let mut mask = Mask::from_rrect(dw, dh, small, radius / fd);
    mask.blur(sigma / fd);
    move |x, y| {
        if f == 1 {
            mask.data[y * dw + x]
        } else {
            mask.sample((x as f64 + 0.5) / fd - 0.5, (y as f64 + 0.5) / fd - 0.5)
        }
    }
}

pub fn outer_shadow_pixels(
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    shadows: &[Shadow],
    scale: f64,
) -> Vec<[f32; 4]> {
    outer_shadow_pixels_with(width, height, shell, radius, shadows, scale, 8)
}

struct ShadowLayer {
    mask: Mask,
    f: usize,
    color: [f32; 4],
    x0: Vec<usize>,
    x1: Vec<usize>,
    fx: Vec<f32>,
}

fn shadow_layer(
    width: usize,
    height: usize,
    rect: Rect,
    radius: f64,
    sigma: f64,
    color: [f32; 4],
) -> ShadowLayer {
    let f = downscale_factor(sigma, 8);
    let fd = f as f64;
    let (dw, dh) = (width.div_ceil(f) + 2, height.div_ceil(f) + 2);
    let small = Rect::new(rect.x0 / fd, rect.y0 / fd, rect.x1 / fd, rect.y1 / fd);
    let mut mask = Mask::from_rrect(dw, dh, small, radius / fd);
    mask.blur(sigma / fd);
    let (mut x0, mut x1, mut fx) = (
        Vec::with_capacity(width),
        Vec::with_capacity(width),
        Vec::with_capacity(width),
    );
    for x in 0..width {
        let u = (x as f64 + 0.5) / fd - 0.5;
        let base = u.floor();
        x0.push((base as isize).clamp(0, dw as isize - 1) as usize);
        x1.push((base as isize + 1).clamp(0, dw as isize - 1) as usize);
        fx.push((u - base) as f32);
    }
    let _ = height;
    ShadowLayer {
        mask,
        f,
        color,
        x0,
        x1,
        fx,
    }
}

impl ShadowLayer {
    fn row(&self, y: usize) -> (&[f32], &[f32], f32) {
        let v = (y as f64 + 0.5) / self.f as f64 - 0.5;
        let base = v.floor();
        let w = self.mask.width;
        let last = self.mask.height as isize - 1;
        let r0 = (base as isize).clamp(0, last) as usize;
        let r1 = (base as isize + 1).clamp(0, last) as usize;
        (
            &self.mask.data[r0 * w..(r0 + 1) * w],
            &self.mask.data[r1 * w..(r1 + 1) * w],
            (v - base) as f32,
        )
    }
}

pub fn outer_shadow_pixels_with(
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    shadows: &[Shadow],
    scale: f64,
    max_factor: usize,
) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; width * height];
    for shadow in shadows.iter().rev().filter(|s| !s.inset) {
        let (rect, spread) = shadow_rect(shell, shadow, scale);
        let cover = shadow_mask(
            width,
            height,
            rect,
            (radius + spread).max(0.0),
            shadow.blur * scale / 2.0,
            max_factor,
        );
        let c = shadow.color.premultiplied();
        for y in 0..height {
            for (x, px) in out[y * width..(y + 1) * width].iter_mut().enumerate() {
                let k = cover(x, y);
                if k > 0.0 {
                    over_premultiplied(px, [c[0] * k, c[1] * k, c[2] * k, c[3] * k]);
                }
            }
        }
    }
    let y0 = (shell.y0.floor() as isize - 1).max(0) as usize;
    let y1 = ((shell.y1.ceil() as isize + 1).max(0) as usize).min(height);
    let x0 = (shell.x0.floor() as isize - 1).max(0) as usize;
    let x1 = ((shell.x1.ceil() as isize + 1).max(0) as usize).min(width);
    for y in y0..y1 {
        for x in x0..x1 {
            let keep = 1.0 - rrect_cover(x as f64 + 0.5, y as f64 + 0.5, shell, radius);
            for v in out[y * width + x].iter_mut() {
                *v *= keep;
            }
        }
    }
    out
}

fn alpha_only_shadow(
    out: &mut [u8],
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    layers: &[Layer],
) {
    let r = radius
        .min(shell.width() / 2.0)
        .min(shell.height() / 2.0)
        .max(0.0);
    let mut row = vec![0.0f32; width];
    for y in 0..height {
        let yc = y as f64 + 0.5;
        row.fill(0.0);
        let (solid_lo, solid_hi) = if yc > shell.y0 + 1.0 && yc < shell.y1 - 1.0 {
            let inner = if yc > shell.y0 + r + 1.0 && yc < shell.y1 - r - 1.0 {
                0.0
            } else {
                r
            };
            (
                (shell.x0 + inner + 1.0).ceil().max(0.0) as usize,
                ((shell.x1 - inner - 1.0).floor().max(0.0) as usize).min(width),
            )
        } else {
            (width, width)
        };
        for layer in layers {
            if let Layer::Broad { fx, fy, alpha } = layer {
                let ay = alpha * fy[y];
                if ay <= 0.0 {
                    continue;
                }
                for (v, f) in row.iter_mut().zip(fx) {
                    let a = ay * f;
                    *v = a + *v * (1.0 - a);
                }
            }
        }
        for layer in layers {
            if let Layer::Sharp {
                rect,
                radius,
                sigma,
                reach,
                alpha,
            } = layer
            {
                if yc < rect.y0 - reach || yc > rect.y1 + reach {
                    continue;
                }
                let lo = (rect.x0 - reach).floor().max(0.0) as usize;
                let hi = ((rect.x1 + reach).ceil().max(0.0) as usize).min(width);
                for (x, v) in row.iter_mut().enumerate().take(hi).skip(lo) {
                    if x >= solid_lo && x < solid_hi {
                        continue;
                    }
                    let a = alpha * sharp_alpha(*rect, *radius, *sigma, *reach, x as f64 + 0.5, yc);
                    *v = a + *v * (1.0 - a);
                }
            }
        }
        let near_y = yc > shell.y0 - 1.0 && yc < shell.y1 + 1.0;
        let line = &mut out[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            if x >= solid_lo && x < solid_hi {
                continue;
            }
            let acc = row[x];
            if acc <= 0.0 {
                continue;
            }
            let xc = x as f64 + 0.5;
            let keep = if near_y && xc > shell.x0 - 1.0 && xc < shell.x1 + 1.0 {
                1.0 - rrect_cover(xc, yc, shell, radius)
            } else {
                1.0
            };
            line[x * 4 + 3] = (acc * keep * 255.0 + 0.5) as u8;
        }
    }
}

fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let y = 1.0 - poly * (-x * x).exp();
    if x >= 0.0 { y } else { -y }
}

const SHARP_SIGMA_PX: f64 = 4.0;
const BROAD_FIT: f64 = 4.0;
const SHARP_SIGMA_FACTOR: f64 = 0.7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowFit {
    #[default]
    Plain,
    Surface,
    Morph,
}

type MaskRow<'a> = (&'a [f32], &'a [f32], f32);

enum Layer {
    Blurred(ShadowLayer),
    Broad {
        fx: Vec<f32>,
        fy: Vec<f32>,
        alpha: f32,
    },
    Sharp {
        rect: Rect,
        radius: f64,
        sigma: f64,
        reach: f64,
        alpha: f32,
    },
}

fn box_profile(len: usize, lo: f64, hi: f64, sigma: f64) -> Vec<f32> {
    let k = 1.0 / (sigma * std::f64::consts::SQRT_2);
    (0..len)
        .map(|i| {
            let c = i as f64 + 0.5;
            (0.5 * (erf((c - lo) * k) - erf((c - hi) * k))) as f32
        })
        .collect()
}

fn sharp_alpha(rect: Rect, radius: f64, sigma: f64, reach: f64, xc: f64, yc: f64) -> f32 {
    if xc < rect.x0 - reach || xc > rect.x1 + reach || yc < rect.y0 - reach || yc > rect.y1 + reach
    {
        return 0.0;
    }
    let cx = (rect.x0 + rect.x1) / 2.0;
    let cy = (rect.y0 + rect.y1) / 2.0;
    let hw = rect.width() / 2.0;
    let hh = rect.height() / 2.0;
    let r = radius.min(hw).min(hh).max(0.0);
    let qx = (xc - cx).abs() - (hw - r);
    let qy = (yc - cy).abs() - (hh - r);
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
    (0.5 * (1.0 - erf(d / (sigma * std::f64::consts::SQRT_2)))) as f32
}

fn build_layer(
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    shadow: &Shadow,
    scale: f64,
    fit: ShadowFit,
) -> Layer {
    let (rect, spread) = shadow_rect(shell, shadow, scale);
    let sigma = shadow.blur * scale / 2.0;
    let color = shadow.color.premultiplied();
    if fit != ShadowFit::Plain {
        if sigma < SHARP_SIGMA_PX {
            let snap = |v: f64| (v + 0.5).floor();
            let rect = Rect::new(snap(rect.x0), snap(rect.y0), snap(rect.x1), snap(rect.y1));
            let sigma = (sigma * sigma + 1.0 / 12.0).sqrt() * SHARP_SIGMA_FACTOR;
            return Layer::Sharp {
                rect,
                radius: (radius + spread).max(0.0),
                sigma,
                reach: sigma * 4.0 + 1.0,
                alpha: color[3],
            };
        }
        if fit == ShadowFit::Morph
            || (rect.width() >= BROAD_FIT * sigma && rect.height() >= BROAD_FIT * sigma)
        {
            return Layer::Broad {
                fx: box_profile(width, rect.x0, rect.x1, sigma),
                fy: box_profile(height, rect.y0, rect.y1, sigma),
                alpha: color[3],
            };
        }
    }
    Layer::Blurred(shadow_layer(
        width,
        height,
        rect,
        (radius + spread).max(0.0),
        sigma,
        color,
    ))
}

pub fn shell_shadow_bgra(
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    shadows: &[Shadow],
    scale: f64,
    fit: ShadowFit,
) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    shell_shadow_into(&mut out, width, height, shell, radius, shadows, scale, fit);
    out
}

#[allow(
    clippy::too_many_arguments,
    reason = "a flat geometry call that mirrors shell_shadow_bgra"
)]
pub fn shell_shadow_into(
    out: &mut [u8],
    width: usize,
    height: usize,
    shell: Rect,
    radius: f64,
    shadows: &[Shadow],
    scale: f64,
    fit: ShadowFit,
) {
    assert_eq!(out.len(), width * height * 4);
    out.fill(0);
    let layers: Vec<Layer> = shadows
        .iter()
        .rev()
        .filter(|s| !s.inset)
        .map(|shadow| build_layer(width, height, shell, radius, shadow, scale, fit))
        .collect();
    if layers.iter().all(|l| !matches!(l, Layer::Blurred(_))) {
        alpha_only_shadow(out, width, height, shell, radius, &layers);
        return;
    }
    let r = radius
        .min(shell.width() / 2.0)
        .min(shell.height() / 2.0)
        .max(0.0);
    for y in 0..height {
        let yc = y as f64 + 0.5;
        let rows: Vec<Option<MaskRow>> = layers
            .iter()
            .map(|l| match l {
                Layer::Blurred(l) => Some(l.row(y)),
                _ => None,
            })
            .collect();
        let (solid_lo, solid_hi) = if yc > shell.y0 + 1.0 && yc < shell.y1 - 1.0 {
            let inner = if yc > shell.y0 + r + 1.0 && yc < shell.y1 - r - 1.0 {
                0.0
            } else {
                r
            };
            (
                (shell.x0 + inner + 1.0).ceil().max(0.0) as usize,
                ((shell.x1 - inner - 1.0).floor().max(0.0) as usize).min(width),
            )
        } else {
            (width, width)
        };
        let line = &mut out[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            if x >= solid_lo && x < solid_hi {
                continue;
            }
            let xc = x as f64 + 0.5;
            let mut acc = [0.0f32; 4];
            for (layer, row) in layers.iter().zip(&rows) {
                match (layer, row) {
                    (Layer::Blurred(layer), Some((top, bottom, fy))) => {
                        let (a, b) = (layer.x0[x], layer.x1[x]);
                        let fx = layer.fx[x];
                        let t = top[a] * (1.0 - fx) + top[b] * fx;
                        let u = bottom[a] * (1.0 - fx) + bottom[b] * fx;
                        let k = t * (1.0 - fy) + u * fy;
                        if k > 0.0 {
                            let c = layer.color;
                            over_premultiplied(&mut acc, [c[0] * k, c[1] * k, c[2] * k, c[3] * k]);
                        }
                    }
                    (Layer::Broad { fx, fy, alpha }, _) => {
                        let a = alpha * fx[x] * fy[y];
                        over_premultiplied(&mut acc, [0.0, 0.0, 0.0, a]);
                    }
                    (
                        Layer::Sharp {
                            rect,
                            radius,
                            sigma,
                            reach,
                            alpha,
                        },
                        _,
                    ) => {
                        let a = alpha * sharp_alpha(*rect, *radius, *sigma, *reach, xc, yc);
                        over_premultiplied(&mut acc, [0.0, 0.0, 0.0, a]);
                    }
                    _ => {}
                }
            }
            let keep = if xc > shell.x0 - 1.0
                && xc < shell.x1 + 1.0
                && yc > shell.y0 - 1.0
                && yc < shell.y1 + 1.0
            {
                1.0 - rrect_cover(xc, yc, shell, radius)
            } else {
                1.0
            };
            let o = x * 4;
            line[o] = (acc[2] * keep * 255.0 + 0.5) as u8;
            line[o + 1] = (acc[1] * keep * 255.0 + 0.5) as u8;
            line[o + 2] = (acc[0] * keep * 255.0 + 0.5) as u8;
            line[o + 3] = (acc[3] * keep * 255.0 + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{R_XL, SHELL_DROP, SPACE_1};

    #[test]
    fn the_kernel_sums_to_one() {
        let k = gaussian_kernel(5.0);
        assert!((k.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!(k.len() % 2, 1);
    }

    #[test]
    fn a_pixel_inside_a_rounded_rect_is_covered_and_one_outside_is_not() {
        let r = Rect::new(10.0, 10.0, 90.0, 50.0);
        assert_eq!(rrect_cover(50.0, 30.0, r, 20.0), 1.0);
        assert_eq!(rrect_cover(5.0, 30.0, r, 20.0), 0.0);
        assert_eq!(rrect_cover(10.5, 10.5, r, 20.0), 0.0);
    }

    #[test]
    fn an_edge_pixel_is_half_covered() {
        let r = Rect::new(10.0, 10.0, 90.0, 50.0);
        let c = rrect_cover(10.0, 30.0, r, 20.0);
        assert!((c - 0.5).abs() < 1e-6);
    }

    #[test]
    fn blurring_keeps_the_total_amount() {
        let mut m = Mask::from_rrect(200, 120, Rect::new(60.0, 40.0, 140.0, 80.0), 10.0);
        let before: f32 = m.data.iter().sum();
        m.blur(6.0);
        let after: f32 = m.data.iter().sum();
        assert!((before - after).abs() / before < 1e-3);
    }

    #[test]
    fn a_big_blurred_rect_is_half_at_its_straight_edge_and_full_inside() {
        let mut m = Mask::from_rrect(400, 400, Rect::new(50.0, 50.0, 350.0, 350.0), 0.0);
        m.blur(10.0);
        assert!((m.data[200 * 400 + 50] - 0.5).abs() < 0.02);
        assert!(m.data[200 * 400 + 200] > 0.999);
    }

    #[test]
    fn the_shell_drop_reaches_56_30_56_82_at_scale_one() {
        let reach = reach_of(&SHELL_DROP, 1.0);
        assert_eq!(
            (reach.left, reach.top, reach.right, reach.bottom),
            (56.0, 30.0, 56.0, 82.0)
        );
    }

    #[test]
    fn the_reach_scales_with_the_display() {
        let reach = reach_of(&SHELL_DROP, 1.5);
        assert_eq!((reach.left, reach.top, reach.bottom), (84.0, 45.0, 123.0));
    }

    #[test]
    fn the_reach_at_125_percent_keeps_the_total_a_whole_pixel_count() {
        let reach = reach_of(&SHELL_DROP, 1.25);
        assert_eq!(
            (reach.left, reach.top, reach.right, reach.bottom),
            (70.0, 38.0, 70.0, 102.0)
        );
        assert_eq!(reach.top + reach.bottom + 48.0 * 1.25, 200.0);
    }

    #[test]
    fn the_downscaled_shadow_stays_within_one_level_of_the_exact_one() {
        for (scale, shell) in [
            (1.0, Rect::new(56.0, 30.0, 516.0, 202.0)),
            (1.5, Rect::new(84.0, 45.0, 774.0, 303.0)),
            (1.0, Rect::new(56.0, 30.0, 956.0, 232.0)),
        ] {
            let w = (shell.x1 + 112.0 * scale).round() as usize;
            let h = (shell.y1 + 82.0 * scale).round() as usize;
            let radius = R_XL * scale;
            let exact = outer_shadow_pixels_with(w, h, shell, radius, &SHELL_DROP, scale, 1);
            let fast = outer_shadow_pixels_with(w, h, shell, radius, &SHELL_DROP, scale, 8);
            let worst = exact
                .iter()
                .zip(&fast)
                .flat_map(|(a, b)| a.iter().zip(b).map(|(x, y)| (x - y).abs()))
                .fold(0.0f32, f32::max);
            assert!(
                worst <= 1.0 / 255.0,
                "scale {scale}: worst {}",
                worst * 255.0
            );
        }
    }

    #[test]
    fn the_direct_bytes_match_the_float_shadow_within_two_levels() {
        for (scale, shell) in [
            (1.0, Rect::new(56.0, 30.0, 516.0, 202.0)),
            (1.5, Rect::new(84.0, 45.0, 774.0, 303.0)),
            (1.0, Rect::new(56.0, 30.0, 956.0, 232.0)),
        ] {
            let w = (shell.x1 + 112.0 * scale).round() as usize;
            let h = (shell.y1 + 82.0 * scale).round() as usize;
            let radius = R_XL * scale;
            let floats = outer_shadow_pixels_with(w, h, shell, radius, &SHELL_DROP, scale, 1);
            let bytes =
                shell_shadow_bgra(w, h, shell, radius, &SHELL_DROP, scale, ShadowFit::Plain);
            let mut worst = 0i32;
            for (px, b) in floats.iter().zip(bytes.chunks(4)) {
                let want = [px[2], px[1], px[0], px[3]];
                for i in 0..4 {
                    let w = (want[i] * 255.0 + 0.5) as i32;
                    worst = worst.max((w - b[i] as i32).abs());
                }
            }
            assert!(worst <= 2, "scale {scale}: worst {worst}");
        }
    }

    const CASES: [(f64, Rect); 6] = [
        (
            1.0,
            Rect {
                x0: 56.0,
                y0: 30.0,
                x1: 516.0,
                y1: 202.0,
            },
        ),
        (
            1.5,
            Rect {
                x0: 84.0,
                y0: 45.0,
                x1: 774.0,
                y1: 303.0,
            },
        ),
        (
            1.25,
            Rect {
                x0: 70.0,
                y0: 37.5,
                x1: 645.0,
                y1: 252.5,
            },
        ),
        (
            2.0,
            Rect {
                x0: 112.0,
                y0: 60.0,
                x1: 1032.0,
                y1: 464.0,
            },
        ),
        (
            1.5,
            Rect {
                x0: 84.0,
                y0: 45.0,
                x1: 774.0,
                y1: 133.2,
            },
        ),
        (
            1.5,
            Rect {
                x0: 84.0,
                y0: 45.0,
                x1: 600.0,
                y1: 117.0,
            },
        ),
    ];

    #[test]
    fn the_separable_broad_layer_stays_within_three_levels_of_the_exact_blur() {
        for (scale, shell) in CASES {
            let w = (shell.x1 + 112.0 * scale).round() as usize;
            let h = (shell.y1 + 82.0 * scale).round() as usize;
            let radius = R_XL * scale;
            let list = [SHELL_DROP[1]];
            let exact = shell_shadow_bgra(w, h, shell, radius, &list, scale, ShadowFit::Plain);
            let fast = shell_shadow_bgra(w, h, shell, radius, &list, scale, ShadowFit::Surface);
            assert_eq!(exact.len(), fast.len());
            let mut worst = 0i32;
            let mut sum = 0i64;
            for (a, b) in exact.iter().zip(&fast) {
                let d = (*a as i32 - *b as i32).abs();
                worst = worst.max(d);
                sum += d as i64;
            }
            let mean = sum as f64 / exact.len() as f64;
            assert!(worst <= 3, "scale {scale} {shell:?}: worst {worst}");
            assert!(mean < 0.3, "scale {scale} {shell:?}: mean {mean}");
        }
    }

    #[test]
    fn the_first_layer_snaps_to_whole_pixels_and_fades_below_the_shell() {
        let scale = 1.25;
        let radius = R_XL * scale;
        let (w, h) = (700usize, 300usize);
        let a = shell_shadow_bgra(
            w,
            h,
            Rect::new(70.0, 37.5, 645.0, 252.5),
            radius,
            &SHELL_DROP,
            scale,
            ShadowFit::Surface,
        );
        let b = shell_shadow_bgra(
            w,
            h,
            Rect::new(70.0, 37.5, 645.0, 252.6),
            radius,
            &SHELL_DROP,
            scale,
            ShadowFit::Surface,
        );
        let at = |v: &[u8], x: usize, y: usize| v[(y * w + x) * 4 + 3];
        assert_eq!(at(&a, 300, 254), at(&b, 300, 254));
        assert!(at(&a, 300, 254) > at(&a, 300, 256));
        assert!(at(&a, 300, 256) >= at(&a, 300, 270));
        assert_eq!(at(&a, 300, 100), 0);
    }

    #[test]
    fn the_fast_shadow_is_black_so_only_alpha_is_stored() {
        assert!(
            SHELL_DROP
                .iter()
                .all(|s| s.color.r == 0 && s.color.g == 0 && s.color.b == 0)
        );
    }

    #[test]
    fn the_shadow_is_clipped_out_under_the_shell() {
        let shell = Rect::new(56.0, 30.0, 456.0, 78.0);
        let px = outer_shadow_pixels(512, 160, shell, R_XL - SPACE_1, &SHELL_DROP, 1.0);
        assert_eq!(px[50 * 512 + 256][3], 0.0);
        assert!(px[100 * 512 + 256][3] > 0.05);
    }
}
