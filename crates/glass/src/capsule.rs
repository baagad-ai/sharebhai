use kurbo::Rect;
use sharebhai_island_model::{ActionId, ButtonVariant, CapsuleView, IconName, Lead, Right, Tone};

use crate::geom::{raw_reach_of, reach_of};
use crate::tokens::*;
use crate::{DrawOp, HitRegion, HitTarget, LogicalRect, Reach, Scene, TextStyle, TextWeight};

pub const BHAI_VIEW_W: f64 = 36.0;
pub const BHAI_VIEW_H: f64 = 21.0;
const BHAI_CSS: f64 = 44.0;
const SHELL_W_MAX: f64 = 400.0;
const SHELL_H: f64 = 48.0;
const KICON: f64 = 32.0;
const HAIR_H: f64 = 3.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flowed {
    pub text: String,
    pub lines: usize,
}

pub trait Measure {
    fn width(&mut self, text: &str, em: Option<&str>, style: &TextStyle) -> f64;

    fn flow(
        &mut self,
        text: &str,
        _style: &TextStyle,
        _width: f64,
        _max_lines: usize,
        _anywhere: bool,
    ) -> Flowed {
        Flowed {
            text: text.to_string(),
            lines: 1,
        }
    }
}

fn lead_color(tone: Tone) -> Color {
    match tone {
        Tone::Normal => TEXT,
        Tone::Dim => SOFT,
        Tone::Bad => BAD,
        Tone::Warn => AMBER,
    }
}

fn weight_of(tone: Tone) -> TextWeight {
    match tone {
        Tone::Dim => TextWeight::Regular,
        _ => TextWeight::Medium,
    }
}

pub fn bhai_height_for(size: f64) -> f64 {
    (size * BHAI_VIEW_H / BHAI_VIEW_W * 10.0).round() / 10.0
}

pub fn bhai_height_css() -> f64 {
    bhai_height_for(BHAI_CSS)
}

pub(crate) fn style_of(t: TypeToken, weight: TextWeight, scale: f64, color: Color) -> TextStyle {
    TextStyle {
        size: t.size * scale,
        line: t.line * scale,
        weight,
        mono: t.mono,
        color,
        max_lines: 1,
        tabular: false,
        tracking: 0.0,
        anywhere: false,
    }
}

pub(crate) fn into_logical(mut scene: Scene) -> Scene {
    let s = scene.scale;
    let lr = |r: &mut LogicalRect| *r = LogicalRect::from_device(r.0, s);
    lr(&mut scene.shell);
    scene.reach = Reach {
        left: scene.reach.left / s,
        top: scene.reach.top / s,
        right: scene.reach.right / s,
        bottom: scene.reach.bottom / s,
    };
    for hit in &mut scene.hits {
        lr(&mut hit.rect);
    }
    for node in &mut scene.a11y {
        lr(&mut node.rect);
    }
    for op in &mut scene.ops {
        match op {
            DrawOp::Shell { rect, radius } => {
                lr(rect);
                *radius /= s;
            }
            DrawOp::Text { rect, style, .. } => {
                lr(rect);
                style.size /= s;
                style.line /= s;
                style.tracking /= s;
            }
            DrawOp::Bhai { rect, .. }
            | DrawOp::Icon { rect, .. }
            | DrawOp::Progress { rect, .. }
            | DrawOp::Thumb { rect, .. }
            | DrawOp::Button { rect, .. }
            | DrawOp::Target { rect, .. }
            | DrawOp::Highlight { rect, .. }
            | DrawOp::Chip { rect, .. } => lr(rect),
            DrawOp::Panel { rect, radius, .. } | DrawOp::Shape { rect, radius, .. } => {
                lr(rect);
                *radius /= s;
            }
            DrawOp::Clip { rect } => {
                if let Some(rect) = rect {
                    lr(rect);
                }
            }
        }
    }
    scene
}

fn snap_box(r: Rect, scale: f64) -> Rect {
    let (x, y) = (r.x0.round(), r.y0.round());
    if scale.fract() == 0.0 {
        return Rect::new(x, y, x + r.width(), y + r.height());
    }
    Rect::new(x, y, r.x1.round(), r.y1.round())
}

