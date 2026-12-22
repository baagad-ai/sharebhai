use kurbo::Rect;
use sharebhai_island_model::{
    ActionId, BhaiState, ButtonVariant, ButtonView, DropView, IconName, Lead, OpeningState,
    OpeningView, PeekBody, PeekKind, PeekRole, PeekView, PickView, SetupWelcomeView, TargetTone,
    TargetView, WebSurface,
};

use crate::capsule::{Measure, bhai_height_for, into_logical, style_of};
use crate::geom::raw_reach_of;
use crate::tokens::*;
use crate::{
    A11yNode, DrawOp, HitRegion, HitTarget, Live, LogicalRect, NodeId, PanelFill, Role, Scene,
    TextStyle, TextWeight,
};

pub const PEEK_W: f64 = 460.0;
pub const TRAY_W: f64 = 900.0;
pub const SETUP_W: f64 = 580.0;
pub const SETUP_H: f64 = 470.0;
pub const PANEL_W: f64 = 1240.0;
pub const PANEL_H: f64 = 760.0;
const LEAD: f64 = 46.0;
const FACE: f64 = 40.0;
const THUMB_W: f64 = 120.0;
const THUMB_H: f64 = 80.0;
const TILE: f64 = 36.0;
const TRACK_H: f64 = 4.0;
const TEXT_SLACK: f64 = 0.1;
const HIGHLIGHT: Color = Color::rgba(4, 56, 163, 1.0);
const HIGHLIGHT_TEXT: Color = Color::rgba(255, 255, 255, 1.0);

pub fn bhai_label(state: BhaiState) -> String {
    let name = match state {
        BhaiState::Rest => "Rest",
        BhaiState::Blink => "Blink",
        BhaiState::Glance => "Glance",
        BhaiState::Listening => "Listening",
        BhaiState::Busy => "Busy",
        BhaiState::Surprised => "Surprised",
        BhaiState::Happy => "Happy",
        BhaiState::Wink => "Wink",
        BhaiState::Worried => "Worried",
        BhaiState::Sleepy => "Sleepy",
    };
    format!("Bhai, {name}")
}

fn icon_of(b: &ButtonView) -> Option<IconName> {
    b.icon
        .or((b.variant == ButtonVariant::Done).then_some(IconName::Check))
}

fn weight_of(t: TypeToken) -> TextWeight {
    match t.weight {
        0..=450 => TextWeight::Regular,
        451..=550 => TextWeight::Medium,
        _ => TextWeight::Semibold,
    }
}

pub(crate) struct Sheet<'a> {
    pub s: f64,
    pub origin: (f64, f64),
    pub width: f64,
    pub scene: Scene,
    pub measure: &'a mut dyn Measure,
    groups: Vec<usize>,
}

