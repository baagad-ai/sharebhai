use std::fmt;

pub mod capsule;
#[cfg(windows)]
pub mod dw;
pub mod geom;
#[cfg(windows)]
pub mod glyphs;
pub mod morph;
#[cfg(windows)]
pub mod render;
pub mod shapes;
#[cfg(test)]
mod shapes_parse;
pub mod strip;
pub mod surfaces;
pub mod text;
#[cfg(windows)]
pub mod thumbs;
pub mod tokens;
#[cfg(test)]
mod tokens_parse;

pub use accesskit::{Live, NodeId, Role};
pub use geom::ShadowFit;
pub use kurbo::{Point, Rect, Size};
pub use morph::ShellShape;
pub use render::Target;
pub use sharebhai_island_model::{
    ActionId, BhaiState, ButtonVariant, IconName, StripView, Surface, TargetTone, Tone,
};
pub use strip::{StripHit, StripScene, StripState, StripTarget};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    pub reduced_motion: bool,
    pub reduced_transparency: bool,
    pub high_contrast: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlassError {
    Device(String),
    Font(String),
}

impl fmt::Display for GlassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GlassError::Device(why) => write!(f, "the graphics device could not start: {why}"),
            GlassError::Font(why) => write!(f, "a font could not be loaded: {why}"),
        }
    }
}