struct RightSlot {
    width: f64,
    kind: Right,
    label: String,
    icon: Option<IconName>,
    variant: ButtonVariant,
    action: Option<ActionId>,
    color: Color,
    style: TextStyle,
    label_w: f64,
}

fn right_slot(view: &CapsuleView, s: f64, measure: &mut dyn Measure) -> Option<RightSlot> {
    match view.right {
        Right::None => None,
        Right::Pct => {
            let label = format!("{}%", view.pct.unwrap_or(0));
            let style = style_of(TYPE_MONO, TextWeight::Regular, s, ELECTRIC_TEXT);
            let width = measure.width(&label, None, &style);
            Some(RightSlot {
                width,
                kind: Right::Pct,
                label,
                icon: None,
                variant: ButtonVariant::Glass,
                action: None,
                color: ELECTRIC_TEXT,
                style,
                label_w: width,
            })
        }
        Right::Retry | Right::Fix => {
            let (label, icon, variant, action) = match view.right {
                Right::Retry => ("Retry", None, ButtonVariant::Glass, ActionId::Retry),
                _ => (
                    "Make Private",
                    Some(IconName::Shield),
                    ButtonVariant::Primary,
                    ActionId::FixNetwork,
                ),
            };
            let color = if variant == ButtonVariant::Primary {
                ON_ELECTRIC
            } else {
                TEXT
            };
            let style = style_of(TYPE_LABEL, TextWeight::Medium, s, color);
            let label_w = measure.width(label, None, &style);
            let icon_w = if icon.is_some() {
                ICON_SM * s + SPACE_1_5 * s
            } else {
                0.0
            };
            Some(RightSlot {
                width: SPACE_3 * s * 2.0 + icon_w + label_w,
                kind: view.right,
                label: label.to_string(),
                icon,
                variant,
                action: Some(action),
                color,
                style,
                label_w,
            })
        }
    }
}

fn pct_ops(slot: &RightSlot, left: f64, mid_y: f64, s: f64) -> Vec<DrawOp> {
    let h = TYPE_MONO.line * s;
    vec![DrawOp::Text {
        rect: LogicalRect::new(left, mid_y - h / 2.0, left + slot.width, mid_y + h / 2.0),
        text: slot.label.clone(),
        em: None,
        style: slot.style,
    }]
}

fn button_ops(slot: &RightSlot, left: f64, mid_y: f64, s: f64) -> Vec<DrawOp> {
    let h = H_COMPACT * s;
    let btn = Rect::new(left, mid_y - h / 2.0, left + slot.width, mid_y + h / 2.0);
    let mut ops = vec![DrawOp::Button {
        rect: LogicalRect(btn),
        label: slot.label.clone(),
        icon: slot.icon,
        variant: slot.variant,
        disabled: false,
        focused: false,
        hot: false,
        pressed: false,
    }];
    let mut cx = btn.x0 + SPACE_3 * s;
    if let Some(name) = slot.icon {
        let i = ICON_SM * s;
        ops.push(DrawOp::Icon {
            rect: LogicalRect::new(cx, mid_y - i / 2.0, cx + i, mid_y + i / 2.0),
            name,
            color: slot.color,
        });
        cx += i + SPACE_1_5 * s;
    }
    let lh = TYPE_LABEL.line * s;
    ops.push(DrawOp::Text {
        rect: LogicalRect::new(cx, mid_y - lh / 2.0, cx + slot.label_w, mid_y + lh / 2.0),
        text: slot.label.clone(),
        em: None,
        style: slot.style,
    });
    ops
}