impl<'a> Sheet<'a> {
    pub fn begin(scale: f64, width: f64, measure: &'a mut dyn Measure) -> Sheet<'a> {
        let raw = raw_reach_of(&SHELL_DROP, scale);
        let mut scene = Scene::empty(scale);
        scene.shadow = crate::ShadowFit::Surface;
        scene.ops.push(DrawOp::Shell {
            rect: LogicalRect::new(0.0, 0.0, 0.0, 0.0),
            radius: 0.0,
        });
        Sheet {
            s: scale,
            origin: (raw.left, raw.top),
            width,
            scene,
            measure,
            groups: Vec::new(),
        }
    }

    pub fn dev(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect::new(
            self.origin.0 + x * self.s,
            self.origin.1 + y * self.s,
            self.origin.0 + (x + w) * self.s,
            self.origin.1 + (y + h) * self.s,
        )
    }

    pub fn text_style(&self, t: TypeToken, color: Color) -> TextStyle {
        style_of(t, weight_of(t), self.s, color)
    }

    pub fn width_of(&mut self, text: &str, t: TypeToken, color: Color, tracking_em: f64) -> f64 {
        let mut style = self.text_style(t, color);
        style.tracking = tracking_em * t.size * self.s;
        self.measure.width(text, None, &style) / self.s
    }

    pub fn node(
        &mut self,
        role: Role,
        name: &str,
        rect: Rect,
        action: Option<ActionId>,
        focusable: bool,
    ) -> usize {
        let id = self.scene.a11y.len() as u64 + 1;
        self.scene.a11y.push(A11yNode {
            id: NodeId(id),
            role,
            name: name.to_string(),
            rect: LogicalRect(rect),
            value: None,
            live: None,
            focusable,
            selectable: false,
            selected: false,
            action,
            children: Vec::new(),
        });
        let index = self.scene.a11y.len() - 1;
        if let Some(&parent) = self.groups.last() {
            let child = NodeId(id);
            self.scene.a11y[parent].children.push(child);
        }
        index
    }

    pub fn open_group(&mut self, index: usize) {
        self.groups.push(index);
    }

    pub fn close_group(&mut self) {
        self.groups.pop();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        text: &str,
        t: TypeToken,
        color: Color,
        lines: usize,
        tracking_em: f64,
    ) {
        let mut style = self.text_style(t, color);
        style.max_lines = lines.max(1) as u8;
        style.tracking = tracking_em * t.size * self.s;
        style.anywhere = false;
        self.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(self.dev(x, y, w + TEXT_SLACK, t.line * lines.max(1) as f64)),
            text: text.to_string(),
            em: None,
            style,
        });
    }

    pub fn flowed(
        &mut self,
        text: &str,
        t: TypeToken,
        w: f64,
        max_lines: usize,
        anywhere: bool,
    ) -> (String, usize) {
        let style = self.text_style(t, TEXT);
        let flowed = self
            .measure
            .flow(text, &style, w * self.s, max_lines, anywhere);
        (flowed.text, flowed.lines)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        text: &str,
        t: TypeToken,
        color: Color,
        max_lines: usize,
        anywhere: bool,
    ) -> f64 {
        let (shown, lines) = self.flowed(text, t, w, max_lines, anywhere);
        let mut style = self.text_style(t, color);
        style.max_lines = lines.max(2) as u8;
        style.anywhere = anywhere;
        if lines == 1 {
            style.max_lines = 1;
        }
        self.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(self.dev(x, y, w, t.line * lines as f64)),
            text: shown,
            em: None,
            style,
        });
        t.line * lines as f64
    }

    pub fn icon(&mut self, x: f64, y: f64, size: f64, name: IconName, color: Color) {
        self.scene.ops.push(DrawOp::Icon {
            rect: LogicalRect(self.dev(x, y, size, size)),
            name,
            color,
        });
    }

    pub fn bhai(&mut self, x: f64, y: f64, size: f64, state: BhaiState) -> f64 {
        let h = bhai_height_for(size);
        let rect = self.dev(x, y, size, h);
        let snapped = Rect::new(
            rect.x0.round(),
            rect.y0.round(),
            rect.x1.round(),
            rect.y1.round(),
        );
        self.scene.ops.push(DrawOp::Bhai {
            rect: LogicalRect(snapped),
            state,
        });
        h
    }

    pub fn lead_height(&self, lead: &Lead, size: f64) -> f64 {
        match lead {
            Lead::Bhai { .. } => bhai_height_for(size),
            Lead::Icon { .. } => size,
        }
    }

    pub fn lead(&mut self, lead: &Lead, x: f64, y: f64, size: f64, root: usize) -> f64 {
        match lead {
            Lead::Bhai { state } => {
                let h = self.bhai(x, y, size, *state);
                let rect = self.dev(x, y, size, h);
                let label = bhai_label(*state);
                self.open_group(root);
                self.node(Role::Image, &label, rect, None, false);
                self.close_group();
                h
            }
            Lead::Icon { name } => {
                self.scene.ops.push(DrawOp::Panel {
                    rect: LogicalRect(self.dev(x, y, size, size)),
                    radius: size / 2.0 * self.s,
                    fill: PanelFill::Raised,
                    selected: false,
                });
                let i = ICON;
                self.icon(
                    x + (size - i) / 2.0,
                    y + (size - i) / 2.0,
                    i,
                    *name,
                    ELECTRIC_TEXT,
                );
                size
            }
        }
    }

    pub fn button_colors(variant: ButtonVariant, disabled: bool) -> Color {
        if disabled {
            return DISABLED;
        }
        match variant {
            ButtonVariant::Primary => ON_ELECTRIC,
            ButtonVariant::Glass => TEXT,
            ButtonVariant::Quiet => SOFT,
            ButtonVariant::Done => OK,
        }
    }

    pub fn button_width(&mut self, b: &ButtonView) -> f64 {
        let label = self.width_of(&b.label, TYPE_LABEL, TEXT, 0.0);
        let icon = if icon_of(b).is_some() {
            ICON_SM + SPACE_1_5
        } else {
            0.0
        };
        SPACE_4 * 2.0 + icon + label
    }

    pub fn button(&mut self, b: &ButtonView, x: f64, y: f64, focused: bool, root: usize) -> f64 {
        let label_w = self.width_of(&b.label, TYPE_LABEL, TEXT, 0.0);
        let w = self.button_width(b);
        let h = H_CONTROL;
        let rect = self.dev(x, y, w, h);
        let color = Self::button_colors(b.variant, b.disabled);
        self.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(rect),
            label: b.label.clone(),
            icon: icon_of(b),
            variant: b.variant,
            disabled: b.disabled,
            focused,
            hot: false,
            pressed: false,
        });
        let mut cx = x + SPACE_4;
        if let Some(name) = icon_of(b) {
            self.icon(cx, y + (h - ICON_SM) / 2.0, ICON_SM, name, color);
            cx += ICON_SM + SPACE_1_5;
        }
        let mid = y + h / 2.0;
        let lh = TYPE_LABEL.line;
        let style = self.text_style(TYPE_LABEL, color);
        self.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(self.dev(cx, mid - lh / 2.0, label_w, lh)),
            text: b.label.clone(),
            em: None,
            style,
        });
        if !b.disabled {
            self.scene.hits.push(HitRegion {
                rect: LogicalRect(rect),
                target: HitTarget::Action(b.action.clone()),
            });
        }
        self.open_group(root);
        self.node(
            Role::Button,
            &b.label,
            rect,
            (!b.disabled).then(|| b.action.clone()),
            !b.disabled,
        );
        self.close_group();
        w
    }

    pub fn actions(&mut self, actions: &[ButtonView], right: f64, y: f64, root: usize) -> f64 {
        let widths: Vec<f64> = actions.iter().map(|b| self.button_width(b)).collect();
        let total: f64 =
            widths.iter().sum::<f64>() + SPACE_2 * actions.len().saturating_sub(1) as f64;
        let mut x = right - total;
        let first_enabled = actions.iter().position(|b| !b.disabled);
        for (i, b) in actions.iter().enumerate() {
            let focus = first_enabled == Some(i) && b.action == ActionId::Deny;
            self.button(b, x, y, focus, root);
            if focus {
                self.scene.focus = self.scene.a11y.last().map(|n| n.id);
            }
            x += widths[i] + SPACE_2;
        }
        H_CONTROL
    }

    pub fn finish(mut self, height: f64, radius: f64, root: usize) -> Scene {
        let shell = self.dev(0.0, 0.0, self.width, height);
        let reach = crate::geom::reach_of(&SHELL_DROP, self.s);
        self.scene.ops[0] = DrawOp::Shell {
            rect: LogicalRect(shell),
            radius: radius * self.s,
        };
        self.scene.shell = LogicalRect(shell);
        self.scene.reach = reach;
        self.scene.hits.insert(
            0,
            HitRegion {
                rect: LogicalRect(shell),
                target: HitTarget::Body,
            },
        );
        self.scene.a11y[root].rect = LogicalRect(shell);
        into_logical(self.scene)
    }
}

pub(crate) fn root_nodes(sheet: &mut Sheet, role: Role, name: &str) -> usize {
    let region = sheet.node(Role::Region, "sharebhai", Rect::ZERO, None, false);
    sheet.open_group(region);
    let surface = sheet.node(role, name, Rect::ZERO, None, false);
    sheet.close_group();
    let _ = region;
    surface
}

