use std::ffi::c_void;

use kurbo::{BezPath, PathEl, Rect};
use sharebhai_island_model::{BhaiState, ButtonVariant, IconName, TargetTone};
use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

use crate::dw::{Flow, Fonts, RunStyle};
use crate::geom::{Mask, ShadowFit, rrect_cover, shell_shadow_into};
use crate::glyphs::{Collected, Collector, GlyphCache, MaskTuning, luminance, lut};
use crate::morph::ShellShape;
use crate::shapes::{FaceShape, IconShape, face_shapes, icon_shapes};
use crate::thumbs::Thumbs;
use crate::tokens::*;
use crate::{Bitmap, DrawOp, GlassError, LogicalRect, PanelFill, Scene, ShapeLook, TextStyle};
use std::rc::Rc;

fn device_err(what: &str, e: windows::core::Error) -> GlassError {
    GlassError::Device(format!("{what}: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextTuning {
    pub gamma: f32,
    pub enhanced_contrast: f32,
    pub grayscale_contrast: f32,
    pub mode: DWRITE_RENDERING_MODE1,
    pub cleartype: bool,
}

impl Default for TextTuning {
    fn default() -> TextTuning {
        TextTuning {
            gamma: 1.8,
            enhanced_contrast: 0.5,
            grayscale_contrast: 0.5,
            mode: DWRITE_RENDERING_MODE1_NATURAL_SYMMETRIC,
            cleartype: false,
        }
    }
}

struct Dib {
    width: u32,
    height: u32,
    hdc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    rt: ID2D1DCRenderTarget,
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: the handles were created by this struct and are released once.
        unsafe {
            let _ = DeleteDC(self.hdc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

const BASE_BUDGET_BYTES: usize = 16 * 1024 * 1024;
const DIB_BUDGET_BYTES: usize = 16 * 1024 * 1024;

#[derive(PartialEq)]
struct BaseKey {
    size: (u32, u32),
    scale: u64,
    radius: u64,
    shell: [u64; 4],
    fit: ShadowFit,
}

struct BaseLayer {
    key: BaseKey,
    pixels: Vec<u8>,
    used: u64,
}

struct Frame {
    scale: f64,
    width: u32,
    height: u32,
    shell: Rect,
    radius: f64,
    fit: ShadowFit,
    damage: Option<Rect>,
    content: Option<Rect>,
}

impl Frame {
    fn of(scene: &Scene, shape: Option<ShellShape>, damage: Option<Rect>) -> Frame {
        let (width, height) = scene.device_size();
        let radius = scene
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Shell { radius, .. } => Some(*radius * scene.scale),
                _ => None,
            })
            .unwrap_or(0.0);
        let mut frame = Frame {
            scale: scene.scale,
            width,
            height,
            shell: scene.shell.device(scene.scale),
            radius,
            fit: scene.shadow,
            damage,
            content: None,
        };
        if let Some(shape) = shape {
            let cx = (scene.shell.x0 + scene.shell.x1) / 2.0;
            let rect = shape.rect_at(cx, scene.shell.y0);
            frame.shell = rect.device(scene.scale);
            frame.radius = shape.radius * scene.scale;
            frame.fit = ShadowFit::Morph;
            frame.content = Some(Rect::new(
                frame.shell.x0.round(),
                frame.shell.y0.round(),
                frame.shell.x1.round(),
                frame.shell.y1.round(),
            ));
        }
        frame
    }

    fn clip(&self) -> Option<Rect> {
        match (self.damage, self.content) {
            (Some(a), Some(b)) => Some(a.intersect(b)),
            (a, b) => a.or(b),
        }
    }

    fn touches(&self, rect: Rect, margin: f64) -> bool {
        match self.damage {
            Some(d) => {
                let r = rect.inflate(margin, margin);
                r.x1 > d.x0 && r.x0 < d.x1 && r.y1 > d.y0 && r.y0 < d.y1
            }
            None => true,
        }
    }
}

pub struct Target {
    pub hdc: isize,
    pub bits: *mut u8,
    pub width: u32,
    pub height: u32,
}

struct External {
    hdc: isize,
    width: u32,
    height: u32,
    rt: ID2D1DCRenderTarget,
}

pub struct Renderer {
    pub fonts: Fonts,
    d2d: ID2D1Factory,
    params: IDWriteRenderingParams,
    dib: Option<Dib>,
    spare_dibs: Vec<Dib>,
    base: Vec<BaseLayer>,
    clock: u64,
    thumbs: Thumbs,
    glyphs: Rc<std::cell::RefCell<GlyphCache>>,
    tuning: TextTuning,
    masks: MaskTuning,
    pub shadow_rebuilds: u32,
    external: Option<External>,
    external_bits: *mut u8,
    drawing_external: bool,
    pending: Vec<(Rc<Collected>, Rect)>,
    view_clip: Option<Rect>,
    geos: std::cell::RefCell<GeoCache>,
}

const fn col(c: Color, a: f64) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: a as f32,
    }
}

fn rc(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x0 as f32,
        top: r.y0 as f32,
        right: r.x1 as f32,
        bottom: r.y1 as f32,
    }
}

fn rrect(r: Rect, radius: f64) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rc(r),
        radiusX: radius as f32,
        radiusY: radius as f32,
    }
}

fn matrix(sx: f64, sy: f64, dx: f64, dy: f64) -> Matrix3x2 {
    Matrix3x2 {
        M11: sx as f32,
        M12: 0.0,
        M21: 0.0,
        M22: sy as f32,
        M31: dx as f32,
        M32: dy as f32,
    }
}

fn identity() -> Matrix3x2 {
    matrix(1.0, 1.0, 0.0, 0.0)
}

fn mul(a: Matrix3x2, b: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: a.M11 * b.M11 + a.M12 * b.M21,
        M12: a.M11 * b.M12 + a.M12 * b.M22,
        M21: a.M21 * b.M11 + a.M22 * b.M21,
        M22: a.M21 * b.M12 + a.M22 * b.M22,
        M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31,
        M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32,
    }
}

fn rotation_about(deg: f64, cx: f64, cy: f64) -> Matrix3x2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    let (sin, cos) = (sin as f32, cos as f32);
    Matrix3x2 {
        M11: cos,
        M12: sin,
        M21: -sin,
        M22: cos,
        M31: cx as f32 - cx as f32 * cos + cy as f32 * sin,
        M32: cy as f32 - cx as f32 * sin - cy as f32 * cos,
    }
}

#[derive(Clone, Copy)]
struct ButtonLook {
    variant: ButtonVariant,
    disabled: bool,
    focused: bool,
    hot: bool,
    pressed: bool,
}

const GEOMETRY_CACHE: usize = 512;

#[derive(Default)]
struct GeoCache {
    rings: std::collections::HashMap<[u64; 10], ID2D1PathGeometry>,
    icons: std::collections::HashMap<(usize, usize), ID2D1PathGeometry>,
}

fn faces_over_panels(scene: &Scene) -> Vec<usize> {
    let mut late = Vec::new();
    for (i, op) in scene.ops.iter().enumerate() {
        let DrawOp::Bhai { rect, .. } = op else {
            continue;
        };
        let covered = scene.ops[..i].iter().any(
            |earlier| matches!(earlier, DrawOp::Panel { rect: p, .. } if p.contains_rect(**rect)),
        );
        if covered {
            late.push(i);
        }
    }
    late
}

