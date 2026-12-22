use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, IUnknownImpl, Interface, Ref, implement};
use windows_numerics::Vector2;

use crate::tokens::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskTuning {
    pub contrast: f32,
    pub gamma: f32,
    pub mode: DWRITE_RENDERING_MODE1,
    pub subpixel_steps: u32,
}

impl Default for MaskTuning {
    fn default() -> MaskTuning {
        MaskTuning {
            contrast: 0.5,
            gamma: 1.8,
            mode: DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC,
            subpixel_steps: 4,
        }
    }
}

pub struct GlyphMask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub coverage: Rc<[u8]>,
    pub color: Color,
}

const GLYPH_CACHE_LIMIT: usize = 8192;

#[derive(Clone)]
struct CachedGlyph {
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    coverage: Rc<[u8]>,
}

#[derive(Default)]
pub struct GlyphCache {
    glyphs: HashMap<(usize, u16, u32, u32), Option<CachedGlyph>>,
}

impl GlyphCache {
    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    pub fn clear(&mut self) {
        self.glyphs.clear();
    }
}

#[derive(Default)]
pub struct Collected {
    pub masks: RefCell<Vec<GlyphMask>>,
    pub has_color: Cell<bool>,
    pub default_color: Cell<Option<Color>>,
}

#[implement(IDWriteTextRenderer)]
pub struct Collector {
    factory: IDWriteFactory5,
    tuning: MaskTuning,
    out: Rc<Collected>,
    cache: Rc<RefCell<GlyphCache>>,
}

impl Collector {
    pub fn create(
        factory: &IDWriteFactory5,
        tuning: MaskTuning,
        out: Rc<Collected>,
        cache: Rc<RefCell<GlyphCache>>,
    ) -> IDWriteTextRenderer {
        Collector {
            factory: factory.clone(),
            tuning,
            out,
            cache,
        }
        .into()
    }
}

#[allow(
    clippy::not_unsafe_ptr_arg_deref,
    reason = "COM trait methods receive raw pointers from DirectWrite"
)]
impl IDWritePixelSnapping_Impl for Collector_Impl {
    fn IsPixelSnappingDisabled(
        &self,
        _ctx: *const core::ffi::c_void,
    ) -> windows::core::Result<BOOL> {
        Ok(BOOL(1))
    }