pub fn layout_capsule(view: &CapsuleView, scale: f64, measure: &mut dyn Measure) -> Scene {
    let s = scale;
    let reach = reach_of(&SHELL_DROP, s);
    let raw = raw_reach_of(&SHELL_DROP, s);
    let bare = view.text.is_empty() && view.right == Right::None;
    let gap = if bare { SPACE_2 } else { SPACE_3 } * s;
    let pad_l = SPACE_2 * s;
    let pad_r = if bare { SPACE_3 } else { SPACE_4 } * s;

    let lead_w = match view.lead {
        Lead::Bhai { .. } => BHAI_CSS * s,
        Lead::Icon { .. } => (SPACE_1 + KICON) * s,
    };
    let count_style = style_of(TYPE_MONO, TextWeight::Regular, s, ELECTRIC_TEXT);
    let count = (view.phones > 1).then(|| view.phones.to_string());
    let count_w = count
        .as_ref()
        .map_or(0.0, |c| measure.width(c, None, &count_style));
    let phones_w = if view.phones == 0 {
        0.0
    } else {
        ICON_SM * s
            + if count.is_some() {
                SPACE_1 * s + count_w
            } else {
                0.0
            }
    };
    let text_style = style_of(TYPE_BODY, weight_of(view.tone), s, lead_color(view.tone));
    let text_w = if view.text.is_empty() {
        0.0
    } else {
        measure.width(&view.text, view.em.as_deref(), &text_style)
    };
    let right = right_slot(view, s, measure);

    let mut natural = pad_l + lead_w + pad_r;
    if view.phones > 0 {
        natural += gap + phones_w;
    }
    if !view.text.is_empty() {
        natural += gap + text_w;
    }
    if let Some(r) = &right {
        natural += gap + r.width;
    }
    let content_w = natural.min(SHELL_W_MAX * s);
    let shell_w = content_w;

    let shell = Rect::new(raw.left, raw.top, raw.left + shell_w, raw.top + SHELL_H * s);
    let mut scene = Scene::empty(scale);
    scene.shell = LogicalRect(shell);
    scene.reach = reach;
    scene.ops.push(DrawOp::Shell {
        rect: LogicalRect(shell),
        radius: (R_XL - SPACE_1) * s,
    });
    scene.hits.push(HitRegion {
        rect: LogicalRect(shell),
        target: HitTarget::Body,
    });

    let mid_y = (shell.y0 + shell.y1) / 2.0;
    let mut x = shell.x0 + pad_l;
    match view.lead {
        Lead::Bhai { state } => {
            let w = BHAI_CSS * s;
            let h = bhai_height_css() * s;
            let top = shell.y0 + (SHELL_H * s - h) / 2.0;
            scene.ops.push(DrawOp::Bhai {
                rect: LogicalRect(snap_box(Rect::new(x, top, x + w, top + h), s)),
                state,
            });
            x += w;
        }
        Lead::Icon { name } => {
            x += SPACE_1 * s;
            let d = KICON * s;
            let top = mid_y - d / 2.0;
            let box_ = Rect::new(x, top, x + d, top + d);
            scene.ops.push(DrawOp::Chip {
                rect: LogicalRect(box_),
                label: String::new(),
            });
            let i = ICON_SM * s;
            scene.ops.push(DrawOp::Icon {
                rect: LogicalRect::new(
                    box_.x0 + (d - i) / 2.0,
                    box_.y0 + (d - i) / 2.0,
                    box_.x0 + (d + i) / 2.0,
                    box_.y0 + (d + i) / 2.0,
                ),
                name,
                color: ELECTRIC_TEXT,
            });
            x += d;
        }
    }

    if view.phones > 0 {
        x += gap;
        let i = ICON_SM * s;
        scene.ops.push(DrawOp::Icon {
            rect: LogicalRect::new(x, mid_y - i / 2.0, x + i, mid_y + i / 2.0),
            name: IconName::Phone,
            color: ELECTRIC_TEXT,
        });
        if let Some(c) = count {
            let h = TYPE_MONO.line * s;
            let left = x + i + SPACE_1 * s;
            scene.ops.push(DrawOp::Text {
                rect: LogicalRect::new(left, mid_y - h / 2.0, left + count_w, mid_y + h / 2.0),
                text: c,
                em: None,
                style: count_style,
            });
        }
        x += phones_w;
    }

    let right_edge = shell.x1 - pad_r;
    let right_w = right.as_ref().map_or(0.0, |r| r.width);
    let right_left = right_edge - right_w;
    if !view.text.is_empty() {
        let line_left = x + gap;
        let line_right = if right.is_some() {
            right_left - gap
        } else {
            right_edge
        };
        let lh = TYPE_BODY.line * s;
        scene.ops.push(DrawOp::Text {
            rect: LogicalRect::new(
                line_left,
                mid_y - lh / 2.0,
                line_right.max(line_left),
                mid_y + lh / 2.0,
            ),
            text: view.text.clone(),
            em: view.em.clone(),
            style: text_style,
        });
    }
    if let Some(slot) = &right {
        scene.ops.extend(match slot.kind {
            Right::Pct => pct_ops(slot, right_left, mid_y, s),
            _ => button_ops(slot, right_left, mid_y, s),
        });
        if let Some(action) = slot.action.clone() {
            scene.hits.push(HitRegion {
                rect: LogicalRect::new(
                    right_left,
                    mid_y - H_COMPACT * s / 2.0,
                    right_edge,
                    mid_y + H_COMPACT * s / 2.0,
                ),
                target: HitTarget::Action(action),
            });
        }
    }

    if let Some(pct) = view.pct {
        let x0 = shell.x0 + SPACE_5 * s;
        let x1 = shell.x1 - SPACE_5 * s;
        let y1 = shell.y1 - SPACE_1 * s;
        scene.ops.push(DrawOp::Progress {
            rect: LogicalRect::new(x0, y1 - HAIR_H * s, x1, y1),
            value: pct as f32 / 100.0,
        });
    }
    into_logical(scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sharebhai_island_model::BhaiState;

    struct Fixed;
    impl Measure for Fixed {
        fn width(&mut self, text: &str, em: Option<&str>, style: &TextStyle) -> f64 {
            let chars = text.chars().count() + em.map_or(0, |e| e.chars().count() + 1);
            chars as f64 * style.size * 0.5
        }
    }

    fn view(text: &str, right: Right) -> CapsuleView {
        CapsuleView {
            lead: Lead::Bhai {
                state: BhaiState::Rest,
            },
            text: text.into(),
            em: None,
            tone: Tone::Normal,
            right,
            pct: None,
            phones: 0,
            transfer: false,
            error: false,
        }
    }

    fn text_op(scene: &Scene, index: usize) -> (Rect, String) {
        scene
            .ops
            .iter()
            .filter_map(|o| match o {
                DrawOp::Text { rect, text, .. } => Some((rect.device(scene.scale), text.clone())),
                _ => None,
            })
            .nth(index)
            .unwrap()
    }

    fn width_of(scene: &Scene) -> f64 {
        scene.shell.0.width()
    }

    #[test]
    fn bhai_alone_is_as_wide_as_bhai_and_its_padding() {
        let scene = layout_capsule(&view("", Right::None), 1.0, &mut Fixed);
        assert_eq!(scene.shell.0, Rect::new(56.0, 30.0, 120.0, 78.0));
        assert_eq!(scene.size(), kurbo::Size::new(176.0, 160.0));
    }

    #[test]
    fn one_phone_adds_a_16px_glyph_and_no_number() {
        let mut v = view("", Right::None);
        v.phones = 1;
        let scene = layout_capsule(&v, 1.0, &mut Fixed);
        assert_eq!(width_of(&scene), 8.0 + 44.0 + 8.0 + 16.0 + 12.0);
        assert!(!scene.ops.iter().any(|o| matches!(o, DrawOp::Text { .. })));
        let icon = scene
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Icon { rect, name, .. } if *name == IconName::Phone => {
                    Some(rect.device(1.0))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!((icon.x0, icon.width()), (56.0 + 8.0 + 44.0 + 8.0, 16.0));
    }

    #[test]
    fn two_or_more_phones_add_the_number_after_the_glyph() {
        let mut v = view("", Right::None);
        v.phones = 3;
        let scene = layout_capsule(&v, 1.0, &mut Fixed);
        let count_w = TYPE_MONO.size * 0.5;
        assert_eq!(
            width_of(&scene),
            8.0 + 44.0 + 8.0 + 16.0 + 4.0 + count_w + 12.0
        );
        let (rect, text) = text_op(&scene, 0);
        assert_eq!(text, "3");
        assert_eq!(rect.x0, 56.0 + 8.0 + 44.0 + 8.0 + 16.0 + 4.0);
    }

    #[test]
    fn a_line_widens_the_shell_to_fit_it() {
        let scene = layout_capsule(&view("x", Right::None), 1.0, &mut Fixed);
        assert_eq!(width_of(&scene), 8.0 + 44.0 + 12.0 + 14.0 * 0.5 + 16.0);
        assert_eq!(scene.shell.0.height(), 48.0);
    }

    #[test]
    fn the_shell_never_passes_400_wide() {
        let long = "a very long file name that goes on ".repeat(6);
        let scene = layout_capsule(&view(&long, Right::None), 1.0, &mut Fixed);
        assert_eq!(scene.shell.0, Rect::new(56.0, 30.0, 456.0, 78.0));
        let (rect, _) = text_op(&scene, 0);
        assert_eq!(rect.x1, 456.0 - 16.0);
    }

    #[test]
    fn at_150_percent_every_length_scales() {
        let scene = layout_capsule(&view("", Right::None), 1.5, &mut Fixed);
        assert_eq!(scene.shell.device(1.5), Rect::new(84.0, 45.0, 180.0, 117.0));
        assert_eq!(scene.device_size(), (264, 240));
    }

    #[test]
    fn the_line_starts_after_bhai_and_the_gap() {
        let scene = layout_capsule(&view("x", Right::None), 1.0, &mut Fixed);
        let (rect, _) = text_op(&scene, 0);
        assert_eq!(rect.x0, 56.0 + 8.0 + 44.0 + 12.0);
        assert_eq!(rect.x1, scene.shell.0.x1 - 16.0);
        assert_eq!((rect.y0, rect.y1), (44.0, 64.0));
    }

    #[test]
    fn bhai_is_pinned_to_a_whole_pixel_origin_and_keeps_its_257_height() {
        let scene = layout_capsule(&view("x", Right::None), 1.0, &mut Fixed);
        let rect = scene
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Bhai { rect, .. } => Some(rect.device(1.0)),
                _ => None,
            })
            .unwrap();
        assert!((rect.height() - 25.7).abs() <= 1.0 / 64.0);
        assert_eq!(rect.y0, 41.0);
        assert_eq!(rect.width(), 44.0);
    }

    #[test]
    fn a_percent_sits_at_the_right_edge_and_narrows_the_line() {
        let mut v = view("3 files moving", Right::Pct);
        v.pct = Some(68);
        let scene = layout_capsule(&v, 1.0, &mut Fixed);
        let (line, _) = text_op(&scene, 0);
        let (pct, text) = text_op(&scene, 1);
        assert_eq!(text, "68%");
        assert_eq!(pct.x1, scene.shell.0.x1 - 16.0);
        assert_eq!(line.x1, pct.x0 - 12.0);
    }

    #[test]
    fn a_progress_bar_is_a_3px_hairline_4px_above_the_bottom() {
        let mut v = view("3 files moving", Right::Pct);
        v.pct = Some(68);
        let scene = layout_capsule(&v, 1.5, &mut Fixed);
        let shell = scene.shell.device(1.5);
        let (rect, value) = scene
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Progress { rect, value } => Some((rect.device(1.5), *value)),
                _ => None,
            })
            .unwrap();
        assert_eq!((rect.x0, rect.x1), (shell.x0 + 30.0, shell.x1 - 30.0));
        assert_eq!((rect.y0, rect.y1), (106.5, 111.0));
        assert_eq!(value, 0.68);
    }

    #[test]
    fn the_fix_button_is_28_high_with_12px_padding_icon_and_gap() {
        let scene = layout_capsule(
            &view("Public Wi-Fi blocks phones", Right::Fix),
            1.0,
            &mut Fixed,
        );
        let btn = scene
            .ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Button { rect, .. } => Some(rect.device(1.0)),
                _ => None,
            })
            .unwrap();
        let label_w = "Make Private".len() as f64 * 13.0 * 0.5;
        assert_eq!(btn.height(), 28.0);
        assert_eq!(btn.width(), 24.0 + 16.0 + 6.0 + label_w);
        assert_eq!(btn.x1, scene.shell.0.x1 - 16.0);
        assert_eq!(btn.y0, 40.0);
    }

    #[test]
    fn the_button_registers_its_action_as_a_hit_region() {
        let scene = layout_capsule(&view("x", Right::Retry), 1.0, &mut Fixed);
        let edge = scene.shell.0.x1 - 16.0;
        let hit = scene.hit(kurbo::Point::new(edge - 4.0, 54.0)).unwrap();
        assert_eq!(hit.target, HitTarget::Action(ActionId::Retry));
        let body = scene.hit(kurbo::Point::new(70.0, 54.0)).unwrap();
        assert_eq!(body.target, HitTarget::Body);
    }
}