fn ring(color: Color, width: f64) -> Shadow {
    Shadow {
        inset: true,
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: width,
        color,
    }
}

fn op_rect(op: &DrawOp) -> Option<LogicalRect> {
    match op {
        DrawOp::Shell { .. } => None,
        DrawOp::Bhai { rect, .. }
        | DrawOp::Text { rect, .. }
        | DrawOp::Progress { rect, .. }
        | DrawOp::Button { rect, .. }
        | DrawOp::Panel { rect, .. }
        | DrawOp::Target { rect, .. }
        | DrawOp::Icon { rect, .. }
        | DrawOp::Chip { rect, .. }
        | DrawOp::Highlight { rect, .. }
        | DrawOp::Shape { rect, .. }
        | DrawOp::Thumb { rect, .. } => Some(*rect),
        DrawOp::Clip { .. } => None,
    }
}

pub fn glow_for(state: BhaiState) -> Option<Shadow> {
    match state {
        BhaiState::Happy | BhaiState::Wink => Some(FACE_GLOW_OK),
        BhaiState::Worried => Some(FACE_GLOW_BAD),
        BhaiState::Sleepy => None,
        _ => Some(FACE_GLOW),
    }
}

impl Renderer {
    pub fn new(tuning: TextTuning) -> Result<Renderer, GlassError> {
        let fonts = Fonts::new()?;
        // SAFETY: plain factory creation.
        let d2d: ID2D1Factory = unsafe {
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| device_err("D2D1CreateFactory", e))?
        };
        let params = make_params(&fonts, tuning)?;
        let mut renderer = Renderer {
            fonts,
            d2d,
            params,
            dib: None,
            spare_dibs: Vec::new(),
            base: Vec::new(),
            clock: 0,
            thumbs: Thumbs::default(),
            glyphs: Rc::default(),
            tuning,
            masks: MaskTuning::default(),
            shadow_rebuilds: 0,
            external: None,
            external_bits: std::ptr::null_mut(),
            drawing_external: false,
            pending: Vec::new(),
            view_clip: None,
            geos: Default::default(),
        };
        renderer.warm_up()?;
        Ok(renderer)
    }

    fn warm_up(&mut self) -> Result<(), GlassError> {
        self.ensure_dib(8, 8)?;
        let rt = self.dib.as_ref().expect("dib").rt.clone();
        // SAFETY: a throwaway frame on the render target created above.
        unsafe {
            rt.BeginDraw();
            let brush = solid(&rt, SHELL, 1.0)?;
            rt.FillRoundedRectangle(&rrect(Rect::new(0.0, 0.0, 8.0, 8.0), 2.0), &brush);
            rt.EndDraw(None, None)
                .map_err(|e| device_err("EndDraw", e))?;
        }
        Ok(())
    }

    pub fn set_mask_tuning(&mut self, masks: MaskTuning) {
        self.masks = masks;
        self.glyphs.borrow_mut().clear();
    }

    pub fn set_tuning(&mut self, tuning: TextTuning) -> Result<(), GlassError> {
        self.params = make_params(&self.fonts, tuning)?;
        self.tuning = tuning;
        self.external = None;
        Ok(())
    }

    fn ensure_dib(&mut self, width: u32, height: u32) -> Result<(), GlassError> {
        if let Some(d) = &self.dib
            && d.width == width
            && d.height == height
        {
            return Ok(());
        }
        if let Some(i) = self
            .spare_dibs
            .iter()
            .position(|d| d.width == width && d.height == height)
        {
            let found = self.spare_dibs.remove(i);
            if let Some(previous) = self.dib.replace(found) {
                self.spare_dibs.push(previous);
            }
            self.trim_spare_dibs();
            return Ok(());
        }
        // SAFETY: standard DIB section plus DC render target creation; the bits pointer stays valid while `bitmap` lives.
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width as i32;
            info.bmiHeader.biHeight = -(height as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(hdc),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                None::<HANDLE>,
                0,
            )
            .map_err(|e| device_err("CreateDIBSection", e))?;
            SelectObject(hdc, bitmap.into());
            let rt = self.make_target(hdc, width, height)?;
            let made = Dib {
                width,
                height,
                hdc,
                bitmap,
                bits: bits.cast(),
                rt,
            };
            if let Some(previous) = self.dib.replace(made) {
                self.spare_dibs.push(previous);
            }
        }
        self.trim_spare_dibs();
        Ok(())
    }

    unsafe fn make_target(
        &self,
        hdc: HDC,
        width: u32,
        height: u32,
    ) -> Result<ID2D1DCRenderTarget, GlassError> {
        // SAFETY: `hdc` is a live memory DC the caller keeps valid while the target is used.
        unsafe {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = self
                .d2d
                .CreateDCRenderTarget(&props)
                .map_err(|e| device_err("CreateDCRenderTarget", e))?;
            let area = RECT {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            };
            rt.BindDC(hdc, &area).map_err(|e| device_err("BindDC", e))?;
            rt.SetTextAntialiasMode(if self.tuning.cleartype {
                D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
            } else {
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
            });
            rt.SetTextRenderingParams(&self.params);
            Ok(rt)
        }
    }

    fn trim_spare_dibs(&mut self) {
        while self
            .spare_dibs
            .iter()
            .map(|d| d.width as usize * d.height as usize * 4)
            .sum::<usize>()
            > DIB_BUDGET_BYTES
            && !self.spare_dibs.is_empty()
        {
            self.spare_dibs.remove(0);
        }
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        if self.drawing_external {
            let e = self.external.as_ref().expect("external target");
            // SAFETY: `paint_to_target` checked that the caller's buffer holds width*height*4 bytes and keeps it alive for the call.
            return unsafe {
                std::slice::from_raw_parts_mut(
                    self.external_bits,
                    e.width as usize * e.height as usize * 4,
                )
            };
        }
        let d = self.dib.as_ref().expect("dib exists");
        // SAFETY: the DIB section holds width*height*4 bytes and lives as long as `self.dib`.
        unsafe { std::slice::from_raw_parts_mut(d.bits, (d.width * d.height * 4) as usize) }
    }

    fn current_rt(&self) -> ID2D1DCRenderTarget {
        if self.drawing_external {
            self.external.as_ref().expect("external target").rt.clone()
        } else {
            self.dib.as_ref().expect("dib").rt.clone()
        }
    }

    fn base_key(f: &Frame) -> BaseKey {
        BaseKey {
            size: (f.width, f.height),
            scale: f.scale.to_bits(),
            radius: f.radius.to_bits(),
            shell: [
                f.shell.x0.to_bits(),
                f.shell.y0.to_bits(),
                f.shell.x1.to_bits(),
                f.shell.y1.to_bits(),
            ],
            fit: f.fit,
        }
    }

    fn lay_base(
        &mut self,
        rt: &ID2D1DCRenderTarget,
        f: &Frame,
        cached: bool,
    ) -> Result<(), GlassError> {
        let key = Self::base_key(f);
        self.clock += 1;
        if cached && let Some(i) = self.base.iter().position(|b| b.key == key) {
            self.base[i].used = self.clock;
            let (w, h) = (f.width as usize, f.height as usize);
            let (x0, y0, x1, y1) = match f.damage {
                Some(d) => (
                    (d.x0.floor().max(0.0) as usize).min(w),
                    (d.y0.floor().max(0.0) as usize).min(h),
                    (d.x1.ceil().max(0.0) as usize).min(w),
                    (d.y1.ceil().max(0.0) as usize).min(h),
                ),
                None => (0, 0, w, h),
            };
            let base = std::mem::take(&mut self.base[i].pixels);
            let px = self.pixels_mut();
            if x0 == 0 && x1 == w {
                px[y0 * w * 4..y1 * w * 4].copy_from_slice(&base[y0 * w * 4..y1 * w * 4]);
            } else if x1 > x0 {
                for y in y0..y1 {
                    let row = y * w * 4;
                    px[row + x0 * 4..row + x1 * 4]
                        .copy_from_slice(&base[row + x0 * 4..row + x1 * 4]);
                }
            }
            self.base[i].pixels = base;
            return Ok(());
        }
        self.shadow_rebuilds += 1;
        shell_shadow_into(
            self.pixels_mut(),
            f.width as usize,
            f.height as usize,
            f.shell,
            f.radius,
            &SHELL_DROP,
            f.scale,
            f.fit,
        );
        // SAFETY: D2D calls on objects owned here between BeginDraw and EndDraw.
        unsafe {
            rt.BeginDraw();
            self.draw_shell(rt, f.shell, f.radius, f.scale)?;
            rt.EndDraw(None, None)
                .map_err(|e| device_err("EndDraw", e))?;
            let _ = GdiFlush();
        }
        if !cached {
            return Ok(());
        }
        let pixels = self.pixels_mut().to_vec();
        self.base.push(BaseLayer {
            key,
            pixels,
            used: self.clock,
        });
        while self.base.iter().map(|b| b.pixels.len()).sum::<usize>() > BASE_BUDGET_BYTES
            && self.base.len() > 1
        {
            let oldest = (0..self.base.len())
                .min_by_key(|i| self.base[*i].used)
                .expect("not empty");
            self.base.swap_remove(oldest);
        }
        Ok(())
    }

    pub fn paint(&mut self, scene: &Scene) -> Result<Bitmap, GlassError> {
        let mut bitmap = Bitmap::empty();
        self.paint_into(scene, &mut bitmap)?;
        Ok(bitmap)
    }

    pub fn paint_into(&mut self, scene: &Scene, out: &mut Bitmap) -> Result<(), GlassError> {
        let frame = Frame::of(scene, None, None);
        self.paint_own(scene, &frame, true, out)
    }

    pub fn paint_into_morph(
        &mut self,
        scene: &Scene,
        shape: ShellShape,
        out: &mut Bitmap,
    ) -> Result<(), GlassError> {
        let frame = Frame::of(scene, Some(shape), None);
        self.paint_own(scene, &frame, false, out)
    }

    fn paint_own(
        &mut self,
        scene: &Scene,
        frame: &Frame,
        cached: bool,
        out: &mut Bitmap,
    ) -> Result<(), GlassError> {
        let (w, h) = (frame.width, frame.height);
        if w == 0 || h == 0 {
            *out = Bitmap::empty();
            return Ok(());
        }
        self.ensure_dib(w, h)?;
        self.render(scene, frame, cached)?;
        out.width = w;
        out.height = h;
        out.premul_bgra.clear();
        out.premul_bgra.extend_from_slice(self.pixels_mut());
        Ok(())
    }

    /// # Safety
    /// `target.hdc` must be a memory DC with a 32-bit top-down DIB section selected whose bits are `target.bits`,
    /// holding `width * height * 4` bytes, and both must stay valid for the call.
    pub unsafe fn paint_to_target(
        &mut self,
        scene: &Scene,
        shape: Option<ShellShape>,
        target: &Target,
        damage: Option<Rect>,
    ) -> Result<(), GlassError> {
        let frame = Frame::of(scene, shape, damage);
        if (target.width, target.height) != (frame.width, frame.height) || target.bits.is_null() {
            return Err(GlassError::Device(format!(
                "target is {}x{} but the scene is {}x{}",
                target.width, target.height, frame.width, frame.height
            )));
        }
        let stale = match &self.external {
            Some(e) => (e.hdc, e.width, e.height) != (target.hdc, target.width, target.height),
            None => true,
        };
        if stale {
            // SAFETY: the caller guarantees the DC is live for this call.
            let rt = unsafe {
                self.make_target(HDC(target.hdc as *mut c_void), target.width, target.height)?
            };
            self.external = Some(External {
                hdc: target.hdc,
                width: target.width,
                height: target.height,
                rt,
            });
        }
        self.external_bits = target.bits;
        self.drawing_external = true;
        let result = self.render(scene, &frame, shape.is_none());
        self.drawing_external = false;
        result
    }

    fn render(&mut self, scene: &Scene, frame: &Frame, cached: bool) -> Result<(), GlassError> {
        self.pending.clear();
        let rt = self.current_rt();
        self.lay_base(&rt, frame, cached)?;
        let late = faces_over_panels(scene);
        for (i, op) in scene.ops.iter().enumerate() {
            if let DrawOp::Bhai { rect, state } = op
                && !late.contains(&i)
                && frame.touches(rect.device(frame.scale), 24.0 * frame.scale)
            {
                self.glow(rect.device(frame.scale), *state, frame);
            }
        }
        let sc = frame.scale;
        // SAFETY: all D2D calls are on objects owned here between BeginDraw and EndDraw.
        unsafe {
            rt.BeginDraw();
            let clip = frame.clip();
            if let Some(c) = clip {
                rt.PushAxisAlignedClip(&rc(c), D2D1_ANTIALIAS_MODE_ALIASED);
            }
            for (i, op) in scene.ops.iter().enumerate() {
                if let Some(r) = op_rect(op)
                    && !frame.touches(r.device(sc), 12.0 * sc)
                {
                    continue;
                }
                match op {
                    DrawOp::Shell { .. } => {}
                    DrawOp::Bhai { rect, state } => {
                        if late.contains(&i) {
                            let view = self.view_clip.take();
                            if view.is_some() {
                                rt.PopAxisAlignedClip();
                            }
                            if clip.is_some() {
                                rt.PopAxisAlignedClip();
                            }
                            rt.EndDraw(None, None)
                                .map_err(|e| device_err("EndDraw", e))?;
                            let _ = GdiFlush();
                            self.glow(rect.device(sc), *state, frame);
                            rt.BeginDraw();
                            if let Some(c) = clip {
                                rt.PushAxisAlignedClip(&rc(c), D2D1_ANTIALIAS_MODE_ALIASED);
                            }
                            if let Some(v) = view {
                                rt.PushAxisAlignedClip(&rc(v), D2D1_ANTIALIAS_MODE_ALIASED);
                                self.view_clip = Some(v);
                            }
                        }
                        self.draw_bhai(&rt, rect.device(sc), *state)?;
                    }
                    DrawOp::Text {
                        rect,
                        text,
                        em,
                        style,
                    } => {
                        let device_style = TextStyle {
                            size: style.size * sc,
                            line: style.line * sc,
                            tracking: style.tracking * sc,
                            ..*style
                        };
                        self.draw_text(
                            &rt,
                            rect.device(sc),
                            text,
                            em.as_deref(),
                            &device_style,
                            frame,
                        )?
                    }
                    DrawOp::Progress { rect, value } => {
                        self.draw_progress(&rt, rect.device(sc), *value)?
                    }
                    DrawOp::Button {
                        rect,
                        variant,
                        disabled,
                        focused,
                        hot,
                        pressed,
                        ..
                    } => {
                        let look = ButtonLook {
                            variant: *variant,
                            disabled: *disabled,
                            focused: *focused,
                            hot: *hot,
                            pressed: *pressed,
                        };
                        self.draw_button(&rt, rect.device(sc), look, sc)?
                    }
                    DrawOp::Panel {
                        rect,
                        radius,
                        fill,
                        selected,
                    } => {
                        self.draw_panel(&rt, rect.device(sc), radius * sc, *fill, *selected, sc)?
                    }
                    DrawOp::Target {
                        rect,
                        tone,
                        hot,
                        focused,
                        ..
                    } => self.draw_target(&rt, rect.device(sc), *tone, *hot, *focused, sc)?,
                    DrawOp::Icon { rect, name, color } => {
                        self.draw_icon(&rt, rect.device(sc), *name, *color)?
                    }
                    DrawOp::Chip { rect, .. } => {
                        let rect = rect.device(sc);
                        let brush = solid(&rt, RAISED, 1.0)?;
                        rt.FillRoundedRectangle(&rrect(rect, rect.height() / 2.0), &brush);
                    }
                    DrawOp::Highlight { rect, color } => {
                        let brush = solid(&rt, *color, color.a)?;
                        rt.FillRectangle(&rc(rect.device(sc)), &brush);
                    }
                    DrawOp::Thumb { rect, item_id } => {
                        self.draw_thumb(&rt, rect.device(sc), *item_id, sc)?
                    }
                    DrawOp::Shape { rect, radius, look } => {
                        self.draw_shape(&rt, rect.device(sc), radius * sc, *look, sc)?
                    }
                    DrawOp::Clip { rect } => {
                        if self.view_clip.take().is_some() {
                            rt.PopAxisAlignedClip();
                        }
                        if let Some(rect) = rect {
                            let device = rect.device(sc);
                            rt.PushAxisAlignedClip(&rc(device), D2D1_ANTIALIAS_MODE_ALIASED);
                            self.view_clip = Some(device);
                        }
                    }
                }
            }
            if self.view_clip.take().is_some() {
                rt.PopAxisAlignedClip();
            }
            if clip.is_some() {
                rt.PopAxisAlignedClip();
            }
            rt.EndDraw(None, None)
                .map_err(|e| device_err("EndDraw", e))?;
            let _ = GdiFlush();
        }
        for (collected, clip) in std::mem::take(&mut self.pending) {
            self.blit_masks(&collected, clip, frame);
        }
        Ok(())
    }

    unsafe fn draw_shell(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        radius: f64,
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`; every object is local to the call.
        unsafe {
            let fill = solid(rt, SHELL, SHELL.a)?;
            rt.FillRoundedRectangle(&rrect(rect, radius), &fill);

            let rim = [
                Shadow {
                    inset: true,
                    x: 0.0,
                    y: 1.0,
                    blur: 0.0,
                    spread: 0.0,
                    color: RIM_TOP,
                },
                Shadow {
                    inset: true,
                    x: 0.0,
                    y: 0.0,
                    blur: 0.0,
                    spread: 1.0,
                    color: RIM_EDGE,
                },
            ];
            self.inset_shadows(rt, rect, radius, &rim, scale)?;

            let w = rect.width();
            let h = rect.height();
            let sheen_box = Rect::new(
                rect.x0 + w * 0.08,
                rect.y0,
                rect.x1 - w * 0.08,
                rect.y0 + h * 0.4,
            );
            let f = (sheen_box.height() / (2.0 * radius))
                .min(sheen_box.width() / (2.0 * radius))
                .min(1.0);
            let stops: Vec<D2D1_GRADIENT_STOP> = SHEEN
                .stops
                .iter()
                .map(|s| D2D1_GRADIENT_STOP {
                    position: s.pos as f32,
                    color: col(s.color, s.color.a),
                })
                .collect();
            let collection = rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .map_err(|e| device_err("gradient stops", e))?;
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 {
                    X: (sheen_box.x0 + sheen_box.width() * SHEEN.cx) as f32,
                    Y: (sheen_box.y0 + sheen_box.height() * SHEEN.cy) as f32,
                },
                gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
                radiusX: (sheen_box.width() * SHEEN.rx) as f32,
                radiusY: (sheen_box.height() * SHEEN.ry) as f32,
            };
            let brush = rt
                .CreateRadialGradientBrush(&props, None, &collection)
                .map_err(|e| device_err("radial brush", e))?;
            brush.SetOpacity(SHEEN_OPACITY as f32);
            rt.FillRoundedRectangle(&rrect(sheen_box, radius * f), &brush);
        }
        Ok(())
    }

    unsafe fn inset_shadows(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        radius: f64,
        shadows: &[Shadow],
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            for shadow in shadows.iter().rev().filter(|s| s.inset) {
                let spread = shadow.spread * scale;
                let (w, h) = (rect.width(), rect.height());
                let hole = Rect::new(
                    spread + shadow.x * scale,
                    spread + shadow.y * scale,
                    w - spread + shadow.x * scale,
                    h - spread + shadow.y * scale,
                );
                let ring = self.ring_geometry(
                    (Rect::new(0.0, 0.0, w, h), radius),
                    (hole, (radius - spread).max(0.0)),
                )?;
                let brush = solid(rt, shadow.color, shadow.color.a)?;
                rt.SetTransform(&matrix(1.0, 1.0, rect.x0, rect.y0));
                rt.FillGeometry(&ring, &brush, None);
                rt.SetTransform(&identity());
            }
        }
        Ok(())
    }

    fn glow(&mut self, bhai: Rect, state: BhaiState, scene: &Frame) {
        let Some(glow) = glow_for(state) else { return };
        let pill = fitted_pill(bhai);
        let s = scene.scale;
        let (w, h) = (scene.width as usize, scene.height as usize);
        let pad = (glow.blur * s * 3.2).ceil();
        let x0 = ((pill.x0 - pad).floor().max(0.0)) as usize;
        let y0 = ((pill.y0 - pad).floor().max(0.0)) as usize;
        let x1 = (((pill.x1 + pad).ceil()) as usize).min(w);
        let y1 = (((pill.y1 + pad).ceil()) as usize).min(h);
        let (cw, ch) = (x1 - x0, y1 - y0);
        let local = Rect::new(
            pill.x0 - x0 as f64,
            pill.y0 - y0 as f64,
            pill.x1 - x0 as f64,
            pill.y1 - y0 as f64,
        );
        let mut mask = Mask::from_rrect(cw, ch, local, local.height() / 2.0);
        mask.blur(glow.blur * s);
        let c = glow.color.premultiplied();
        let radius = scene.radius;
        let shell = scene.shell;
        let stride = w * 4;
        let limit = scene.clip();
        let px = self.pixels_mut();
        for y in 0..ch {
            for x in 0..cw {
                if let Some(l) = limit {
                    let (fx, fy) = ((x0 + x) as f64 + 0.5, (y0 + y) as f64 + 0.5);
                    if fx < l.x0 || fx > l.x1 || fy < l.y0 || fy > l.y1 {
                        continue;
                    }
                }
                let a = mask.data[y * cw + x];
                if a <= 0.0 {
                    continue;
                }
                let inside =
                    rrect_cover((x0 + x) as f64 + 0.5, (y0 + y) as f64 + 0.5, shell, radius);
                let k = a * inside;
                if k <= 0.0 {
                    continue;
                }
                let src = [c[0] * k, c[1] * k, c[2] * k, c[3] * k];
                let o = (y0 + y) * stride + (x0 + x) * 4;
                let inv = 1.0 - src[3];
                let b = px[o] as f32 / 255.0 * inv + src[2];
                let g = px[o + 1] as f32 / 255.0 * inv + src[1];
                let r = px[o + 2] as f32 / 255.0 * inv + src[0];
                let a2 = px[o + 3] as f32 / 255.0 * inv + src[3];
                px[o] = (b * 255.0 + 0.5) as u8;
                px[o + 1] = (g * 255.0 + 0.5) as u8;
                px[o + 2] = (r * 255.0 + 0.5) as u8;
                px[o + 3] = (a2 * 255.0 + 0.5) as u8;
            }
        }
    }

    unsafe fn draw_bhai(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        state: BhaiState,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let snapped = rect;
            let k = (snapped.width() / crate::capsule::BHAI_VIEW_W)
                .min(snapped.height() / crate::capsule::BHAI_VIEW_H);
            let ox = snapped.x0 + (snapped.width() - crate::capsule::BHAI_VIEW_W * k) / 2.0;
            let oy = snapped.y0 + (snapped.height() - crate::capsule::BHAI_VIEW_H * k) / 2.0;
            let base = matrix(k, k, ox, oy);
            let layer = if state == BhaiState::Sleepy {
                let layer = rt.CreateLayer(None).map_err(|e| device_err("layer", e))?;
                let params = D2D1_LAYER_PARAMETERS {
                    contentBounds: D2D_RECT_F {
                        left: -1e9,
                        top: -1e9,
                        right: 1e9,
                        bottom: 1e9,
                    },
                    geometricMask: std::mem::ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: identity(),
                    opacity: 0.75,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS_NONE,
                };
                rt.PushLayer(&params, &layer);
                Some(layer)
            } else {
                None
            };
            rt.SetTransform(&base);
            let face = solid(rt, FACE, 1.0)?;
            let eye = solid(rt, EYE, 1.0)?;
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: 36.0,
                        bottom: 21.0,
                    },
                    radiusX: 10.5,
                    radiusY: 10.5,
                },
                &face,
            );
            let stroke_style = self
                .d2d
                .CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        dashCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 10.0,
                        dashStyle: D2D1_DASH_STYLE_SOLID,
                        dashOffset: 0.0,
                    },
                    None,
                )
                .map_err(|e| device_err("stroke style", e))?;
            for shape in face_shapes(state) {
                match *shape {
                    FaceShape::Eye { x, y, w, h, r, rot } => {
                        let m = match rot {
                            Some((deg, cx, cy)) => mul(rotation_about(deg, cx, cy), base),
                            None => base,
                        };
                        rt.SetTransform(&m);
                        rt.FillRoundedRectangle(&rrect(Rect::new(x, y, x + w, y + h), r), &eye);
                        rt.SetTransform(&base);
                    }
                    FaceShape::Disc { cx, cy, r } => fill_circle(rt, cx, cy, r, &eye),
                    FaceShape::Light { cx, cy, r } => fill_circle(rt, cx, cy, r, &face),
                    FaceShape::Stroke { d } => {
                        let geo = self.icon_geometry(d)?;
                        rt.DrawGeometry(&geo, &eye, 2.4, &stroke_style);
                    }
                }
            }
            rt.SetTransform(&identity());
            if let Some(_layer) = layer {
                rt.PopLayer();
            }
        }
        Ok(())
    }

    unsafe fn draw_text(
        &mut self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        text: &str,
        em: Option<&str>,
        style: &TextStyle,
        scene: &Frame,
    ) -> Result<(), GlassError> {
        let run = RunStyle {
            size: style.size,
            weight: style.weight.css(),
            mono: style.mono,
        };
        let line = self.fonts.line_box(run, style.line)?;
        let multi = style.max_lines > 1;
        let (layout, range) = if multi {
            let flow = Flow {
                width: rect.width(),
                anywhere: style.anywhere,
                line: style.line,
                baseline: line.baseline,
                tracking: style.tracking,
            };
            self.fonts.flow_layout(text, em, run, &flow)?
        } else {
            let made = self
                .fonts
                .styled_layout(text, em, run, rect.width().max(1.0))?;
            if style.tracking != 0.0 {
                self.fonts.track(&made.0, style.tracking, text, em)?;
            }
            made
        };
        // SAFETY: forwarded from `paint`; ranges are in UTF-16 units within the string.
        unsafe {
            if let Some(range) = range {
                let soft = solid(rt, SOFT, 1.0)?;
                layout
                    .SetDrawingEffect(&soft, range)
                    .map_err(|e| GlassError::Font(format!("em colour: {e}")))?;
            }
            let natural = Fonts::width_of(&layout);
            if !multi && natural > rect.width() + 0.01 {
                self.fonts.trim_with_ellipsis(&layout, run)?;
            }
            let scale = scene.scale;
            let css_style = RunStyle {
                size: run.size / scale,
                ..run
            };
            let css_line = self.fonts.line_box(css_style, style.line / scale)?;
            let baseline = crate::text::device_baseline(rect.y0, scale, css_line.baseline);
            let origin_y = baseline - Fonts::first_baseline(&layout);

            let collected = Rc::new(Collected::default());
            collected.default_color.set(Some(style.color));
            let renderer = Collector::create(
                &self.fonts.factory,
                self.masks,
                collected.clone(),
                self.glyphs.clone(),
            );
            layout
                .Draw(None, &renderer, rect.x0 as f32, origin_y as f32)
                .map_err(|e| GlassError::Font(format!("text draw: {e}")))?;
            if !collected.has_color.get() {
                let mut clip = Rect::new(rect.x0, rect.y0 - 4.0, rect.x1, rect.y1 + 4.0);
                if let Some(view) = self.view_clip {
                    clip = clip.intersect(view);
                }
                self.pending.push((collected, clip));
                return Ok(());
            }
            let brush = solid(rt, style.color, style.color.a)?;
            let clip = rc(Rect::new(rect.x0, rect.y0 - 4.0, rect.x1, rect.y1 + 4.0));
            rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            rt.DrawTextLayout(
                Vector2 {
                    X: rect.x0 as f32,
                    Y: origin_y as f32,
                },
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
            );
            rt.PopAxisAlignedClip();
        }
        Ok(())
    }

    fn blit_masks(&mut self, collected: &Collected, clip: Rect, scene: &Frame) {
        let clip = match scene.clip() {
            Some(c) => clip.intersect(c),
            None => clip,
        };
        let (w, h) = (scene.width as i64, scene.height as i64);
        let tuning = self.masks;
        let stride = (w * 4) as usize;
        let px = self.pixels_mut();
        for mask in collected.masks.borrow().iter() {
            let table = lut(luminance(mask.color), &tuning);
            for j in 0..mask.h {
                let y = mask.y as i64 + j as i64;
                if y < 0 || y >= h || (y as f64) < clip.y0.floor() || (y as f64) >= clip.y1.ceil() {
                    continue;
                }
                for i in 0..mask.w {
                    let x = mask.x as i64 + i as i64;
                    if x < 0
                        || x >= w
                        || (x as f64) < clip.x0.floor()
                        || (x as f64) >= clip.x1.ceil()
                    {
                        continue;
                    }
                    let cov = table[mask.coverage[j * mask.w + i] as usize] as f32 / 255.0;
                    if cov <= 0.0 {
                        continue;
                    }
                    let a = cov * mask.color.a as f32;
                    let o = y as usize * stride + x as usize * 4;
                    let inv = 1.0 - a;
                    let c = [mask.color.b, mask.color.g, mask.color.r];
                    for k in 0..3 {
                        let v = c[k] as f32 * a + px[o + k] as f32 * inv;
                        px[o + k] = (v + 0.5) as u8;
                    }
                    px[o + 3] = ((a + px[o + 3] as f32 / 255.0 * inv) * 255.0 + 0.5) as u8;
                }
            }
        }
    }

    unsafe fn draw_progress(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        value: f32,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let r = rect.height() / 2.0;
            let track = solid(rt, TEXT, 0.10)?;
            rt.FillRoundedRectangle(&rrect(rect, r), &track);
            let fill = solid(rt, ELECTRIC, 1.0)?;
            let v = value.clamp(0.0, 1.0) as f64;
            let mask = self
                .d2d
                .CreateRoundedRectangleGeometry(&rrect(rect, r))
                .map_err(|e| device_err("rrect geometry", e))?;
            let layer = rt.CreateLayer(None).map_err(|e| device_err("layer", e))?;
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F {
                    left: -1e9,
                    top: -1e9,
                    right: 1e9,
                    bottom: 1e9,
                },
                geometricMask: std::mem::ManuallyDrop::new(Some(
                    mask.cast::<ID2D1Geometry>()
                        .map_err(|e| device_err("geometry cast", e))?,
                )),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            rt.PushLayer(&params, &layer);
            rt.SetTransform(&matrix(v, 1.0, rect.x0 * (1.0 - v), 0.0));
            rt.FillRoundedRectangle(&rrect(rect, r), &fill);
            rt.SetTransform(&identity());
            rt.PopLayer();
            drop(std::mem::ManuallyDrop::into_inner(params.geometricMask));
        }
        Ok(())
    }

    unsafe fn draw_thumb(
        &mut self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        item_id: u64,
        scale: f64,
    ) -> Result<(), GlassError> {
        let snapped = Rect::new(
            rect.x0.round(),
            rect.y0.round(),
            rect.x1.round(),
            rect.y1.round(),
        );
        let (w, h) = (snapped.width() as usize, snapped.height() as usize);
        let rounded = rrect(snapped, R_SM * scale);
        // SAFETY: forwarded from `paint`; the pixel slice outlives the CreateBitmap call, which copies it.
        unsafe {
            let card = solid(rt, CARD, 1.0)?;
            rt.FillRoundedRectangle(&rounded, &card);
            let Some(pixels) = self.thumbs.pixels(item_id, w, h) else {
                return Ok(());
            };
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let bitmap = rt
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: w as u32,
                        height: h as u32,
                    },
                    Some(pixels.as_ptr().cast()),
                    (w * 4) as u32,
                    &props,
                )
                .map_err(|e| device_err("bitmap", e))?;
            let brush = rt
                .CreateBitmapBrush(&bitmap, None, None)
                .map_err(|e| device_err("bitmap brush", e))?;
            brush.SetTransform(&matrix(1.0, 1.0, snapped.x0, snapped.y0));
            rt.FillRoundedRectangle(&rounded, &brush);
        }
        Ok(())
    }

    pub fn release_thumbnails(&mut self) {
        self.thumbs = Thumbs::default();
    }

    pub fn thumb_stats(&self) -> crate::thumbs::ThumbStats {
        self.thumbs.stats()
    }

    pub fn take_missing_thumbnails(&mut self) -> Vec<u64> {
        self.thumbs.take_missing()
    }

    pub fn set_thumbnail(&mut self, item_id: u64, encoded: &[u8]) -> Result<(), GlassError> {
        self.thumbs.insert(item_id, encoded)
    }

    unsafe fn draw_button(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        look: ButtonLook,
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let ButtonLook {
                variant,
                disabled,
                focused,
                hot,
                pressed,
            } = look;
            let rect = if pressed && !disabled {
                let (cx, cy) = ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0);
                let (hw, hh) = (rect.width() * 0.485, rect.height() * 0.485);
                Rect::new(cx - hw, cy - hh, cx + hw, cy + hh)
            } else {
                rect
            };
            let r = rect.height() / 2.0;
            if focused {
                self.outer_rings(rt, rect, r, &FOCUS_RING, scale)?;
            }
            if disabled {
                let brush = solid(rt, Color::rgba(255, 255, 255, 0.06), 0.06)?;
                rt.FillRoundedRectangle(&rrect(rect, r), &brush);
                return Ok(());
            }
            let (grad, shadows): (&Linear, &[Shadow]) = match (variant, hot) {
                (ButtonVariant::Primary, false) => (&PRIMARY, &PRIMARY_SHADOW),
                (ButtonVariant::Primary, true) => (&PRIMARY_HOVER, &PRIMARY_SHADOW),
                (ButtonVariant::Glass, false) => (&GLASS_BUTTON, &GLASS_BUTTON_SHADOW),
                (ButtonVariant::Glass, true) => (&GLASS_BUTTON_HOVER, &GLASS_BUTTON_SHADOW),
                (ButtonVariant::Quiet, hot) => {
                    if hot {
                        let brush = solid(rt, TEXT.with_alpha(0.06), 0.06)?;
                        rt.FillRoundedRectangle(&rrect(rect, r), &brush);
                    }
                    return Ok(());
                }
                (ButtonVariant::Done, _) => {
                    let brush = solid(rt, OK_WASH, OK_WASH.a)?;
                    rt.FillRoundedRectangle(&rrect(rect, r), &brush);
                    return Ok(());
                }
            };
            self.gradient_fill(rt, rect, r, grad)?;
            self.inset_shadows(rt, rect, r, shadows, scale)?;
        }
        Ok(())
    }

    unsafe fn gradient_fill(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        r: f64,
        grad: &Linear,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let stops: Vec<D2D1_GRADIENT_STOP> = grad
                .stops
                .iter()
                .map(|s| D2D1_GRADIENT_STOP {
                    position: s.pos as f32,
                    color: col(s.color, s.color.a),
                })
                .collect();
            let collection = rt
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .map_err(|e| device_err("gradient stops", e))?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2 {
                    X: rect.x0 as f32,
                    Y: rect.y0 as f32,
                },
                endPoint: Vector2 {
                    X: rect.x0 as f32,
                    Y: rect.y1 as f32,
                },
            };
            let brush = rt
                .CreateLinearGradientBrush(&props, None, &collection)
                .map_err(|e| device_err("linear brush", e))?;
            rt.FillRoundedRectangle(&rrect(rect, r), &brush);
        }
        Ok(())
    }

    fn ring_geometry(
        &self,
        outer: (Rect, f64),
        inner: (Rect, f64),
    ) -> Result<ID2D1PathGeometry, GlassError> {
        let bits = |r: Rect, k: f64| {
            [
                r.x0.to_bits(),
                r.y0.to_bits(),
                r.x1.to_bits(),
                r.y1.to_bits(),
                k.to_bits(),
            ]
        };
        let mut key = [0u64; 10];
        key[..5].copy_from_slice(&bits(outer.0, outer.1));
        key[5..].copy_from_slice(&bits(inner.0, inner.1));
        if let Some(found) = self.geos.borrow().rings.get(&key) {
            return Ok(found.clone());
        }
        // SAFETY: factory calls on objects owned here; the sink is closed before the geometry is used.
        let ring = unsafe {
            let outer = self
                .d2d
                .CreateRoundedRectangleGeometry(&rrect(outer.0, outer.1))
                .map_err(|e| device_err("rrect geometry", e))?;
            let inner = self
                .d2d
                .CreateRoundedRectangleGeometry(&rrect(inner.0, inner.1))
                .map_err(|e| device_err("rrect geometry", e))?;
            let ring = self
                .d2d
                .CreatePathGeometry()
                .map_err(|e| device_err("path geometry", e))?;
            let sink = ring.Open().map_err(|e| device_err("open sink", e))?;
            outer
                .CombineWithGeometry(&inner, D2D1_COMBINE_MODE_EXCLUDE, None, 0.05, &sink)
                .map_err(|e| device_err("combine", e))?;
            sink.Close().map_err(|e| device_err("close sink", e))?;
            ring
        };
        let mut geos = self.geos.borrow_mut();
        if geos.rings.len() >= GEOMETRY_CACHE {
            geos.rings.clear();
        }
        geos.rings.insert(key, ring.clone());
        Ok(ring)
    }

    fn icon_geometry(&self, d: &'static str) -> Result<ID2D1PathGeometry, GlassError> {
        let key = (d.as_ptr() as usize, d.len());
        if let Some(found) = self.geos.borrow().icons.get(&key) {
            return Ok(found.clone());
        }
        let geo = path_geometry(&self.d2d, d)?;
        self.geos.borrow_mut().icons.insert(key, geo.clone());
        Ok(geo)
    }

    unsafe fn outer_rings(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        radius: f64,
        shadows: &[Shadow],
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            for shadow in shadows.iter().rev().filter(|s| !s.inset && s.blur == 0.0) {
                let spread = shadow.spread * scale;
                let (w, h) = (rect.width(), rect.height());
                let ring = self.ring_geometry(
                    (
                        Rect::new(-spread, -spread, w + spread, h + spread),
                        radius + spread,
                    ),
                    (Rect::new(0.0, 0.0, w, h), radius),
                )?;
                let brush = solid(rt, shadow.color, shadow.color.a)?;
                rt.SetTransform(&matrix(1.0, 1.0, rect.x0, rect.y0));
                rt.FillGeometry(&ring, &brush, None);
                rt.SetTransform(&identity());
            }
        }
        Ok(())
    }

    unsafe fn draw_shape(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        radius: f64,
        look: ShapeLook,
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let fill = |color: Color| -> Result<(), GlassError> {
                let brush = solid(rt, color, color.a)?;
                rt.FillRoundedRectangle(&rrect(rect, radius), &brush);
                Ok(())
            };
            match look {
                ShapeLook::TabsTrack => {
                    fill(RAISED)?;
                    self.inset_shadows(rt, rect, radius, &[ring(LINE, 1.0)], scale)
                }
                ShapeLook::TabOn => {
                    self.gradient_fill(rt, rect, radius, &GLASS_BUTTON_HOVER)?;
                    self.inset_shadows(rt, rect, radius, &GLASS_BUTTON_SHADOW, scale)
                }
                ShapeLook::FieldFocus => {
                    fill(RAISED)?;
                    let halo = Shadow {
                        inset: false,
                        x: 0.0,
                        y: 0.0,
                        blur: 0.0,
                        spread: 4.0,
                        color: ELECTRIC.with_alpha(0.22),
                    };
                    self.outer_rings(rt, rect, radius, &[halo], scale)?;
                    self.inset_shadows(rt, rect, radius, &[ring(ELECTRIC, 1.0)], scale)
                }
                ShapeLook::ChipHot => {
                    fill(TEXT.with_alpha(0.06))?;
                    self.inset_shadows(rt, rect, radius, &[ring(LINE_STRONG, 1.0)], scale)
                }
                ShapeLook::FocusRing => self.outer_rings(rt, rect, radius, &FOCUS_RING, scale),
                ShapeLook::ChipOff => {
                    self.inset_shadows(rt, rect, radius, &[ring(LINE_STRONG, 1.0)], scale)
                }
                ShapeLook::ChipOn => {
                    fill(ELECTRIC_WASH)?;
                    let edge = ELECTRIC.with_alpha(0.45);
                    self.inset_shadows(rt, rect, radius, &[ring(edge, 1.0)], scale)
                }
                ShapeLook::Field => {
                    fill(RAISED)?;
                    self.inset_shadows(rt, rect, radius, &[ring(LINE_STRONG, 1.0)], scale)
                }
                ShapeLook::Kbd => {
                    fill(RAISED)?;
                    let under = Shadow {
                        inset: true,
                        x: 0.0,
                        y: -1.0,
                        blur: 0.0,
                        spread: 0.0,
                        color: TEXT.with_alpha(0.08),
                    };
                    self.inset_shadows(rt, rect, radius, &[ring(LINE, 1.0), under], scale)
                }
                ShapeLook::Tile => fill(RAISED),
                ShapeLook::Scrim => fill(SCRIM),
                ShapeLook::Rule => fill(LINE),
                ShapeLook::Banner => {
                    fill(CARD)?;
                    fill(AMBER_WASH)?;
                    self.inset_shadows(rt, rect, radius, &[ring(LINE_STRONG, 1.0)], scale)
                }
                ShapeLook::DotHere => {
                    let halo = Shadow {
                        inset: false,
                        x: 0.0,
                        y: 0.0,
                        blur: 0.0,
                        spread: 3.0,
                        color: OK_WASH,
                    };
                    self.outer_rings(rt, rect, radius, &[halo], scale)?;
                    fill(OK)
                }
                ShapeLook::DotAway => {
                    self.inset_shadows(rt, rect, radius, &[ring(FAINT, 1.5)], scale)
                }
            }
        }
    }

    unsafe fn draw_panel(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        radius: f64,
        fill: PanelFill,
        selected: bool,
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let color = match fill {
                PanelFill::Card => CARD,
                PanelFill::Raised => RAISED,
                PanelFill::Wash => ELECTRIC_WASH,
            };
            let brush = solid(rt, color, color.a)?;
            rt.FillRoundedRectangle(&rrect(rect, radius), &brush);
            if fill == PanelFill::Card {
                if selected {
                    self.outer_rings(rt, rect, radius, &SELECTED_RING, scale)?;
                    self.inset_shadows(rt, rect, radius, &SELECTED_RING, scale)?;
                } else {
                    self.inset_shadows(rt, rect, radius, &CARD_SHADOW, scale)?;
                }
            }
        }
        Ok(())
    }

    unsafe fn draw_target(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        tone: TargetTone,
        hot: bool,
        focus: bool,
        scale: f64,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let radius = R_MD * scale;
            if tone == TargetTone::Add {
                let ring = Shadow {
                    inset: true,
                    x: 0.0,
                    y: 0.0,
                    blur: 0.0,
                    spread: 1.5,
                    color: LINE_STRONG,
                };
                if hot && focus {
                    self.outer_rings(rt, rect, radius, &FOCUS_RING, scale)?;
                    self.outer_rings(rt, rect, radius, &SELECTED_RING, scale)?;
                    return self.inset_shadows(rt, rect, radius, &SELECTED_RING, scale);
                }
                return self.inset_shadows(rt, rect, radius, &[ring], scale);
            }
            let card = solid(rt, CARD, 1.0)?;
            rt.FillRoundedRectangle(&rrect(rect, radius), &card);
            if hot {
                if focus {
                    self.outer_rings(rt, rect, radius, &FOCUS_RING, scale)?;
                }
                let wash = solid(rt, ELECTRIC_WASH, ELECTRIC_WASH.a)?;
                rt.FillRoundedRectangle(&rrect(rect, radius), &wash);
                self.outer_rings(rt, rect, radius, &SELECTED_RING, scale)?;
                self.inset_shadows(rt, rect, radius, &SELECTED_RING, scale)?;
            } else {
                self.inset_shadows(rt, rect, radius, &CARD_SHADOW, scale)?;
            }
        }
        Ok(())
    }

    unsafe fn draw_icon(
        &self,
        rt: &ID2D1DCRenderTarget,
        rect: Rect,
        name: IconName,
        color: Color,
    ) -> Result<(), GlassError> {
        // SAFETY: forwarded from `paint`.
        unsafe {
            let k = rect.width() / 24.0;
            rt.SetTransform(&matrix(k, k, rect.x0, rect.y0));
            let brush = solid(rt, color, 1.0)?;
            let style = self
                .d2d
                .CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        dashCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 10.0,
                        dashStyle: D2D1_DASH_STYLE_SOLID,
                        dashOffset: 0.0,
                    },
                    None,
                )
                .map_err(|e| device_err("stroke style", e))?;
            for shape in icon_shapes(name) {
                match *shape {
                    IconShape::Path { d } => {
                        let geo = path_geometry(&self.d2d, d)?;
                        rt.DrawGeometry(&geo, &brush, ICON_STROKE as f32, &style);
                    }
                    IconShape::Rect { x, y, w, h, r } => {
                        rt.DrawRoundedRectangle(
                            &rrect(Rect::new(x, y, x + w, y + h), r),
                            &brush,
                            ICON_STROKE as f32,
                            &style,
                        );
                    }
                    IconShape::Circle { cx, cy, r } => {
                        rt.DrawEllipse(
                            &D2D1_ELLIPSE {
                                point: Vector2 {
                                    X: cx as f32,
                                    Y: cy as f32,
                                },
                                radiusX: r as f32,
                                radiusY: r as f32,
                            },
                            &brush,
                            ICON_STROKE as f32,
                            &style,
                        );
                    }
                }
            }
            rt.SetTransform(&identity());
        }
        Ok(())
    }
}

fn fitted_pill(bhai: Rect) -> Rect {
    let snapped = bhai;
    let k = (snapped.width() / crate::capsule::BHAI_VIEW_W)
        .min(snapped.height() / crate::capsule::BHAI_VIEW_H);
    let w = crate::capsule::BHAI_VIEW_W * k;
    let h = crate::capsule::BHAI_VIEW_H * k;
    let x = snapped.x0 + (snapped.width() - w) / 2.0;
    let y = snapped.y0 + (snapped.height() - h) / 2.0;
    Rect::new(x, y, x + w, y + h)
}

unsafe fn solid(
    rt: &ID2D1DCRenderTarget,
    c: Color,
    alpha: f64,
) -> Result<ID2D1SolidColorBrush, GlassError> {
    // SAFETY: plain brush creation on a live render target.
    unsafe {
        rt.CreateSolidColorBrush(&col(c, alpha), None)
            .map_err(|e| device_err("solid brush", e))
    }
}

unsafe fn fill_circle(
    rt: &ID2D1DCRenderTarget,
    cx: f64,
    cy: f64,
    r: f64,
    brush: &ID2D1SolidColorBrush,
) {
    // SAFETY: plain draw call on a live render target.
    unsafe {
        rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: Vector2 {
                    X: cx as f32,
                    Y: cy as f32,
                },
                radiusX: r as f32,
                radiusY: r as f32,
            },
            brush,
        );
    }
}

fn path_geometry(d2d: &ID2D1Factory, svg: &str) -> Result<ID2D1PathGeometry, GlassError> {
    let path =
        BezPath::from_svg(svg).map_err(|e| GlassError::Device(format!("svg path `{svg}`: {e}")))?;
    // SAFETY: the sink is opened and closed within this function; figures are begun and ended in order.
    unsafe {
        let geo = d2d
            .CreatePathGeometry()
            .map_err(|e| device_err("path geometry", e))?;
        let sink = geo.Open().map_err(|e| device_err("open sink", e))?;
        let mut open = false;
        let pt = |p: kurbo::Point| Vector2 {
            X: p.x as f32,
            Y: p.y as f32,
        };
        for el in path.elements() {
            match *el {
                PathEl::MoveTo(p) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(pt(p), D2D1_FIGURE_BEGIN_HOLLOW);
                    open = true;
                }
                PathEl::LineTo(p) => sink.AddLine(pt(p)),
                PathEl::QuadTo(a, b) => sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: pt(a),
                    point2: pt(b),
                }),
                PathEl::CurveTo(a, b, c) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: pt(a),
                    point2: pt(b),
                    point3: pt(c),
                }),
                PathEl::ClosePath => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close().map_err(|e| device_err("close sink", e))?;
        Ok(geo)
    }
}

fn make_params(fonts: &Fonts, t: TextTuning) -> Result<IDWriteRenderingParams, GlassError> {
    // SAFETY: plain factory call.
    unsafe {
        let p3 = fonts
            .factory
            .CreateCustomRenderingParams(
                t.gamma,
                t.enhanced_contrast,
                t.grayscale_contrast,
                if t.cleartype { 1.0 } else { 0.0 },
                if t.cleartype {
                    DWRITE_PIXEL_GEOMETRY_RGB
                } else {
                    DWRITE_PIXEL_GEOMETRY_FLAT
                },
                t.mode,
                DWRITE_GRID_FIT_MODE_DISABLED,
            )
            .map_err(|e| GlassError::Font(format!("rendering params: {e}")))?;
        p3.cast::<IDWriteRenderingParams>()
            .map_err(|e| GlassError::Font(format!("rendering params cast: {e}")))
    }
}