pub(crate) fn layout_peek(view: &PeekView, scale: f64, measure: &mut dyn Measure) -> Scene {
    let mut sh = Sheet::begin(scale, PEEK_W, measure);
    let (role, name) = match view.role {
        PeekRole::AlertDialog => (Role::AlertDialog, view.label.clone().unwrap_or_default()),
        PeekRole::Status => (Role::Status, view.label.clone().unwrap_or_default()),
    };
    let root = root_nodes(&mut sh, role, &name);
    if view.role == PeekRole::Status {
        sh.scene.a11y[root].live = Some(Live::Polite);
    }
    let inner = PEEK_W - SPACE_4 * 2.0;
    let who_x = SPACE_4 + LEAD + SPACE_3;
    let who_w = inner - LEAD - SPACE_3;
    let body_x = SPACE_4 + LEAD + SPACE_3;
    let body_w = inner - LEAD - SPACE_3;
    let top = SPACE_4;

    let lead_h = sh.lead_height(&view.lead, LEAD);
    sh.lead(&view.lead, SPACE_4, top, LEAD, root);

    sh.text(who_x, top, who_w, &view.title, TYPE_HEADING, TEXT, 1, 0.0);
    sh.open_group(root);
    sh.node(
        Role::Label,
        &view.title,
        sh.dev(who_x, top, who_w, TYPE_HEADING.line),
        None,
        false,
    );
    sh.close_group();
    let mut who_h = TYPE_HEADING.line;
    if let Some(sub) = &view.sub {
        let y = top + who_h + SPACE_0_5;
        let code = match &view.body {
            PeekBody::Code { code } => Some(code.as_str()),
            _ => None,
        };
        let h = match code.and_then(|c| sub.find(c).map(|at| (c, at))) {
            Some((c, at)) => {
                let head = &sub[..at];
                let tail = &sub[at + c.len()..];
                let hw = sh.width_of(head, TYPE_SMALL, SOFT, 0.0);
                let cw = sh.width_of(c, TYPE_MONO, TEXT, 0.0);
                let tw = sh.width_of(tail, TYPE_SMALL, SOFT, 0.0);
                let line = TYPE_MONO.line;
                sh.text(
                    who_x,
                    y + (line - TYPE_SMALL.line) / 2.0,
                    hw,
                    head,
                    TYPE_SMALL,
                    SOFT,
                    1,
                    0.0,
                );
                sh.text(who_x + hw, y, cw, c, TYPE_MONO, TEXT, 1, 0.0);
                sh.text(
                    who_x + hw + cw,
                    y + (line - TYPE_SMALL.line) / 2.0,
                    tw,
                    tail,
                    TYPE_SMALL,
                    SOFT,
                    1,
                    0.0,
                );
                line
            }
            None => sh.paragraph(who_x, y, who_w, sub, TYPE_SMALL, SOFT, 2, true),
        };
        sh.open_group(root);
        sh.node(Role::Label, sub, sh.dev(who_x, y, who_w, h), None, false);
        sh.close_group();
        who_h += SPACE_0_5 + h;
    }
    let mut y = top + lead_h.max(who_h);

    match &view.body {
        PeekBody::None | PeekBody::Code { .. } => {}
        PeekBody::Text { text } => {
            y += SPACE_3;
            let text_w = body_w - SPACE_3 * 2.0;
            let (shown, lines) = sh.flowed(text, TYPE_BODY, text_w, 3, true);
            let h = SPACE_3 * 2.0 + TYPE_BODY.line * lines as f64;
            let rect = sh.dev(body_x, y, body_w, h);
            sh.scene.ops.push(DrawOp::Panel {
                rect: LogicalRect(rect),
                radius: R_MD * scale,
                fill: PanelFill::Card,
                selected: view.kind == PeekKind::Blocked,
            });
            let blocked = view.kind == PeekKind::Blocked;
            let mut style = sh.text_style(TYPE_BODY, if blocked { HIGHLIGHT_TEXT } else { TEXT });
            style.max_lines = lines.max(1) as u8;
            style.anywhere = true;
            if lines == 1 {
                style.max_lines = 1;
            }
            if blocked {
                let line_w = if lines == 1 {
                    sh.width_of(&shown, TYPE_BODY, TEXT, 0.0)
                } else {
                    text_w
                };
                sh.scene.ops.push(DrawOp::Highlight {
                    rect: LogicalRect(sh.dev(
                        body_x + SPACE_3,
                        y + SPACE_3,
                        line_w,
                        TYPE_BODY.line * lines as f64,
                    )),
                    color: HIGHLIGHT,
                });
            }
            sh.scene.ops.push(DrawOp::Text {
                rect: LogicalRect(sh.dev(
                    body_x + SPACE_3,
                    y + SPACE_3,
                    text_w,
                    TYPE_BODY.line * lines as f64,
                )),
                text: shown,
                em: None,
                style,
            });
            sh.open_group(root);
            let at = sh.node(Role::Label, text, rect, None, false);
            sh.scene.a11y[at].selectable = true;
            sh.scene.a11y[at].selected = blocked;
            sh.close_group();
            y += h;
        }
        PeekBody::Link { host, rest } => {
            y += SPACE_3;
            let text_w = body_w - SPACE_3 * 2.0;
            let mut h = SPACE_3 * 2.0 + TYPE_LABEL.line;
            if !rest.is_empty() {
                h += TYPE_SMALL.line;
            }
            let rect = sh.dev(body_x, y, body_w, h);
            sh.scene.ops.push(DrawOp::Panel {
                rect: LogicalRect(rect),
                radius: R_MD * scale,
                fill: PanelFill::Card,
                selected: false,
            });
            sh.text(
                body_x + SPACE_3,
                y + SPACE_3,
                text_w,
                host,
                TYPE_LABEL,
                TEXT,
                1,
                0.0,
            );
            if !rest.is_empty() {
                sh.text(
                    body_x + SPACE_3,
                    y + SPACE_3 + TYPE_LABEL.line,
                    text_w,
                    rest,
                    TYPE_SMALL,
                    ELECTRIC_TEXT,
                    1,
                    0.0,
                );
            }
            sh.open_group(root);
            sh.node(Role::Label, &format!("{host}{rest}"), rect, None, false);
            sh.close_group();
            y += h;
        }
        PeekBody::Thumb { item_id } => {
            y += SPACE_3;
            let rect = sh.dev(body_x, y, THUMB_W, THUMB_H);
            sh.scene.ops.push(DrawOp::Thumb {
                rect: LogicalRect(rect),
                item_id: *item_id,
            });
            y += THUMB_H;
        }
        PeekBody::Progress { value, label } => {
            y += SPACE_3;
            let rect = sh.dev(body_x, y, body_w, TRACK_H);
            sh.scene.ops.push(DrawOp::Progress {
                rect: LogicalRect(rect),
                value: value / 100.0,
            });
            sh.open_group(root);
            let at = sh.node(Role::ProgressIndicator, label, rect, None, false);
            sh.scene.a11y[at].value = Some(*value as f64);
            sh.close_group();
            y += TRACK_H;
        }
    }

    for line in &view.errors {
        y += SPACE_2;
        let text_w = body_w - ICON_SM - SPACE_2;
        let (shown, lines) = sh.flowed(line, TYPE_SMALL, text_w, 8, true);
        sh.icon(body_x, y, ICON_SM, IconName::Alert, BAD);
        let h = TYPE_SMALL.line * lines as f64;
        let mut style = sh.text_style(TYPE_SMALL, BAD);
        style.max_lines = lines.max(1) as u8;
        style.anywhere = true;
        sh.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(sh.dev(body_x + ICON_SM + SPACE_2, y, text_w, h)),
            text: shown,
            em: None,
            style,
        });
        let rect = sh.dev(body_x, y, body_w, h.max(ICON_SM));
        sh.open_group(root);
        let at = sh.node(Role::Alert, line, rect, None, false);
        sh.scene.a11y[at].live = Some(Live::Assertive);
        sh.close_group();
        y += h.max(ICON_SM);
    }

    if !view.actions.is_empty() {
        y += SPACE_3;
        let h = sh.actions(&view.actions, PEEK_W - SPACE_4, y, root);
        y += h;
    }
    sh.finish(y + SPACE_4, R_XL, root)
}