    fn GetCurrentTransform(
        &self,
        _ctx: *const core::ffi::c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> windows::core::Result<()> {
        // SAFETY: DirectWrite passes a valid out pointer.
        unsafe {
            *transform = DWRITE_MATRIX {
                m11: 1.0,
                m12: 0.0,
                m21: 0.0,
                m22: 1.0,
                dx: 0.0,
                dy: 0.0,
            };
        }
        Ok(())
    }

    fn GetPixelsPerDip(&self, _ctx: *const core::ffi::c_void) -> windows::core::Result<f32> {
        Ok(1.0)
    }
}

fn effect_color(effect: &Ref<windows::core::IUnknown>) -> Option<Color> {
    let unknown = effect.as_ref()?;
    let brush = unknown.cast::<ID2D1SolidColorBrush>().ok()?;
    // SAFETY: plain getter on a live brush.
    let c = unsafe { brush.GetColor() };
    Some(Color {
        r: (c.r * 255.0).round() as u8,
        g: (c.g * 255.0).round() as u8,
        b: (c.b * 255.0).round() as u8,
        a: c.a as f64,
    })
}

impl Collector_Impl {
    unsafe fn rasterise(
        &self,
        run_ref: &DWRITE_GLYPH_RUN,
        index: u16,
        advance: f32,
        fx: f32,
    ) -> windows::core::Result<Option<CachedGlyph>> {
        // SAFETY: the single-glyph run points at locals that outlive the analysis; the cloned face is released before returning.
        unsafe {
            let single = DWRITE_GLYPH_RUN {
                fontFace: run_ref.fontFace.clone(),
                fontEmSize: run_ref.fontEmSize,
                glyphCount: 1,
                glyphIndices: &index,
                glyphAdvances: &advance,
                glyphOffsets: std::ptr::null(),
                isSideways: run_ref.isSideways,
                bidiLevel: run_ref.bidiLevel,
            };
            let analysis = self.factory.CreateGlyphRunAnalysis(
                &single,
                None,
                self.tuning.mode,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DEFAULT,
                DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                fx,
                0.0,
            );
            drop(ManuallyDrop::into_inner(single.fontFace));
            let analysis = analysis?;
            let bounds: RECT = analysis.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)?;
            let (w, h) = (
                (bounds.right - bounds.left) as usize,
                (bounds.bottom - bounds.top) as usize,
            );
            if w == 0 || h == 0 {
                return Ok(None);
            }
            let mut texture = vec![0u8; w * h * 3];
            analysis.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &bounds, &mut texture)?;
            let coverage: Rc<[u8]> = texture
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32 + 1) / 3) as u8)
                .collect();
            Ok(Some(CachedGlyph {
                left: bounds.left,
                top: bounds.top,
                w,
                h,
                coverage,
            }))
        }
    }

    unsafe fn push_masks(
        &self,
        run_ref: &DWRITE_GLYPH_RUN,
        origin_x: f32,
        origin_y: f32,
        color: Color,
    ) -> windows::core::Result<()> {
        // SAFETY: the caller passes a run whose arrays DirectWrite keeps alive for the call; single-glyph runs point at locals.
        unsafe {
            let steps = self.tuning.subpixel_steps.max(1) as f32;
            let mut pen_x = origin_x;
            for i in 0..run_ref.glyphCount as usize {
                let index = *run_ref.glyphIndices.add(i);
                let advance = *run_ref.glyphAdvances.add(i);
                let (adv_off, asc_off) = if run_ref.glyphOffsets.is_null() {
                    (0.0, 0.0)
                } else {
                    let o = *run_ref.glyphOffsets.add(i);
                    (o.advanceOffset, o.ascenderOffset)
                };
                let gx = pen_x + adv_off;
                let gy = origin_y - asc_off;
                pen_x += advance;
                let qx = (gx * steps + 0.5).floor() / steps;
                let ix = qx.floor();
                let fx = qx - ix;
                let iy = gy.round();
                let step = ((fx * steps).round()) as u32;
                let face_id = run_ref.fontFace.as_ref().map_or(0, |f| f.as_raw() as usize);
                let key = (face_id, index, run_ref.fontEmSize.to_bits(), step);
                let hit = self.cache.borrow().glyphs.get(&key).cloned();
                let glyph = match hit {
                    Some(glyph) => glyph,
                    None => {
                        let glyph = self.rasterise(run_ref, index, advance, fx)?;
                        let mut cache = self.cache.borrow_mut();
                        if cache.glyphs.len() >= GLYPH_CACHE_LIMIT {
                            cache.glyphs.clear();
                        }
                        cache.glyphs.insert(key, glyph.clone());
                        glyph
                    }
                };
                let Some(glyph) = glyph else { continue };
                self.out.masks.borrow_mut().push(GlyphMask {
                    x: ix as i32 + glyph.left,
                    y: iy as i32 + glyph.top,
                    w: glyph.w,
                    h: glyph.h,
                    coverage: glyph.coverage,
                    color,
                });
            }
        }
        Ok(())
    }
}

#[allow(
    clippy::not_unsafe_ptr_arg_deref,
    reason = "COM trait methods receive raw pointers from DirectWrite"
)]
impl IDWriteTextRenderer_Impl for Collector_Impl {
    fn DrawGlyphRun(
        &self,
        _ctx: *const core::ffi::c_void,
        origin_x: f32,
        origin_y: f32,
        measuring: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Ref<windows::core::IUnknown>,
    ) -> windows::core::Result<()> {
        let color = effect_color(&effect)
            .or(self.out.default_color.get())
            .unwrap_or(Color::rgba(255, 255, 255, 1.0));
        // SAFETY: DirectWrite guarantees the run and its arrays are valid for the call; the single-glyph runs built here point at locals that outlive their use.
        unsafe {
            let run_ref = &*run;
            let desc = if description.is_null() {
                None
            } else {
                Some(description)
            };
            let colored = self.factory.TranslateColorGlyphRun(
                Vector2 {
                    X: origin_x,
                    Y: origin_y,
                },
                run,
                desc,
                DWRITE_GLYPH_IMAGE_FORMATS_COLR
                    | DWRITE_GLYPH_IMAGE_FORMATS_SVG
                    | DWRITE_GLYPH_IMAGE_FORMATS_PNG
                    | DWRITE_GLYPH_IMAGE_FORMATS_JPEG
                    | DWRITE_GLYPH_IMAGE_FORMATS_TIFF
                    | DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8,
                measuring,
                None,
                0,
            );
            let Ok(layers) = colored else {
                return self.push_masks(run_ref, origin_x, origin_y, color);
            };
            let mark = self.out.masks.borrow().len();
            while layers.MoveNext()?.as_bool() {
                let layer = &*layers.GetCurrentRun()?;
                if layer.glyphImageFormat != DWRITE_GLYPH_IMAGE_FORMATS_COLR {
                    self.out.masks.borrow_mut().truncate(mark);
                    self.out.has_color.set(true);
                    return Ok(());
                }
                let layer_color = if layer.Base.paletteIndex == 0xFFFF {
                    color
                } else {
                    Color {
                        r: (layer.Base.runColor.r * 255.0).round() as u8,
                        g: (layer.Base.runColor.g * 255.0).round() as u8,
                        b: (layer.Base.runColor.b * 255.0).round() as u8,
                        a: layer.Base.runColor.a as f64,
                    }
                };
                self.push_masks(
                    &layer.Base.glyphRun,
                    layer.Base.baselineOriginX,
                    layer.Base.baselineOriginY,
                    layer_color,
                )?;
            }
        }
        Ok(())
    }