impl std::error::Error for GlassError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextWeight {
    Regular,
    Medium,
    Semibold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f64,
    pub line: f64,
    pub weight: TextWeight,
    pub mono: bool,
    pub color: tokens::Color,
    pub max_lines: u8,
    pub tabular: bool,
    pub tracking: f64,
    pub anywhere: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelFill {
    Card,
    Raised,
    Wash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeLook {
    TabsTrack,
    TabOn,
    ChipOff,
    ChipOn,
    Field,
    Kbd,
    Tile,
    Scrim,
    Rule,
    Banner,
    DotHere,
    DotAway,
    FieldFocus,
    ChipHot,
    FocusRing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Shell {
        rect: LogicalRect,
        radius: f64,
    },
    Bhai {
        rect: LogicalRect,
        state: BhaiState,
    },
    Icon {
        rect: LogicalRect,
        name: IconName,
        color: tokens::Color,
    },
    Text {
        rect: LogicalRect,
        text: String,
        em: Option<String>,
        style: TextStyle,
    },
    Progress {
        rect: LogicalRect,
        value: f32,
    },
    Highlight {
        rect: LogicalRect,
        color: tokens::Color,
    },
    Thumb {
        rect: LogicalRect,
        item_id: u64,
    },
    Button {
        rect: LogicalRect,
        label: String,
        icon: Option<IconName>,
        variant: ButtonVariant,
        disabled: bool,
        focused: bool,
        hot: bool,
        pressed: bool,
    },
    Target {
        rect: LogicalRect,
        title: String,
        sub: String,
        icon: IconName,
        tone: TargetTone,
        hot: bool,
        focused: bool,
    },
    Chip {
        rect: LogicalRect,
        label: String,
    },
    Panel {
        rect: LogicalRect,
        radius: f64,
        fill: PanelFill,
        selected: bool,
    },
    Shape {
        rect: LogicalRect,
        radius: f64,
        look: ShapeLook,
    },
    Clip {
        rect: Option<LogicalRect>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HitTarget {
    Action(ActionId),
    Target(String),
    Body,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HitRegion {
    pub rect: LogicalRect,
    pub target: HitTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub struct A11yNode {
    pub id: NodeId,
    pub role: Role,
    pub name: String,
    pub rect: LogicalRect,
    pub value: Option<f64>,
    pub live: Option<Live>,
    pub focusable: bool,
    pub selectable: bool,
    pub selected: bool,
    pub action: Option<ActionId>,
    pub children: Vec<NodeId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect(pub Rect);

impl LogicalRect {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> LogicalRect {
        LogicalRect(Rect::new(x0, y0, x1, y1))
    }

    pub fn from_device(rect: Rect, scale: f64) -> LogicalRect {
        LogicalRect(Rect::new(
            rect.x0 / scale,
            rect.y0 / scale,
            rect.x1 / scale,
            rect.y1 / scale,
        ))
    }

    pub fn device(&self, scale: f64) -> Rect {
        let px = |v: f64| (v * scale * 64.0).round() / 64.0;
        Rect::new(px(self.0.x0), px(self.0.y0), px(self.0.x1), px(self.0.y1))
    }
}

impl std::ops::Deref for LogicalRect {
    type Target = Rect;

    fn deref(&self) -> &Rect {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub scale: f64,
    pub shell: LogicalRect,
    pub reach: Reach,
    pub ops: Vec<DrawOp>,
    pub hits: Vec<HitRegion>,
    pub a11y: Vec<A11yNode>,
    pub focus: Option<NodeId>,
    pub shadow: ShadowFit,
}

impl Scene {
    pub fn empty(scale: f64) -> Scene {
        Scene {
            scale,
            shell: LogicalRect(Rect::ZERO),
            reach: Reach::default(),
            ops: Vec::new(),
            hits: Vec::new(),
            a11y: Vec::new(),
            focus: None,
            shadow: ShadowFit::Plain,
        }
    }

    pub fn hit(&self, point: Point) -> Option<&HitRegion> {
        self.hits.iter().rev().find(|h| h.rect.contains(point))
    }

    pub fn size(&self) -> Size {
        Size::new(
            self.shell.width() + self.reach.left + self.reach.right,
            self.shell.height() + self.reach.top + self.reach.bottom,
        )
    }

    pub fn device_size(&self) -> (u32, u32) {
        let size = self.size();
        (
            (size.width.ceil() * self.scale).round() as u32,
            (size.height.round() * self.scale).round() as u32,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub premul_bgra: Vec<u8>,
}

impl Bitmap {
    pub fn empty() -> Bitmap {
        Bitmap {
            width: 0,
            height: 0,
            premul_bgra: Vec::new(),
        }
    }
}

impl TextWeight {
    pub fn css(self) -> u16 {
        match self {
            TextWeight::Regular => 400,
            TextWeight::Medium => 500,
            TextWeight::Semibold => 600,
        }
    }
}

#[cfg(windows)]
struct DwMeasure<'a>(&'a mut dw::Fonts);

#[cfg(windows)]
impl capsule::Measure for DwMeasure<'_> {
    fn width(&mut self, text: &str, em: Option<&str>, style: &TextStyle) -> f64 {
        let run = dw::RunStyle {
            size: style.size,
            weight: style.weight.css(),
            mono: style.mono,
        };
        match self.0.styled_layout(text, em, run, 10_000.0) {
            Ok((layout, _)) => {
                if style.tracking != 0.0 {
                    let _ = self.0.track(&layout, style.tracking, text, em);
                }
                dw::Fonts::width_of(&layout)
            }
            Err(_) => 0.0,
        }
    }

    fn flow(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: f64,
        max_lines: usize,
        anywhere: bool,
    ) -> capsule::Flowed {
        let run = dw::RunStyle {
            size: style.size,
            weight: style.weight.css(),
            mono: style.mono,
        };
        let baseline = self
            .0
            .line_box(run, style.line)
            .map_or(style.line, |l| l.baseline);
        let flow = dw::Flow {
            width,
            anywhere,
            line: style.line,
            baseline,
            tracking: style.tracking,
        };
        match self.0.clamp_lines(text, run, &flow, max_lines) {
            Ok((shown, lines)) => capsule::Flowed { text: shown, lines },
            Err(_) => capsule::Flowed {
                text: text.to_string(),
                lines: 1,
            },
        }
    }
}

pub struct Glass {
    appearance: Appearance,
    strips: strip::StripCache,
    #[cfg(windows)]
    renderer: render::Renderer,
}

impl Glass {
    pub fn new(appearance: Appearance) -> Result<Glass, GlassError> {
        Glass::with_tuning(appearance, render::TextTuning::default())
    }

    #[cfg(windows)]
    pub fn with_tuning(
        appearance: Appearance,
        tuning: render::TextTuning,
    ) -> Result<Glass, GlassError> {
        Ok(Glass {
            appearance,
            strips: strip::StripCache::default(),
            renderer: render::Renderer::new(tuning)?,
        })
    }

    #[cfg(windows)]
    pub fn renderer_mut(&mut self) -> &mut render::Renderer {
        &mut self.renderer
    }

    pub fn appearance(&self) -> Appearance {
        self.appearance
    }

    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.appearance = appearance;
    }

    #[cfg(windows)]
    pub fn thumbnail_stats(&self) -> thumbs::ThumbStats {
        self.renderer.thumb_stats()
    }

    #[cfg(windows)]
    pub fn take_missing_thumbnails(&mut self) -> Vec<u64> {
        self.renderer.take_missing_thumbnails()
    }

    #[cfg(windows)]
    pub fn set_thumbnail(&mut self, item_id: u64, encoded: &[u8]) -> Result<(), GlassError> {
        self.renderer.set_thumbnail(item_id, encoded)
    }

    pub fn shell_shape(&mut self, surface: &Surface) -> morph::ShellShape {
        let scene = self.layout(surface, 1.0);
        let radius = scene
            .ops
            .iter()
            .find_map(|op| match op {
                DrawOp::Shell { radius, .. } => Some(*radius),
                _ => None,
            })
            .unwrap_or(0.0);
        morph::ShellShape::of(scene.shell, radius)
    }

    pub fn layout(&mut self, surface: &Surface, scale: f64) -> Scene {
        match surface {
            Surface::Rest(view) => {
                capsule::layout_capsule(view, scale, &mut DwMeasure(&mut self.renderer.fonts))
            }
            Surface::Peek(view) => {
                surfaces::layout_peek(view, scale, &mut DwMeasure(&mut self.renderer.fonts))
            }
            Surface::Drop(view) => {
                surfaces::layout_drop(view, scale, &mut DwMeasure(&mut self.renderer.fonts))
            }
            Surface::Pick(view) => {
                surfaces::layout_pick(view, scale, &mut DwMeasure(&mut self.renderer.fonts))
            }
            Surface::Opening(view) => {
                surfaces::layout_opening(view, scale, &mut DwMeasure(&mut self.renderer.fonts))
            }
            Surface::SetupWelcome(view) => surfaces::layout_setup_welcome(
                view,
                scale,
                &mut DwMeasure(&mut self.renderer.fonts),
            ),
            Surface::Strip(view) => self.layout_strip(view, StripState::default(), scale).scene,
        }
    }

    pub fn layout_strip(
        &mut self,
        view: &sharebhai_island_model::StripView,
        state: StripState,
        scale: f64,
    ) -> StripScene {
        strip::layout_strip(
            view,
            state,
            scale,
            &mut self.strips,
            &mut DwMeasure(&mut self.renderer.fonts),
        )
    }

    pub fn release_strip_caches(&mut self) {
        self.strips.release();
        #[cfg(windows)]
        self.renderer.release_thumbnails();
    }

    pub fn cached_strip_cards(&self) -> usize {
        self.strips.cached_cards()
    }

    pub fn paint(&mut self, scene: &Scene) -> Bitmap {
        self.renderer
            .paint(scene)
            .unwrap_or_else(|_| Bitmap::empty())
    }

    pub fn paint_into(&mut self, scene: &Scene, out: &mut Bitmap) {
        if self.renderer.paint_into(scene, out).is_err() {
            *out = Bitmap::empty();
        }
    }

    pub fn paint_into_morph(&mut self, scene: &Scene, shape: ShellShape, out: &mut Bitmap) {
        if self.renderer.paint_into_morph(scene, shape, out).is_err() {
            *out = Bitmap::empty();
        }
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
        // SAFETY: forwarded; the caller upholds the target contract.
        unsafe { self.renderer.paint_to_target(scene, shape, target, damage) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sharebhai_island_model::{CapsuleView, Lead, Right};

    fn rest() -> Surface {
        Surface::Rest(CapsuleView {
            lead: Lead::Bhai {
                state: BhaiState::Rest,
            },
            text: "Nothing shared yet".into(),
            em: None,
            tone: Tone::Dim,
            right: Right::None,
            pct: None,
            phones: 0,
            transfer: false,
            error: false,
        })
    }

    #[test]
    fn a_rest_surface_lays_out_a_shell_bhai_and_its_line() {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&rest(), 1.5);
        assert_eq!(scene.scale, 1.5);
        assert!(matches!(scene.ops[0], DrawOp::Shell { .. }));
        assert!(scene.ops.iter().any(|o| matches!(
            o,
            DrawOp::Bhai {
                state: BhaiState::Rest,
                ..
            }
        )));
        assert!(
            scene
                .ops
                .iter()
                .any(|o| matches!(o, DrawOp::Text { text, .. } if text == "Nothing shared yet"))
        );
    }

    #[test]
    fn painting_fills_the_shell_and_leaves_the_far_corner_clear() {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&rest(), 1.0);
        let bmp = glass.paint(&scene);
        let (w, h) = scene.device_size();
        assert_eq!((bmp.width, bmp.height), (w, h));
        let at = |x: usize, y: usize| {
            &bmp.premul_bgra[(y * w as usize + x) * 4..(y * w as usize + x) * 4 + 4]
        };
        assert!(at(150, 36)[3] > 240);
        assert_eq!(at(0, 0)[3], 0);
        for px in bmp.premul_bgra.as_chunks::<4>().0 {
            assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        }
    }

    #[test]
    fn a_second_paint_of_the_same_size_reuses_the_shadow() {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&rest(), 1.0);
        glass.paint(&scene);
        glass.paint(&scene);
        assert_eq!(glass.renderer_mut().shadow_rebuilds, 1);
    }

    #[test]
    fn alternating_between_two_sizes_builds_each_base_layer_once() {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let small = glass.layout(&rest(), 1.0);
        let large = glass.layout(&rest(), 1.5);
        for _ in 0..3 {
            glass.paint(&small);
            glass.paint(&large);
        }
        assert_eq!(glass.renderer_mut().shadow_rebuilds, 2);
    }

    #[test]
    fn painting_into_a_bitmap_reuses_its_buffer() {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&rest(), 1.0);
        let mut bitmap = Bitmap::empty();
        glass.paint_into(&scene, &mut bitmap);
        let (ptr, first) = (bitmap.premul_bgra.as_ptr(), bitmap.premul_bgra.clone());
        glass.paint_into(&scene, &mut bitmap);
        assert_eq!(bitmap.premul_bgra.as_ptr(), ptr);
        assert_eq!(bitmap.premul_bgra, first);
        assert_eq!(bitmap, glass.paint(&scene));
    }

    #[test]
    fn the_topmost_hit_region_wins() {
        let mut scene = Scene::empty(1.0);
        scene.hits.push(HitRegion {
            rect: LogicalRect::new(0.0, 0.0, 100.0, 40.0),
            target: HitTarget::Body,
        });
        scene.hits.push(HitRegion {
            rect: LogicalRect::new(10.0, 10.0, 50.0, 30.0),
            target: HitTarget::Action(ActionId::Allow),
        });
        let hit = scene.hit(Point::new(20.0, 20.0)).unwrap();
        assert_eq!(hit.target, HitTarget::Action(ActionId::Allow));
        assert_eq!(
            scene.hit(Point::new(80.0, 20.0)).unwrap().target,
            HitTarget::Body
        );
        assert!(scene.hit(Point::new(200.0, 20.0)).is_none());
    }

    #[test]
    fn the_scene_size_includes_the_shadow_reach() {
        let mut scene = Scene::empty(1.0);
        scene.shell = LogicalRect::new(56.0, 30.0, 456.0, 110.0);
        scene.reach = Reach {
            left: 56.0,
            top: 30.0,
            right: 56.0,
            bottom: 82.0,
        };
        assert_eq!(scene.size(), Size::new(512.0, 192.0));
    }
}