fn target_tile(sh: &mut Sheet, t: &TargetView, x: f64, y: f64) {
    sh.scene.ops.push(DrawOp::Panel {
        rect: LogicalRect(sh.dev(x, y, TILE, TILE)),
        radius: R_SM * sh.s,
        fill: PanelFill::Raised,
        selected: false,
    });
    let color = if t.tone == TargetTone::Away {
        FAINT
    } else {
        ELECTRIC_TEXT
    };
    sh.icon(
        x + (TILE - ICON) / 2.0,
        y + (TILE - ICON) / 2.0,
        ICON,
        t.icon,
        color,
    );
}

fn target_row(
    sh: &mut Sheet,
    targets: &[TargetView],
    hot: Option<&str>,
    y: f64,
    root: usize,
    option: bool,
) -> f64 {
    let inner = TRAY_W - SPACE_4 * 2.0;
    let n = targets.len().max(1) as f64;
    let col_w = (inner - SPACE_3 * (n - 1.0)) / n;
    let text_w = col_w - SPACE_4 * 2.0;
    let mut heights = Vec::new();
    let mut texts = Vec::new();
    for t in targets {
        let (title, tl) = sh.flowed(&t.title, TYPE_HEADING, text_w, 8, false);
        let (sub, sl) = sh.flowed(&t.sub, TYPE_SMALL, text_w, 8, false);
        let copy_h = TYPE_HEADING.line * tl as f64 + TYPE_SMALL.line * sl as f64;
        let content = SPACE_4 * 2.0 + TILE + SPACE_2 + SPACE_1 + copy_h;
        heights.push(content);
        texts.push((title, tl, sub, sl));
    }
    let min = SPACE_12 * 2.0 + SPACE_4;
    let h = heights.iter().cloned().fold(min, f64::max);
    for (i, t) in targets.iter().enumerate() {
        let x = SPACE_4 + i as f64 * (col_w + SPACE_3);
        let is_hot = hot == Some(t.id.as_str());
        let rect = sh.dev(x, y, col_w, h);
        sh.scene.ops.push(DrawOp::Target {
            rect: LogicalRect(rect),
            title: t.title.clone(),
            sub: t.sub.clone(),
            icon: t.icon,
            tone: t.tone,
            hot: is_hot,
            focused: option,
        });
        target_tile(sh, t, x + SPACE_4, y + SPACE_4);
        let (title, tl, sub, sl) = &texts[i];
        let title_color = if t.tone == TargetTone::Away {
            SOFT
        } else {
            TEXT
        };
        let cy = y + SPACE_4 + TILE + SPACE_2 + SPACE_1;
        let mut ts = sh.text_style(TYPE_HEADING, title_color);
        ts.max_lines = (*tl).max(1) as u8;
        if *tl == 1 {
            ts.max_lines = 1;
        }
        sh.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(sh.dev(x + SPACE_4, cy, text_w, TYPE_HEADING.line * *tl as f64)),
            text: title.clone(),
            em: None,
            style: ts,
        });
        let sy = cy + TYPE_HEADING.line * *tl as f64;
        let mut ss = sh.text_style(TYPE_SMALL, SOFT);
        ss.max_lines = (*sl).max(1) as u8;
        sh.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(sh.dev(x + SPACE_4, sy, text_w, TYPE_SMALL.line * *sl as f64)),
            text: sub.clone(),
            em: None,
            style: ss,
        });
        sh.scene.hits.push(HitRegion {
            rect: LogicalRect(rect),
            target: HitTarget::Target(t.id.clone()),
        });
        sh.open_group(root);
        let role = if option {
            Role::ListBoxOption
        } else {
            Role::Label
        };
        let at = sh.node(role, &format!("{}, {}", t.title, t.sub), rect, None, option);
        if option && is_hot {
            sh.scene.a11y[at].value = Some(1.0);
        }
        sh.close_group();
    }
    h
}