    fn DrawUnderline(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _u: *const DWRITE_UNDERLINE,
        _e: Ref<windows::core::IUnknown>,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self,
        _c: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _s: *const DWRITE_STRIKETHROUGH,
        _e: Ref<windows::core::IUnknown>,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self,
        ctx: *const core::ffi::c_void,
        x: f32,
        y: f32,
        object: Ref<IDWriteInlineObject>,
        sideways: BOOL,
        rtl: BOOL,
        effect: Ref<windows::core::IUnknown>,
    ) -> windows::core::Result<()> {
        let Some(object) = object.as_ref() else {
            return Ok(());
        };
        // SAFETY: the inline object belongs to the layout being drawn; the renderer is the one DirectWrite is calling through.
        unsafe {
            let me: IDWriteTextRenderer = self.to_interface();
            object.Draw(
                Some(ctx),
                &me,
                x,
                y,
                sideways.as_bool(),
                rtl.as_bool(),
                effect.as_ref(),
            )
        }
    }
}

pub fn lut(luminance: f32, tuning: &MaskTuning) -> [u8; 256] {
    let src = luminance.clamp(0.0, 1.0);
    let dst = 1.0 - src;
    let gamma = tuning.gamma.max(0.1);
    let lin = |v: f32| v.powf(gamma);
    let unlin = |v: f32| v.powf(1.0 / gamma);
    let lin_src = lin(src);
    let lin_dst = lin(dst);
    let contrast = tuning.contrast * lin_dst;
    let mut table = [0u8; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let raw = i as f32 / 255.0;
        if (src - dst).abs() < 1.0 / 256.0 {
            *slot = i as u8;
            continue;
        }
        let a = raw + (1.0 - raw) * contrast * raw;
        let out = unlin(lin_src * a + (1.0 - a) * lin_dst);
        let result = ((out - dst) / (src - dst)).clamp(0.0, 1.0);
        *slot = (result * 255.0 + 0.5) as u8;
    }
    table
}

pub fn luminance(c: Color) -> f32 {
    (0.2126 * c.r as f32 + 0.7152 * c.g as f32 + 0.0722 * c.b as f32) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_contrast_and_gamma_one_the_table_is_the_identity() {
        let t = lut(
            1.0,
            &MaskTuning {
                contrast: 0.0,
                gamma: 1.0,
                ..MaskTuning::default()
            },
        );
        assert!(
            t.iter()
                .enumerate()
                .all(|(i, v)| (*v as i32 - i as i32).abs() <= 1)
        );
    }

    #[test]
    fn contrast_raises_the_coverage_of_dark_text_and_leaves_white_alone() {
        let flat = lut(
            0.0,
            &MaskTuning {
                contrast: 0.0,
                gamma: 1.0,
                ..MaskTuning::default()
            },
        );
        let boosted = lut(
            0.0,
            &MaskTuning {
                contrast: 0.5,
                gamma: 1.0,
                ..MaskTuning::default()
            },
        );
        assert!(boosted[128] > flat[128]);
        assert_eq!(boosted[0], 0);
        assert_eq!(boosted[255], 255);
        let white_flat = lut(
            1.0,
            &MaskTuning {
                contrast: 0.0,
                gamma: 1.0,
                ..MaskTuning::default()
            },
        );
        let white_boosted = lut(
            1.0,
            &MaskTuning {
                contrast: 0.5,
                gamma: 1.0,
                ..MaskTuning::default()
            },
        );
        assert_eq!(white_flat, white_boosted);
    }

    #[test]
    fn mid_grey_text_is_left_alone() {
        let t = lut(0.5, &MaskTuning::default());
        assert_eq!(t[100], 100);
    }

    #[test]
    fn luminance_of_white_is_one() {
        assert!((luminance(Color::rgba(255, 255, 255, 1.0)) - 1.0).abs() < 1e-6);
    }
}