fn face_lead(sh: &mut Sheet, face: Option<BhaiState>, x: f64, cy: f64, root: usize) -> f64 {
    match face {
        Some(state) => {
            let h = bhai_height_for(FACE);
            let y = cy - h / 2.0;
            sh.bhai(x, y, FACE, state);
            let rect = sh.dev(x, y, FACE, h);
            sh.open_group(root);
            sh.node(
                Role::Image,
                &crate::surfaces::bhai_label(state),
                rect,
                None,
                false,
            );
            sh.close_group();
            FACE + SPACE_3
        }
        None => 0.0,
    }
}

pub(crate) fn layout_drop(view: &DropView, scale: f64, measure: &mut dyn Measure) -> Scene {
    let mut sh = Sheet::begin(scale, TRAY_W, measure);
    let root = root_nodes(&mut sh, Role::Region, "Drop files to send");
    let head_h = SPACE_10;
    let cy = SPACE_4 + head_h / 2.0;
    let mut x = SPACE_4;
    x += face_lead(&mut sh, view.face, x, cy, root);
    let title_w = sh.width_of(&view.title, TYPE_TITLE, TEXT, TRACK_TITLE);
    let lh = TYPE_TITLE.line;
    sh.text(
        x,
        cy - lh / 2.0,
        title_w,
        &view.title,
        TYPE_TITLE,
        TEXT,
        1,
        TRACK_TITLE,
    );
    sh.open_group(root);
    sh.node(
        Role::Label,
        &view.title,
        sh.dev(x, cy - lh / 2.0, title_w, lh),
        None,
        false,
    );
    sh.close_group();
    x += title_w + SPACE_3;
    if let Some(chip) = &view.chip {
        let name_w = sh.width_of(&chip.name, TYPE_LABEL, TEXT, 0.0);
        let more = if chip.more > 0 {
            let label = format!("+{}", chip.more);
            let w = sh.width_of(&label, TYPE_LABEL, SOFT, 0.0);
            Some((label, w))
        } else {
            None
        };
        let mut w = SPACE_3 + ICON_SM + SPACE_2 + name_w + SPACE_2;
        if let Some((_, mw)) = &more {
            w += SPACE_2 + SPACE_3 * 2.0 + mw;
        }
        let top = cy - H_COMPACT / 2.0;
        sh.scene.ops.push(DrawOp::Panel {
            rect: LogicalRect(sh.dev(x, top, w, H_COMPACT)),
            radius: R_SM * scale,
            fill: PanelFill::Card,
            selected: false,
        });
        sh.icon(
            x + SPACE_3,
            cy - ICON_SM / 2.0,
            ICON_SM,
            IconName::File,
            TEXT,
        );
        let nx = x + SPACE_3 + ICON_SM + SPACE_2;
        let ll = TYPE_LABEL.line;
        sh.text(
            nx,
            cy - ll / 2.0,
            name_w,
            &chip.name,
            TYPE_LABEL,
            TEXT,
            1,
            0.0,
        );
        if let Some((label, mw)) = more {
            let cx = nx + name_w + SPACE_2;
            let ch = H_COMPACT - SPACE_0_5;
            let cw = SPACE_3 * 2.0 + mw;
            sh.scene.ops.push(DrawOp::Chip {
                rect: LogicalRect(sh.dev(cx, cy - ch / 2.0, cw, ch)),
                label: label.clone(),
            });
            sh.text(
                cx + SPACE_3,
                cy - ll / 2.0,
                mw,
                &label,
                TYPE_LABEL,
                SOFT,
                1,
                0.0,
            );
        }
        sh.open_group(root);
        sh.node(
            Role::Label,
            &chip.name,
            sh.dev(x, top, w, H_COMPACT),
            None,
            false,
        );
        sh.close_group();
    }
    let hint_w = sh.width_of(&view.hint, TYPE_SMALL, FAINT, 0.0);
    let sl = TYPE_SMALL.line;
    sh.text(
        TRAY_W - SPACE_4 - hint_w,
        cy - sl / 2.0,
        hint_w,
        &view.hint,
        TYPE_SMALL,
        FAINT,
        1,
        0.0,
    );
    sh.open_group(root);
    sh.node(
        Role::Label,
        &view.hint,
        sh.dev(TRAY_W - SPACE_4 - hint_w, cy - sl / 2.0, hint_w, sl),
        None,
        false,
    );
    sh.close_group();
    let y = SPACE_4 + head_h + SPACE_3;
    let h = target_row(&mut sh, &view.targets, view.hot.as_deref(), y, root, false);
    sh.finish(y + h + SPACE_4, R_XL + SPACE_1, root)
}

pub(crate) fn layout_pick(view: &PickView, scale: f64, measure: &mut dyn Measure) -> Scene {
    let mut sh = Sheet::begin(scale, TRAY_W, measure);
    let root = root_nodes(&mut sh, Role::Dialog, &view.heading);
    let who_h = TYPE_TITLE.line + view.skipped.as_ref().map_or(0.0, |_| TYPE_SMALL.line);
    let head_h = SPACE_10.max(who_h).max(H_CONTROL);
    let cy = SPACE_4 + head_h / 2.0;
    let mut x = SPACE_4;
    x += face_lead(&mut sh, view.face, x, cy, root);
    let cancel_w = sh.button_width(&view.cancel);
    let who_w = TRAY_W - SPACE_4 - x - cancel_w - SPACE_3;
    let who_top = cy - who_h / 2.0;
    sh.text(
        x,
        who_top,
        who_w,
        &view.shown_heading,
        TYPE_TITLE,
        TEXT,
        1,
        TRACK_TITLE,
    );
    sh.open_group(root);
    sh.node(
        Role::Label,
        &view.heading,
        sh.dev(x, who_top, who_w, TYPE_TITLE.line),
        None,
        false,
    );
    sh.close_group();
    if let Some(skipped) = &view.skipped {
        sh.text(
            x,
            who_top + TYPE_TITLE.line,
            who_w,
            skipped,
            TYPE_SMALL,
            FAINT,
            1,
            0.0,
        );
        sh.open_group(root);
        sh.node(
            Role::Label,
            skipped,
            sh.dev(x, who_top + TYPE_TITLE.line, who_w, TYPE_SMALL.line),
            None,
            false,
        );
        sh.close_group();
    }
    sh.button(
        &view.cancel,
        TRAY_W - SPACE_4 - cancel_w,
        cy - H_CONTROL / 2.0,
        false,
        root,
    );
    let mut y = SPACE_4 + head_h + SPACE_3;
    sh.open_group(root);
    let list = sh.node(Role::ListBox, &view.heading, Rect::ZERO, None, false);
    sh.close_group();
    let h = {
        sh.open_group(list);
        let h = target_row(&mut sh, &view.targets, view.hot.as_deref(), y, list, true);
        sh.close_group();
        h
    };
    let list_rect = sh.dev(SPACE_4, y, TRAY_W - SPACE_4 * 2.0, h);
    sh.scene.a11y[list].rect = LogicalRect(list_rect);
    if view.busy {
        sh.scene.a11y[list].value = None;
    }
    y += h;
    for line in &view.errors {
        y += SPACE_3;
        let text_w = TRAY_W - SPACE_4 * 2.0 - ICON_SM - SPACE_2;
        sh.icon(SPACE_4, y, ICON_SM, IconName::Alert, BAD);
        sh.text(
            SPACE_4 + ICON_SM + SPACE_2,
            y,
            text_w,
            line,
            TYPE_SMALL,
            BAD,
            1,
            0.0,
        );
        let rect = sh.dev(SPACE_4, y, TRAY_W - SPACE_4 * 2.0, TYPE_SMALL.line);
        sh.open_group(root);
        let at = sh.node(Role::Alert, line, rect, None, false);
        sh.scene.a11y[at].live = Some(Live::Assertive);
        sh.close_group();
        y += TYPE_SMALL.line.max(ICON_SM);
    }
    y += SPACE_3;
    sh.text(
        SPACE_4,
        y,
        TRAY_W - SPACE_4 * 2.0,
        &view.hint,
        TYPE_SMALL,
        FAINT,
        1,
        0.0,
    );
    y += TYPE_SMALL.line;
    sh.finish(y + SPACE_4, R_XL + SPACE_1, root)
}

fn opening_box(surface: WebSurface) -> (f64, f64) {
    match surface {
        WebSurface::Panel | WebSurface::Look { .. } => (PANEL_W, PANEL_H),
        WebSurface::AddPhone | WebSurface::Setup | WebSurface::Tour => (SETUP_W, SETUP_H),
    }
}

pub(crate) fn layout_opening(view: &OpeningView, scale: f64, measure: &mut dyn Measure) -> Scene {
    let (w, h) = opening_box(view.surface);
    let mut sh = Sheet::begin(scale, w, measure);
    let root = root_nodes(&mut sh, Role::Status, &view.text);
    sh.scene.a11y[root].live = Some(Live::Polite);
    let face = view.face.unwrap_or(match view.state {
        OpeningState::Opening => BhaiState::Busy,
        OpeningState::Failed | OpeningState::RuntimeMissing => BhaiState::Worried,
    });
    let face_w = 64.0;
    let face_h = bhai_height_for(face_w);
    let text_w = (w - SPACE_8 * 2.0).min(440.0);
    let (shown, lines) = sh.flowed(&view.text, TYPE_BODY_LG, text_w, 4, false);
    let text_h = TYPE_BODY_LG.line * lines as f64;
    let retry_w = view.retry.as_ref().map(|b| sh.button_width(b));
    let retry_h = retry_w.map_or(0.0, |_| SPACE_4 + H_CONTROL);
    let stack = face_h + SPACE_4 + text_h + retry_h;
    let top = (h - stack) / 2.0;
    sh.bhai((w - face_w) / 2.0, top, face_w, face);
    sh.open_group(root);
    sh.node(
        Role::Image,
        &bhai_label(face),
        sh.dev((w - face_w) / 2.0, top, face_w, face_h),
        None,
        false,
    );
    sh.close_group();
    let ty = top + face_h + SPACE_4;
    let mut style = sh.text_style(TYPE_BODY_LG, TEXT);
    style.max_lines = lines.max(1) as u8;
    if lines == 1 {
        style.max_lines = 1;
    }
    let mid = (w - text_w) / 2.0;
    sh.scene.ops.push(DrawOp::Text {
        rect: LogicalRect(sh.dev(mid, ty, text_w, text_h)),
        text: shown,
        em: None,
        style,
    });
    if let (Some(b), Some(bw)) = (&view.retry, retry_w) {
        sh.button(b, (w - bw) / 2.0, ty + text_h + SPACE_4, false, root);
    }
    sh.finish(h, R_XL + SPACE_1_5, root)
}

pub(crate) fn layout_setup_welcome(
    view: &SetupWelcomeView,
    scale: f64,
    measure: &mut dyn Measure,
) -> Scene {
    let mut sh = Sheet::begin(scale, SETUP_W, measure);
    let root = root_nodes(&mut sh, Role::Group, &view.title);
    let pad = SPACE_8 + SPACE_1;
    let inner = SETUP_W - pad * 2.0;
    let mut y = pad;
    let dot = SPACE_2;
    for i in 0..view.steps {
        let on = i + 1 == view.step;
        let x = pad + i as f64 * (dot + SPACE_2);
        sh.scene.ops.push(DrawOp::Panel {
            rect: LogicalRect(sh.dev(x, y, dot, dot)),
            radius: dot / 2.0 * scale,
            fill: if on {
                PanelFill::Wash
            } else {
                PanelFill::Raised
            },
            selected: false,
        });
    }
    sh.open_group(root);
    sh.node(
        Role::Label,
        &format!("Step {} of {}", view.step, view.steps),
        sh.dev(pad, y, view.steps as f64 * (dot + SPACE_2), dot),
        None,
        false,
    );
    sh.close_group();
    y += dot + SPACE_6;
    let (title, tl) = sh.flowed(&view.title, TYPE_DISPLAY, inner, 2, false);
    sh.text(pad, y, inner, &title, TYPE_DISPLAY, TEXT, tl, TRACK_DISPLAY);
    sh.open_group(root);
    sh.node(
        Role::Heading,
        &view.title,
        sh.dev(pad, y, inner, TYPE_DISPLAY.line * tl as f64),
        None,
        false,
    );
    sh.close_group();
    y += TYPE_DISPLAY.line * tl as f64 + SPACE_4;
    for lead in &view.leads {
        let h = sh.paragraph(pad, y, inner.min(440.0), lead, TYPE_BODY_LG, TEXT, 4, false);
        sh.open_group(root);
        sh.node(
            Role::Label,
            lead,
            sh.dev(pad, y, inner.min(440.0), h),
            None,
            false,
        );
        sh.close_group();
        y += h + SPACE_3;
    }
    let demo_h = H_LARGE;
    sh.scene.ops.push(DrawOp::Panel {
        rect: LogicalRect(sh.dev(pad, y, inner, demo_h)),
        radius: demo_h / 2.0 * scale,
        fill: PanelFill::Card,
        selected: false,
    });
    let bh = bhai_height_for(32.0);
    sh.bhai(
        pad + SPACE_2,
        y + (demo_h - bh) / 2.0,
        32.0,
        BhaiState::Happy,
    );
    let tx = pad + SPACE_2 + 32.0 + SPACE_3;
    let lw = sh.width_of(&view.demo_line, TYPE_BODY, TEXT, 0.0);
    sh.text(
        tx,
        y + (demo_h - TYPE_BODY.line) / 2.0,
        lw,
        &view.demo_line,
        TYPE_BODY,
        TEXT,
        1,
        0.0,
    );
    let ew = sh.width_of(&view.demo_em, TYPE_BODY, SOFT, 0.0);
    sh.text(
        tx + lw + SPACE_1_5,
        y + (demo_h - TYPE_BODY.line) / 2.0,
        ew,
        &view.demo_em,
        TYPE_BODY,
        SOFT,
        1,
        0.0,
    );
    y += demo_h + SPACE_4;
    let change_w = sh.button_width(&view.change_folder);
    let folder_w = inner - change_w - SPACE_3;
    sh.text(
        pad,
        y + (H_CONTROL - TYPE_SMALL.line) / 2.0,
        folder_w,
        &view.folder,
        TYPE_SMALL,
        FAINT,
        1,
        0.0,
    );
    sh.open_group(root);
    sh.node(
        Role::Label,
        &view.folder,
        sh.dev(
            pad,
            y + (H_CONTROL - TYPE_SMALL.line) / 2.0,
            folder_w,
            TYPE_SMALL.line,
        ),
        None,
        false,
    );
    sh.close_group();
    sh.button(
        &view.change_folder,
        SETUP_W - pad - change_w,
        y,
        false,
        root,
    );
    let start_w = sh.button_width(&view.start);
    let start_y = SETUP_H - pad - H_CONTROL;
    sh.button(&view.start, SETUP_W - pad - start_w, start_y, true, root);
    sh.finish(SETUP_H, R_XL + SPACE_1_5, root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Glass};
    use sharebhai_island_model::{Surface, TargetTone};

    fn btn(
        action: ActionId,
        label: &str,
        icon: Option<IconName>,
        variant: ButtonVariant,
    ) -> ButtonView {
        ButtonView {
            action,
            label: label.into(),
            icon,
            variant,
            disabled: false,
        }
    }

    fn peek(
        kind: PeekKind,
        title: &str,
        sub: Option<&str>,
        body: PeekBody,
        actions: Vec<ButtonView>,
    ) -> PeekView {
        PeekView {
            kind,
            role: PeekRole::Status,
            label: None,
            lead: Lead::Bhai {
                state: BhaiState::Glance,
            },
            title: title.into(),
            full_title: None,
            sub: sub.map(str::to_string),
            body,
            errors: vec![],
            actions,
            held: false,
        }
    }

    fn height(surface: Surface) -> f64 {
        let mut glass = Glass::new(Appearance::default()).unwrap();
        glass.layout(&surface, 1.0).shell.height()
    }

    #[test]
    fn a_text_peek_is_460_wide_and_172_tall_like_the_web() {
        let view = peek(
            PeekKind::Item,
            "Text from Pixel 8",
            Some("On your clipboard too"),
            PeekBody::Text {
                text: "Meet at the east gate at 6. Gate code 4471.".into(),
            },
            vec![btn(
                ActionId::Copy,
                "Copy",
                Some(IconName::Copy),
                ButtonVariant::Primary,
            )],
        );
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&Surface::Peek(view), 1.0);
        assert_eq!(scene.shell.width(), 460.0);
        assert_eq!(scene.shell.height(), 172.0);
    }

    #[test]
    fn a_title_only_peek_is_58_point_8_tall() {
        let view = peek(
            PeekKind::Folder,
            "Folders are skipped. Only files can be sent.",
            None,
            PeekBody::None,
            vec![],
        );
        assert!((height(Surface::Peek(view)) - 58.8).abs() < 0.01);
    }

    #[test]
    fn a_missed_peek_with_a_sub_line_is_72_tall() {
        let view = peek(
            PeekKind::Missed,
            "Drop onto a device or Keep on shelf",
            Some("The file was let go outside the targets."),
            PeekBody::None,
            vec![],
        );
        assert_eq!(height(Surface::Peek(view)), 72.0);
    }

    #[test]
    fn the_pairing_peek_lists_deny_before_allow_and_both_are_hit_regions() {
        let mut view = peek(
            PeekKind::Pair,
            "Pixel 8 wants to connect",
            Some("Code 4719. Check it matches the phone."),
            PeekBody::Code {
                code: "4719".into(),
            },
            vec![
                btn(ActionId::Deny, "Deny", None, ButtonVariant::Glass),
                btn(
                    ActionId::Allow,
                    "Allow",
                    Some(IconName::Check),
                    ButtonVariant::Primary,
                ),
            ],
        );
        view.role = PeekRole::AlertDialog;
        view.label = Some("A device wants to connect".into());
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&Surface::Peek(view), 1.0);
        let actions: Vec<_> = scene
            .hits
            .iter()
            .filter_map(|h| match &h.target {
                HitTarget::Action(a) => Some(a.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(actions, vec![ActionId::Deny, ActionId::Allow]);
        let buttons: Vec<_> = scene
            .a11y
            .iter()
            .filter(|n| n.role == Role::Button)
            .map(|n| n.name.as_str())
            .collect();
        assert_eq!(buttons, vec!["Deny", "Allow"]);
        let dialog = scene
            .a11y
            .iter()
            .find(|n| n.role == Role::AlertDialog)
            .unwrap();
        assert_eq!(dialog.name, "A device wants to connect");
        assert!(scene.hit(kurbo::Point::new(300.0, 300.0)).is_none());
    }

    #[test]
    fn every_button_and_target_is_at_least_24_points() {
        let targets = vec![
            TargetView {
                id: "d1".into(),
                title: "Pixel 8".into(),
                sub: "Ready".into(),
                icon: IconName::Phone,
                tone: TargetTone::Default,
            },
            TargetView {
                id: "shelf".into(),
                title: "Keep on shelf".into(),
                sub: "Choose later".into(),
                icon: IconName::Shelf,
                tone: TargetTone::Default,
            },
        ];
        let view = PickView {
            face: Some(BhaiState::Glance),
            heading: "Send report.pdf to".into(),
            shown_heading: "Send report.pdf to".into(),
            skipped: None,
            cancel: btn(
                ActionId::CancelPick,
                "Cancel \u{b7} Esc",
                None,
                ButtonVariant::Quiet,
            ),
            targets,
            hot: Some("d1".into()),
            busy: false,
            errors: vec![],
            hint: "Arrow keys move \u{b7} Enter sends".into(),
        };
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&Surface::Pick(view), 1.0);
        let small: Vec<_> = scene
            .hits
            .iter()
            .filter(|h| h.target != HitTarget::Body)
            .filter(|h| h.rect.width() < 24.0 || h.rect.height() < 24.0)
            .collect();
        assert!(small.is_empty(), "{small:?}");
        assert_eq!(
            scene
                .hits
                .iter()
                .filter(|h| matches!(h.target, HitTarget::Target(_)))
                .count(),
            2
        );
        let options = scene
            .a11y
            .iter()
            .filter(|n| n.role == Role::ListBoxOption)
            .count();
        assert_eq!(options, 2);
    }

    #[test]
    fn the_shell_shape_of_a_peek_is_its_size_and_corner() {
        let view = peek(
            PeekKind::Folder,
            "Folders are skipped.",
            None,
            PeekBody::None,
            vec![],
        );
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let shape = glass.shell_shape(&Surface::Peek(view));
        assert_eq!(shape.width, 460.0);
        assert_eq!(shape.radius, 28.0);
    }

    #[test]
    fn a_done_button_carries_a_check_mark_like_the_web() {
        let done = btn(ActionId::Copy, "Copied", None, ButtonVariant::Done);
        let plain = btn(ActionId::Copy, "Copied", None, ButtonVariant::Glass);
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let wide = glass.layout(
            &Surface::Peek(peek(
                PeekKind::Copied,
                "t",
                None,
                PeekBody::None,
                vec![done],
            )),
            1.0,
        );
        let narrow = glass.layout(
            &Surface::Peek(peek(
                PeekKind::Copied,
                "t",
                None,
                PeekBody::None,
                vec![plain],
            )),
            1.0,
        );
        let width = |s: &crate::Scene| {
            s.hits
                .iter()
                .find(|h| matches!(h.target, HitTarget::Action(_)))
                .unwrap()
                .rect
                .width()
        };
        assert_eq!(width(&wide) - width(&narrow), 22.0);
        assert!(wide.ops.iter().any(|op| matches!(
            op,
            DrawOp::Icon {
                name: IconName::Check,
                ..
            }
        )));
    }

    #[test]
    fn a_blocked_peek_selects_its_body_text_and_says_so() {
        let body = PeekBody::Text {
            text: "Meet at the east gate.".into(),
        };
        let blocked = peek(
            PeekKind::Blocked,
            "Text from Pixel 8",
            None,
            body.clone(),
            vec![],
        );
        let item = peek(PeekKind::Item, "Text from Pixel 8", None, body, vec![]);
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let blocked = glass.layout(&Surface::Peek(blocked), 1.0);
        let item = glass.layout(&Surface::Peek(item), 1.0);
        assert!(
            blocked
                .ops
                .iter()
                .any(|op| matches!(op, DrawOp::Highlight { .. }))
        );
        assert!(
            !item
                .ops
                .iter()
                .any(|op| matches!(op, DrawOp::Highlight { .. }))
        );
        let node = |s: &crate::Scene| {
            s.a11y
                .iter()
                .find(|n| n.name == "Meet at the east gate.")
                .unwrap()
                .clone()
        };
        assert!(node(&blocked).selectable && node(&blocked).selected);
        assert!(node(&item).selectable && !node(&item).selected);
    }

    #[test]
    fn the_pairing_peek_starts_with_focus_on_deny() {
        let view = peek(
            PeekKind::Pair,
            "Pixel 8 wants to connect",
            Some("Code 4719. Check it matches the phone."),
            PeekBody::Code {
                code: "4719".into(),
            },
            vec![
                btn(ActionId::Deny, "Deny", None, ButtonVariant::Glass),
                btn(
                    ActionId::Allow,
                    "Allow",
                    Some(IconName::Check),
                    ButtonVariant::Primary,
                ),
            ],
        );
        let mut glass = Glass::new(Appearance::default()).unwrap();
        let scene = glass.layout(&Surface::Peek(view), 1.0);
        let deny = scene.a11y.iter().find(|n| n.name == "Deny").unwrap();
        assert_eq!(scene.focus, Some(deny.id));
        let focused = scene
            .ops
            .iter()
            .filter(|op| matches!(op, DrawOp::Button { focused: true, .. }))
            .count();
        assert_eq!(focused, 1);
    }
}
