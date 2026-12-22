use std::collections::HashMap;
use std::ops::Range;

use kurbo::{Rect, Vec2};
use sharebhai_island_model::{
    BhaiState, ButtonVariant, CardAction, CardView, DeviceLineView, EmptyAction, EmptyView,
    FilterChipView, IconName, PUBLIC_ASKS, PUBLIC_BODY, PUBLIC_TITLE, PresenceKind, StripFilter,
    StripTab, StripTabView, StripView,
};

use crate::capsule::{Measure, bhai_height_for, into_logical};
use crate::surfaces::{Sheet, root_nodes};
use crate::tokens::*;
use crate::{
    A11yNode, DrawOp, HitRegion, HitTarget, LogicalRect, NodeId, PanelFill, Role, Scene, ShapeLook,
};

pub const STRIP_W: f64 = 1000.0;
pub const STRIP_H: f64 = 396.0;
pub const STRIP_RADIUS: f64 = R_XL + SPACE_0_5;
const PAD: f64 = SPACE_4;
const HEAD_H: f64 = H_LARGE;
const CARD_COLS: f64 = 4.0;
const MARGIN_CARDS: usize = 1;
const CACHE_CARDS: usize = 256;
const SEARCH_W: f64 = SPACE_12 * 3.0 + SPACE_3;
const FACE_HEAD: f64 = 40.0;
const FACE_EMPTY: f64 = 64.0;
const FACE_FAILED: f64 = 28.0;
const BODY_MIN: f64 = SPACE_8 + SPACE_6 + SPACE_1;
const DEVICES_H: f64 = 1.0 + SPACE_3 + 24.0;
const TAB_H: f64 = H_COMPACT - SPACE_0_5;
const DOT: f64 = 9.0;
const WARN_ICON: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripTarget {
    Tab(StripTab),
    Filter(StripFilter),
    Search,
    OpenAll,
    Composer,
    Send,
    AddPhone,
    Card { item_id: u64 },
    CardAction { item_id: u64, action: CardAction },
    Empty(EmptyAction),
    MakePrivate,
    ShareAnyway,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StripHit {
    pub rect: LogicalRect,
    pub target: StripTarget,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripState {
    pub scroll_x: f64,
    pub hover: Option<StripTarget>,
    pub pressed: Option<StripTarget>,
    pub focus: Option<StripTarget>,
}

impl StripState {
    pub fn scrolled(scroll_x: f64) -> StripState {
        StripState {
            scroll_x,
            ..StripState::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look {
    hover: Option<StripTarget>,
    pressed: Option<StripTarget>,
    focus: Option<StripTarget>,
}

fn belongs_to_card(target: StripTarget) -> Option<u64> {
    match target {
        StripTarget::Card { item_id } | StripTarget::CardAction { item_id, .. } => Some(item_id),
        _ => None,
    }
}

impl Look {
    fn of(state: StripState) -> Look {
        Look {
            hover: state.hover,
            pressed: state.pressed,
            focus: state.focus,
        }
    }

    fn for_chrome(self) -> Look {
        let keep = |t: Option<StripTarget>| t.filter(|t| belongs_to_card(*t).is_none());
        Look {
            hover: keep(self.hover),
            pressed: keep(self.pressed),
            focus: keep(self.focus),
        }
    }

    fn for_card(self, item_id: u64) -> Look {
        let keep = |t: Option<StripTarget>| t.filter(|t| belongs_to_card(*t) == Some(item_id));
        Look {
            hover: keep(self.hover),
            pressed: keep(self.pressed),
            focus: keep(self.focus),
        }
    }

    fn hot(self, target: StripTarget) -> bool {
        self.hover == Some(target)
    }

    fn pressed(self, target: StripTarget) -> bool {
        self.pressed == Some(target)
    }

    fn focused(self, target: StripTarget) -> bool {
        self.focus == Some(target)
    }
}

#[derive(Clone, Debug)]
pub struct StripScene {
    pub scene: Scene,
    pub hits: Vec<StripHit>,
    pub feed: LogicalRect,
    pub max_scroll: f64,
    pub scroll_x: f64,
    pub visible: Range<usize>,
    pub card_w: f64,
    pub card_origin: (f64, f64),
}

impl StripScene {
    pub fn feed_damage(&self) -> Rect {
        self.feed.device(self.scene.scale)
    }

    pub fn card_rect(&self, index: usize) -> LogicalRect {
        let x = self.card_origin.0 + index as f64 * (self.card_w + SPACE_3) - self.scroll_x;
        LogicalRect::new(
            x,
            self.card_origin.1,
            x + self.card_w,
            self.feed.y1 - SPACE_1,
        )
    }

    pub fn hit(&self, point: kurbo::Point) -> Option<&StripHit> {
        self.hits.iter().rev().find(|h| h.rect.contains(point))
    }
}

struct CardScene {
    view: CardView,
    look: Look,
    height: f64,
    ops: Vec<DrawOp>,
    a11y: Vec<A11yNode>,
    hits: Vec<StripHit>,
    used: u64,
}

#[derive(Clone, PartialEq)]
struct ChromeKey {
    scale: f64,
    face: Option<BhaiState>,
    tabs: Vec<StripTabView>,
    tab: StripTab,
    query: String,
    filters: Vec<FilterChipView>,
    devices: Vec<DeviceLineView>,
    composer: bool,
    public_fix: bool,
    draft: String,
    empty: Option<EmptyView>,
    pairings: usize,
    search_focused: bool,
    look: Look,
}

impl ChromeKey {
    fn of(view: &StripView, scale: f64, look: Look) -> ChromeKey {
        ChromeKey {
            scale,
            face: view.face,
            tabs: view.tabs.clone(),
            tab: view.tab,
            query: view.query.clone(),
            filters: view.filters.clone(),
            devices: view.devices.clone(),
            composer: view.composer,
            public_fix: view.public_fix,
            draft: view.draft.clone(),
            empty: if view.cards.is_empty() {
                view.empty.clone()
            } else {
                None
            },
            pairings: view.pairings.len(),
            search_focused: view.search_focused,
            look: look.for_chrome(),
        }
    }
}

struct Chrome {
    key: ChromeKey,
    scene: Scene,
    hits: Vec<StripHit>,
    clip_at: usize,
    feed: LogicalRect,
    card_h: f64,
    card_origin: (f64, f64),
    root: usize,
}

#[derive(Default)]
pub struct StripCache {
    cards: HashMap<(u64, u64), CardScene>,
    chrome: Option<Chrome>,
    tick: u64,
}

impl StripCache {
    pub fn release(&mut self) {
        *self = StripCache::default();
    }

    pub fn cached_cards(&self) -> usize {
        self.cards.len()
    }

    fn evict(&mut self) {
        while self.cards.len() > CACHE_CARDS {
            let oldest = self
                .cards
                .iter()
                .min_by_key(|(_, c)| c.used)
                .map(|(k, _)| *k);
            match oldest {
                Some(k) => self.cards.remove(&k),
                None => break,
            };
        }
    }
}

fn card_width() -> f64 {
    (STRIP_W - PAD * 2.0 - SPACE_3 * (CARD_COLS - 1.0)) / CARD_COLS
}

fn move_rect(rect: &mut LogicalRect, by: Vec2) {
    rect.0 = rect.0 + by;
}

fn shift(op: &mut DrawOp, by: Vec2) {
    match op {
        DrawOp::Shell { .. } | DrawOp::Clip { .. } => {}
        DrawOp::Bhai { rect, .. }
        | DrawOp::Icon { rect, .. }
        | DrawOp::Text { rect, .. }
        | DrawOp::Progress { rect, .. }
        | DrawOp::Highlight { rect, .. }
        | DrawOp::Thumb { rect, .. }
        | DrawOp::Button { rect, .. }
        | DrawOp::Target { rect, .. }
        | DrawOp::Chip { rect, .. }
        | DrawOp::Panel { rect, .. }
        | DrawOp::Shape { rect, .. } => move_rect(rect, by),
    }
}

fn icon_color(variant: ButtonVariant, disabled: bool) -> Color {
    Sheet::button_colors(variant, disabled)
}

struct Row<'a, 'b> {
    sh: &'b mut Sheet<'a>,
    hits: Vec<(Rect, StripTarget)>,
    look: Look,
}

impl Row<'_, '_> {
    fn dev(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        self.sh.dev(x, y, w, h)
    }

    fn shape(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64, look: ShapeLook) {
        let rect = self.dev(x, y, w, h);
        self.sh.scene.ops.push(DrawOp::Shape {
            rect: LogicalRect(rect),
            radius: radius * self.sh.s,
            look,
        });
    }

    fn compact_width(&mut self, label: &str, icon: bool) -> f64 {
        let label = self.sh.width_of(label, TYPE_LABEL, TEXT, 0.0);
        SPACE_3 * 2.0 + if icon { ICON_SM + SPACE_1_5 } else { 0.0 } + label
    }

    #[allow(clippy::too_many_arguments)]
    fn button(
        &mut self,
        x: f64,
        y: f64,
        h: f64,
        label: &str,
        icon: Option<IconName>,
        variant: ButtonVariant,
        disabled: bool,
        pad: f64,
        target: StripTarget,
        root: usize,
    ) -> f64 {
        let label_w = self.sh.width_of(label, TYPE_LABEL, TEXT, 0.0);
        let w = pad * 2.0 + icon.map_or(0.0, |_| ICON_SM + SPACE_1_5) + label_w;
        let rect = self.dev(x, y, w, h);
        let hot = self.look.hot(target) && !disabled;
        let color = if hot && variant == ButtonVariant::Quiet {
            TEXT
        } else {
            icon_color(variant, disabled)
        };
        self.sh.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(rect),
            label: label.to_string(),
            icon,
            variant,
            disabled,
            focused: self.look.focused(target),
            hot,
            pressed: self.look.pressed(target),
        });
        let mut cx = x + pad;
        if let Some(name) = icon {
            self.sh
                .icon(cx, y + (h - ICON_SM) / 2.0, ICON_SM, name, color);
            cx += ICON_SM + SPACE_1_5;
        }
        let style = self.sh.text_style(TYPE_LABEL, color);
        self.sh.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(self.dev(
                cx,
                y + (h - TYPE_LABEL.line) / 2.0,
                label_w,
                TYPE_LABEL.line,
            )),
            text: label.to_string(),
            em: None,
            style,
        });
        self.finish_button(rect, label, disabled, target, root);
        w
    }

    fn icon_button(
        &mut self,
        x: f64,
        y: f64,
        label: &str,
        icon: IconName,
        target: StripTarget,
        root: usize,
    ) {
        let rect = self.dev(x, y, H_COMPACT, H_COMPACT);
        let hot = self.look.hot(target);
        self.sh.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(rect),
            label: label.to_string(),
            icon: Some(icon),
            variant: ButtonVariant::Quiet,
            disabled: false,
            focused: self.look.focused(target),
            hot,
            pressed: self.look.pressed(target),
        });
        self.sh.icon(
            x + (H_COMPACT - ICON_SM) / 2.0,
            y + (H_COMPACT - ICON_SM) / 2.0,
            ICON_SM,
            icon,
            if hot { TEXT } else { SOFT },
        );
        self.finish_button(rect, label, false, target, root);
    }

    fn link(
        &mut self,
        x: f64,
        y: f64,
        h: f64,
        label: &str,
        target: StripTarget,
        root: usize,
    ) -> f64 {
        let w = self.sh.width_of(label, TYPE_LABEL, ELECTRIC_TEXT, 0.0);
        let rect = self.dev(x, y, w, h);
        self.sh.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(rect),
            label: label.to_string(),
            icon: None,
            variant: ButtonVariant::Quiet,
            disabled: false,
            focused: false,
            hot: false,
            pressed: false,
        });
        if self.look.focused(target) {
            self.shape(x, y, w, h, R_XS, ShapeLook::FocusRing);
        }
        self.sh.text(
            x,
            y + (h - TYPE_LABEL.line) / 2.0,
            w,
            label,
            TYPE_LABEL,
            ELECTRIC_TEXT,
            1,
            0.0,
        );
        self.finish_button(rect, label, false, target, root);
        w
    }

    fn finish_button(
        &mut self,
        rect: Rect,
        label: &str,
        disabled: bool,
        target: StripTarget,
        root: usize,
    ) {
        if !disabled {
            self.hits.push((rect, target));
        }
        self.sh.open_group(root);
        self.sh.node(Role::Button, label, rect, None, !disabled);
        self.sh.close_group();
    }
}

fn card_action(a: CardAction) -> (&'static str, Option<IconName>, ButtonVariant) {
    match a {
        CardAction::Copy => ("Copy", Some(IconName::Copy), ButtonVariant::Glass),
        CardAction::View => ("View", Some(IconName::Eye), ButtonVariant::Glass),
        CardAction::Cancel => ("Cancel", None, ButtonVariant::Quiet),
        CardAction::SendTo => (
            "Send to\u{2026}",
            Some(IconName::Send),
            ButtonVariant::Glass,
        ),
        CardAction::Remove => ("Remove", None, ButtonVariant::Quiet),
        CardAction::Retry => ("Retry", Some(IconName::Refresh), ButtonVariant::Glass),
        CardAction::More => ("More", Some(IconName::More), ButtonVariant::Quiet),
    }
}

fn lay_card(
    view: &CardView,
    scale: f64,
    w: f64,
    h: f64,
    look: Look,
    measure: &mut dyn Measure,
) -> CardScene {
    let mut sh = Sheet::begin(scale, w, measure);
    sh.origin = (0.0, 0.0);
    let root = sh.node(
        Role::Article,
        &view.aria,
        Rect::new(0.0, 0.0, w * scale, h * scale),
        None,
        true,
    );
    sh.scene.ops.push(DrawOp::Panel {
        rect: LogicalRect(sh.dev(0.0, 0.0, w, h)),
        radius: R_MD * scale,
        fill: PanelFill::Card,
        selected: false,
    });
    if look.focused(StripTarget::Card {
        item_id: view.item_id,
    }) {
        sh.scene.ops.push(DrawOp::Shape {
            rect: LogicalRect(sh.dev(0.0, 0.0, w, h)),
            radius: R_MD * scale,
            look: ShapeLook::FocusRing,
        });
    }
    let cw = w - SPACE_3 * 2.0;
    let x = SPACE_3;
    let mut y = SPACE_3;
    sh.icon(x, y, ICON_SM, view.icon, ELECTRIC_TEXT);
    let kind = view.kind.to_uppercase();
    sh.text(
        x + ICON_SM + SPACE_1_5,
        y + (ICON_SM - TYPE_CAPTION.line) / 2.0,
        cw - ICON_SM - SPACE_1_5,
        &kind,
        TYPE_CAPTION,
        FAINT,
        1,
        TRACK_CAPTION,
    );
    if view.pinned {
        sh.icon(x + cw - ICON_SM, y, ICON_SM, IconName::Pin, AMBER);
    }
    y += ICON_SM + SPACE_2;

    let name = view.file_name.clone().unwrap_or_default();
    if view.failed {
        let face_h = bhai_height_for(FACE_FAILED);
        let line = view.failed_line.clone().unwrap_or_default();
        let text_w = cw - FACE_FAILED - SPACE_2;
        let (shown, lines) = sh.flowed(&line, TYPE_LABEL, text_w, 3, true);
        let text_h = TYPE_LABEL.line * lines as f64;
        let row_h = face_h.max(text_h);
        sh.bhai(
            x,
            y + (row_h - face_h) / 2.0,
            FACE_FAILED,
            BhaiState::Worried,
        );
        let mut style = sh.text_style(TYPE_LABEL, BAD);
        style.max_lines = lines.max(1) as u8;
        style.anywhere = true;
        sh.scene.ops.push(DrawOp::Text {
            rect: LogicalRect(sh.dev(
                x + FACE_FAILED + SPACE_2,
                y + (row_h - text_h) / 2.0,
                text_w,
                text_h,
            )),
            text: shown,
            em: None,
            style,
        });
    } else if let Some(progress) = view.progress {
        sh.text(x, y, cw, &name, TYPE_LABEL, TEXT, 1, 0.0);
        let track = sh.dev(x, y + TYPE_LABEL.line + SPACE_2, cw, 4.0);
        sh.scene.ops.push(DrawOp::Progress {
            rect: LogicalRect(track),
            value: progress / 100.0,
        });
    } else if let Some(thumb) = view.thumb {
        sh.scene.ops.push(DrawOp::Thumb {
            rect: LogicalRect(sh.dev(x, y, cw, BODY_MIN)),
            item_id: thumb,
        });
        if view.name_in_row {
            sh.text(
                x,
                y + BODY_MIN + SPACE_2 * 2.0,
                cw,
                &name,
                TYPE_LABEL,
                TEXT,
                1,
                0.0,
            );
        }
    } else if view.file_name.is_some() {
        let tile = sh.dev(x, y, cw, BODY_MIN);
        sh.scene.ops.push(DrawOp::Shape {
            rect: LogicalRect(tile),
            radius: R_SM * scale,
            look: ShapeLook::Tile,
        });
        sh.icon(
            x + (cw - 24.0) / 2.0,
            y + (BODY_MIN - 24.0) / 2.0,
            24.0,
            IconName::File,
            ELECTRIC_TEXT,
        );
        if let Some(ext) = &view.ext {
            let ew = sh.width_of(ext, TYPE_CAPTION, TEXT, TRACK_CAPTION);
            let bw = ew + SPACE_1_5 * 2.0;
            let bh = TYPE_CAPTION.line + 2.0;
            let bx = x + SPACE_1_5;
            let by = y + BODY_MIN - SPACE_1_5 - bh;
            sh.scene.ops.push(DrawOp::Shape {
                rect: LogicalRect(sh.dev(bx, by, bw, bh)),
                radius: R_XS * scale,
                look: ShapeLook::Scrim,
            });
            sh.text(
                bx + SPACE_1_5,
                by + 1.0,
                ew,
                ext,
                TYPE_CAPTION,
                TEXT,
                1,
                TRACK_CAPTION,
            );
        }
        if view.name_in_row {
            sh.text(
                x,
                y + BODY_MIN + SPACE_2,
                cw,
                &name,
                TYPE_LABEL,
                TEXT,
                1,
                0.0,
            );
        }
    } else if let Some(link) = &view.link {
        sh.text(x, y, cw, &link.host, TYPE_LABEL, TEXT, 1, 0.0);
        if !link.rest.is_empty() {
            sh.text(
                x,
                y + TYPE_LABEL.line,
                cw,
                &link.rest,
                TYPE_SMALL,
                ELECTRIC_TEXT,
                1,
                0.0,
            );
        }
    } else {
        sh.paragraph(x, y, cw, &view.title, TYPE_BODY, TEXT, 3, true);
    }

    let acts_y = h - SPACE_3 - H_COMPACT;
    let (_, meta_lines) = sh.flowed(&view.meta, TYPE_SMALL, cw, 3, true);
    let meta_h = TYPE_SMALL.line * meta_lines as f64;
    sh.paragraph(
        x,
        acts_y - SPACE_2 - meta_h,
        cw,
        &view.meta,
        TYPE_SMALL,
        FAINT,
        3,
        true,
    );

    let mut row = Row {
        sh: &mut sh,
        hits: Vec::new(),
        look,
    };
    let n = view.actions.len();
    let mut left = x;
    for (i, action) in view.actions.iter().enumerate() {
        let (label, icon, variant) = card_action(*action);
        let target = StripTarget::CardAction {
            item_id: view.item_id,
            action: *action,
        };
        if *action == CardAction::More {
            let bx = if i + 1 == n { x + cw - H_COMPACT } else { left };
            row.icon_button(bx, acts_y, label, IconName::More, target, root);
            left = bx + H_COMPACT + SPACE_1_5;
            continue;
        }
        let bw = row.compact_width(label, icon.is_some());
        let bx = if i + 1 == n { x + cw - bw } else { left };
        row.button(
            bx, acts_y, H_COMPACT, label, icon, variant, false, SPACE_3, target, root,
        );
        left = bx + bw + SPACE_1_5;
    }
    let raw_hits = row.hits;

    let mut scene = std::mem::replace(&mut sh.scene, Scene::empty(scale));
    scene.ops.remove(0);
    let logical = into_logical(scene);
    let hits = raw_hits
        .into_iter()
        .map(|(rect, target)| StripHit {
            rect: LogicalRect::from_device(rect, scale),
            target,
        })
        .collect();
    CardScene {
        view: view.clone(),
        look,
        height: h,
        ops: logical.ops,
        a11y: logical.a11y,
        hits,
        used: 0,
    }
}

struct Layout {
    feed_top: f64,
    feed_bottom: f64,
    composer_y: Option<f64>,
    banner_y: Option<f64>,
    banner_h: f64,
}

fn lay_tabs(
    row: &mut Row,
    tabs: &[StripTabView],
    active: StripTab,
    x: f64,
    y: f64,
    root: usize,
) -> f64 {
    let pad = SPACE_1 - 1.0;
    let mut widths = Vec::new();
    for t in tabs {
        let mut w = SPACE_3 * 2.0 + row.sh.width_of(&t.label, TYPE_LABEL, TEXT, 0.0);
        if let Some(count) = t.count {
            w += SPACE_1_5 + row.sh.width_of(&count.to_string(), TYPE_LABEL, TEXT, 0.0);
        }
        widths.push(w);
    }
    let track_w =
        pad * 2.0 + widths.iter().sum::<f64>() + SPACE_1 * tabs.len().saturating_sub(1) as f64;
    let track_h = TAB_H + pad * 2.0;
    let ty = y + (HEAD_H - track_h) / 2.0;
    row.shape(x, ty, track_w, track_h, track_h / 2.0, ShapeLook::TabsTrack);
    let list = row.sh.node(
        Role::TabList,
        "History",
        row.dev(x, ty, track_w, track_h),
        None,
        false,
    );
    let mut cx = x + pad;
    for (t, w) in tabs.iter().zip(&widths) {
        let on = t.tab == active;
        let rect = row.dev(cx, ty + pad, *w, TAB_H);
        if on {
            row.shape(cx, ty + pad, *w, TAB_H, TAB_H / 2.0, ShapeLook::TabOn);
        }
        row.sh.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(rect),
            label: t.label.clone(),
            icon: None,
            variant: ButtonVariant::Quiet,
            disabled: false,
            focused: false,
            hot: false,
            pressed: false,
        });
        if row.look.focused(StripTarget::Tab(t.tab)) {
            row.shape(cx, ty + pad, *w, TAB_H, TAB_H / 2.0, ShapeLook::FocusRing);
        }
        let hot = row.look.hot(StripTarget::Tab(t.tab));
        let color = if on || hot { TEXT } else { SOFT };
        let label_w = row.sh.width_of(&t.label, TYPE_LABEL, color, 0.0);
        let text_y = ty + pad + (TAB_H - TYPE_LABEL.line) / 2.0;
        row.sh.text(
            cx + SPACE_3,
            text_y,
            label_w,
            &t.label,
            TYPE_LABEL,
            color,
            1,
            0.0,
        );
        if let Some(count) = t.count {
            let label = count.to_string();
            let cw = row.sh.width_of(&label, TYPE_LABEL, FAINT, 0.0);
            row.sh.text(
                cx + SPACE_3 + label_w + SPACE_1_5,
                text_y,
                cw,
                &label,
                TYPE_LABEL,
                FAINT,
                1,
                0.0,
            );
        }
        row.hits.push((rect, StripTarget::Tab(t.tab)));
        row.sh.open_group(list);
        let name = match t.count {
            Some(count) => format!("{}{count}", t.label),
            None => t.label.clone(),
        };
        let at = row.sh.node(Role::Tab, &name, rect, None, true);
        row.sh.scene.a11y[at].selected = on;
        row.sh.close_group();
        cx += w + SPACE_1;
    }
    let _ = root;
    track_w
}

fn lay_chips(row: &mut Row, chips: &[FilterChipView], x: f64, y: f64, root: usize) -> f64 {
    let mut cx = x;
    let cy = y + (HEAD_H - H_COMPACT) / 2.0;
    for (i, chip) in chips.iter().enumerate() {
        let w = SPACE_3 * 2.0 + row.sh.width_of(&chip.label, TYPE_LABEL, TEXT, 0.0);
        let target = StripTarget::Filter(chip.filter);
        let hot = row.look.hot(target) && !chip.selected;
        let look = if chip.selected {
            ShapeLook::ChipOn
        } else if hot {
            ShapeLook::ChipHot
        } else {
            ShapeLook::ChipOff
        };
        row.shape(cx, cy, w, H_COMPACT, H_COMPACT / 2.0, look);
        let button = row.dev(cx, cy, w, H_COMPACT);
        row.sh.scene.ops.push(DrawOp::Button {
            rect: LogicalRect(button),
            label: chip.label.clone(),
            icon: None,
            variant: ButtonVariant::Quiet,
            disabled: false,
            focused: false,
            hot: false,
            pressed: false,
        });
        if row.look.focused(target) {
            row.shape(cx, cy, w, H_COMPACT, H_COMPACT / 2.0, ShapeLook::FocusRing);
        }
        let color = if chip.selected {
            ELECTRIC_TEXT
        } else if hot {
            TEXT
        } else {
            SOFT
        };
        let label_w = row.sh.width_of(&chip.label, TYPE_LABEL, color, 0.0);
        row.sh.text(
            cx + SPACE_3,
            cy + (H_COMPACT - TYPE_LABEL.line) / 2.0,
            label_w,
            &chip.label,
            TYPE_LABEL,
            color,
            1,
            0.0,
        );
        let rect = row.dev(cx, cy, w, H_COMPACT);
        row.hits.push((rect, StripTarget::Filter(chip.filter)));
        row.sh.open_group(root);
        let at = row.sh.node(Role::Button, &chip.label, rect, None, true);
        row.sh.scene.a11y[at].selected = chip.selected;
        row.sh.close_group();
        cx += w + if i + 1 < chips.len() { SPACE_2 } else { 0.0 };
    }
    cx - x
}

fn lay_search(row: &mut Row, query: &str, focused: bool, x: f64, y: f64, root: usize) {
    let field = if focused || row.look.focused(StripTarget::Search) {
        ShapeLook::FieldFocus
    } else {
        ShapeLook::Field
    };
    row.shape(x, y, SEARCH_W, HEAD_H, HEAD_H / 2.0, field);
    row.sh.icon(
        x + SPACE_3,
        y + (HEAD_H - ICON_SM) / 2.0,
        ICON_SM,
        IconName::Search,
        FAINT,
    );
    let text_x = x + SPACE_3 + ICON_SM + SPACE_2;
    let ty = y + (HEAD_H - TYPE_BODY.line) / 2.0;
    let mut avail = SEARCH_W - SPACE_3 * 2.0 - ICON_SM - SPACE_2;
    if query.is_empty() {
        let kw = row.sh.width_of("/", TYPE_MONO, SOFT, 0.0) + SPACE_1_5 * 2.0;
        let kx = x + SEARCH_W - SPACE_3 - kw;
        row.shape(
            kx,
            y + (HEAD_H - TYPE_MONO.line) / 2.0,
            kw,
            TYPE_MONO.line,
            R_XS,
            ShapeLook::Kbd,
        );
        row.sh.text(
            kx + SPACE_1_5,
            y + (HEAD_H - TYPE_MONO.line) / 2.0,
            kw - SPACE_1_5 * 2.0,
            "/",
            TYPE_MONO,
            SOFT,
            1,
            0.0,
        );
        avail -= kw + SPACE_2;
        row.sh
            .text(text_x, ty, avail, "Search", TYPE_BODY, FAINT, 1, 0.0);
    } else {
        row.sh
            .text(text_x, ty, avail, query, TYPE_BODY, TEXT, 1, 0.0);
    }
    let rect = row.dev(x, y, SEARCH_W, HEAD_H);
    row.hits.push((rect, StripTarget::Search));
    row.sh.open_group(root);
    row.sh
        .node(Role::SearchInput, "Search history", rect, None, true);
    row.sh.close_group();
}

fn lay_empty(row: &mut Row, e: &EmptyView, top: f64, bottom: f64, root: usize) {
    let face_h = bhai_height_for(FACE_EMPTY);
    let text_h = TYPE_HEADING.line + SPACE_1 + TYPE_BODY.line;
    let label = e.action_label.clone().unwrap_or_default();
    let primary = e.action == Some(EmptyAction::Pair);
    let button_w = e.action.map(|_| {
        SPACE_4 * 2.0
            + if primary { ICON_SM + SPACE_1_5 } else { 0.0 }
            + row.sh.width_of(&label, TYPE_LABEL, TEXT, 0.0)
    });
    let content_h = face_h
        .max(text_h)
        .max(if button_w.is_some() { H_CONTROL } else { 0.0 });
    let h = SPACE_5 * 2.0 + content_h;
    let y = top + ((bottom - top) - h) / 2.0;
    let x = PAD;
    let w = STRIP_W - PAD * 2.0;
    let rect = row.dev(x, y, w, h);
    row.sh.scene.ops.push(DrawOp::Panel {
        rect: LogicalRect(rect),
        radius: R_MD * row.sh.s,
        fill: PanelFill::Card,
        selected: false,
    });
    let cy = y + SPACE_5;
    let fx = x + SPACE_4;
    row.sh.bhai(
        fx,
        cy + (content_h - face_h) / 2.0,
        FACE_EMPTY,
        e.face.unwrap_or(BhaiState::Rest),
    );
    let tx = fx + FACE_EMPTY + SPACE_5;
    let tw = w - SPACE_4 * 2.0 - FACE_EMPTY - SPACE_5 - button_w.map_or(0.0, |b| b + SPACE_5);
    let ty = cy + (content_h - text_h) / 2.0;
    row.sh
        .text(tx, ty, tw, &e.title, TYPE_HEADING, TEXT, 1, 0.0);
    row.sh.text(
        tx,
        ty + TYPE_HEADING.line + SPACE_1,
        tw,
        &e.sub,
        TYPE_BODY,
        SOFT,
        1,
        0.0,
    );
    row.sh.open_group(root);
    row.sh.node(
        Role::Label,
        &e.title,
        row.dev(tx, ty, tw, TYPE_HEADING.line),
        None,
        false,
    );
    row.sh.close_group();
    if let (Some(action), Some(bw)) = (e.action, button_w) {
        let by = cy + (content_h - H_CONTROL) / 2.0;
        let variant = if primary {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Glass
        };
        let icon = primary.then_some(IconName::Plus);
        row.button(
            x + w - SPACE_4 - bw,
            by,
            H_CONTROL,
            &label,
            icon,
            variant,
            false,
            SPACE_4,
            StripTarget::Empty(action),
            root,
        );
    }
}

fn lay_banner(row: &mut Row, y: f64, h: f64, root: usize) {
    let x = PAD;
    let w = STRIP_W - PAD * 2.0;
    row.shape(x, y, w, h, R_LG, ShapeLook::Banner);
    let ix = x + SPACE_5;
    row.sh.icon(
        ix,
        y + (h - WARN_ICON) / 2.0,
        WARN_ICON,
        IconName::Wifi,
        AMBER,
    );
    let tx = ix + WARN_ICON + SPACE_4;
    let title = PUBLIC_TITLE;
    let body = format!("{PUBLIC_BODY} {PUBLIC_ASKS}");
    let text_h = TYPE_HEADING.line + SPACE_0_5 + TYPE_BODY.line;
    let ty = y + (h - text_h) / 2.0;
    row.sh
        .text(tx, ty, 400.0, title, TYPE_HEADING, TEXT, 1, 0.0);
    row.sh.text(
        tx,
        ty + TYPE_HEADING.line + SPACE_0_5,
        600.0,
        &body,
        TYPE_BODY,
        SOFT,
        1,
        0.0,
    );
    let label = "Make this network Private";
    let bw = SPACE_4 * 2.0 + ICON_SM + SPACE_1_5 + row.sh.width_of(label, TYPE_LABEL, TEXT, 0.0);
    let bx = x + w - SPACE_5 - bw;
    let by = y + (h - H_CONTROL) / 2.0;
    row.button(
        bx,
        by,
        H_CONTROL,
        label,
        Some(IconName::Shield),
        ButtonVariant::Primary,
        false,
        SPACE_4,
        StripTarget::MakePrivate,
        root,
    );
    let share = "Share anyway";
    let sw = row.sh.width_of(share, TYPE_LABEL, ELECTRIC_TEXT, 0.0);
    row.link(
        bx - SPACE_2 - sw,
        y + (h - 24.0) / 2.0,
        24.0,
        share,
        StripTarget::ShareAnyway,
        root,
    );
}

fn lay_devices(row: &mut Row, devices: &[DeviceLineView], y: f64, root: usize) {
    row.shape(PAD, y, STRIP_W - PAD * 2.0, 1.0, 0.0, ShapeLook::Rule);
    let top = y + 1.0 + SPACE_3;
    let mid = top + 12.0;
    let mut x = PAD;
    for d in devices {
        let color = match d.presence {
            PresenceKind::Here => TEXT,
            PresenceKind::Away => SOFT,
            PresenceKind::Blocked => AMBER,
        };
        let lead = if d.presence == PresenceKind::Blocked {
            row.sh
                .icon(x, mid - ICON_SM / 2.0, ICON_SM, IconName::Alert, AMBER);
            ICON_SM
        } else {
            let look = if d.presence == PresenceKind::Here {
                ShapeLook::DotHere
            } else {
                ShapeLook::DotAway
            };
            row.shape(x, mid - DOT / 2.0, DOT, DOT, DOT / 2.0, look);
            DOT
        };
        let text = format!("{} \u{b7} {}", d.name, d.label);
        let tw = row.sh.width_of(&text, TYPE_LABEL, color, 0.0);
        let tx = x + lead + SPACE_1_5;
        row.sh.text(
            tx,
            mid - TYPE_LABEL.line / 2.0,
            tw,
            &text,
            TYPE_LABEL,
            color,
            1,
            0.0,
        );
        row.sh.open_group(root);
        row.sh.node(
            Role::Label,
            &text,
            row.dev(x, mid - 9.0, lead + SPACE_1_5 + tw, 18.0),
            None,
            false,
        );
        row.sh.close_group();
        x = tx + tw + SPACE_4;
    }
    let label = "Add another phone";
    let w = row.sh.width_of(label, TYPE_LABEL, ELECTRIC_TEXT, 0.0);
    row.link(
        STRIP_W - PAD - w,
        top,
        24.0,
        label,
        StripTarget::AddPhone,
        root,
    );
}

fn lay_composer(row: &mut Row, draft: &str, y: f64, root: usize) {
    let send_label = "Send";
    let disabled = draft.trim().is_empty();
    let send_w =
        SPACE_4 * 2.0 + ICON_SM + SPACE_1_5 + row.sh.width_of(send_label, TYPE_LABEL, TEXT, 0.0);
    let inner = STRIP_W - PAD * 2.0;
    let field_w = inner - SPACE_2 - send_w;
    row.shape(
        PAD,
        y,
        field_w,
        H_LARGE,
        R_PILL.min(H_LARGE / 2.0),
        ShapeLook::Field,
    );
    let ty = y + (H_LARGE - TYPE_BODY.line) / 2.0;
    let avail = field_w - SPACE_3 * 2.0;
    if draft.is_empty() {
        row.sh.text(
            PAD + SPACE_3,
            ty,
            avail,
            "Send text to your devices",
            TYPE_BODY,
            FAINT,
            1,
            0.0,
        );
    } else {
        row.sh
            .text(PAD + SPACE_3, ty, avail, draft, TYPE_BODY, TEXT, 1, 0.0);
    }
    let rect = row.dev(PAD, y, field_w, H_LARGE);
    row.hits.push((rect, StripTarget::Composer));
    row.sh.open_group(root);
    row.sh.node(
        Role::MultilineTextInput,
        "Send text to your devices",
        rect,
        None,
        true,
    );
    row.sh.close_group();
    row.button(
        PAD + field_w + SPACE_2,
        y + (H_LARGE - H_CONTROL) / 2.0,
        H_CONTROL,
        send_label,
        Some(IconName::Send),
        ButtonVariant::Primary,
        disabled,
        SPACE_4,
        StripTarget::Send,
        root,
    );
}

fn build_chrome(view: &StripView, key: ChromeKey, scale: f64, measure: &mut dyn Measure) -> Chrome {
    let mut sh = Sheet::begin(scale, STRIP_W, measure);
    let root = root_nodes(&mut sh, Role::Group, "History");
    let origin = sh.origin;
    let mut row = Row {
        sh: &mut sh,
        hits: Vec::new(),
        look: key.look,
    };
    let hy = PAD;
    let mut x = PAD;
    if let Some(face) = view.face {
        let h = bhai_height_for(FACE_HEAD);
        row.sh.bhai(x, hy + (HEAD_H - h) / 2.0, FACE_HEAD, face);
        let rect = row.dev(x, hy + (HEAD_H - h) / 2.0, FACE_HEAD, h);
        row.sh.open_group(root);
        row.sh.node(
            Role::Image,
            &crate::surfaces::bhai_label(face),
            rect,
            None,
            false,
        );
        row.sh.close_group();
        x += FACE_HEAD + SPACE_3;
    }
    x += lay_tabs(&mut row, &view.tabs, view.tab, x, hy, root) + SPACE_3;
    lay_chips(&mut row, &view.filters, x, hy, root);
    let open_label = "Open all";
    let open_w =
        SPACE_3 * 2.0 + ICON_SM + SPACE_1_5 + row.sh.width_of(open_label, TYPE_LABEL, TEXT, 0.0);
    let open_x = STRIP_W - PAD - open_w;
    row.button(
        open_x,
        hy + (HEAD_H - H_COMPACT) / 2.0,
        H_COMPACT,
        open_label,
        Some(IconName::Board),
        ButtonVariant::Glass,
        false,
        SPACE_3,
        StripTarget::OpenAll,
        root,
    );
    lay_search(
        &mut row,
        &view.query,
        view.search_focused,
        open_x - SPACE_3 - SEARCH_W,
        hy,
        root,
    );

    let feed_top = hy + HEAD_H + SPACE_3;
    let mut lay = Layout {
        feed_top,
        feed_bottom: STRIP_H - PAD,
        composer_y: None,
        banner_y: None,
        banner_h: 0.0,
    };
    if view.composer {
        let devices_y = STRIP_H - PAD - DEVICES_H;
        let composer_y = devices_y - SPACE_3 - H_LARGE;
        lay.composer_y = Some(composer_y);
        lay.feed_bottom = composer_y - SPACE_3;
        if view.public_fix {
            lay.banner_h = TYPE_HEADING.line + SPACE_0_5 + TYPE_BODY.line + SPACE_4 * 2.0;
            let banner_y = lay.feed_bottom - lay.banner_h;
            lay.banner_y = Some(banner_y);
            lay.feed_bottom = banner_y - SPACE_3;
        }
        lay_devices(&mut row, &view.devices, devices_y, root);
        lay_composer(&mut row, &view.draft, composer_y, root);
        if let Some(by) = lay.banner_y {
            lay_banner(&mut row, by, lay.banner_h, root);
        }
    }
    if view.cards.is_empty()
        && let Some(e) = &view.empty
    {
        lay_empty(&mut row, e, lay.feed_top, lay.feed_bottom, root);
    }
    let raw_hits = row.hits;

    let feed_h = lay.feed_bottom - lay.feed_top;
    let clip = sh.dev(
        PAD - SPACE_1,
        lay.feed_top - SPACE_1,
        STRIP_W - PAD * 2.0 + SPACE_1 * 2.0,
        feed_h + SPACE_1 * 2.0,
    );
    let clip_at = sh.scene.ops.len();
    sh.scene.ops.push(DrawOp::Clip {
        rect: Some(LogicalRect(clip)),
    });
    sh.scene.ops.push(DrawOp::Clip { rect: None });
    let mut scene = sh.finish(STRIP_H, STRIP_RADIUS, root);
    let hits = raw_hits
        .into_iter()
        .map(|(rect, target)| StripHit {
            rect: LogicalRect::from_device(rect, scale),
            target,
        })
        .collect();
    let ox = origin.0 / scale;
    let oy = origin.1 / scale;
    let feed = LogicalRect::new(
        ox + PAD - SPACE_1,
        oy + lay.feed_top - SPACE_1,
        ox + STRIP_W - PAD + SPACE_1,
        oy + lay.feed_bottom + SPACE_1,
    );
    scene.shadow = crate::ShadowFit::Surface;
    Chrome {
        key,
        scene,
        hits,
        clip_at,
        feed,
        card_h: feed_h - SPACE_1 * 2.0,
        card_origin: (ox + PAD, oy + lay.feed_top),
        root,
    }
}

pub(crate) fn layout_strip(
    view: &StripView,
    state: StripState,
    scale: f64,
    cache: &mut StripCache,
    measure: &mut dyn Measure,
) -> StripScene {
    let look = Look::of(state);
    let key = ChromeKey::of(view, scale, look);
    let fresh = cache.chrome.as_ref().is_none_or(|c| c.key != key);
    if fresh {
        cache.chrome = Some(build_chrome(view, key, scale, measure));
    }
    let chrome = cache.chrome.as_ref().expect("chrome was just built");
    let mut scene = chrome.scene.clone();
    let mut hits = chrome.hits.clone();
    let card_w = card_width();
    let stride = card_w + SPACE_3;
    let count = view.cards.len();
    let view_w = STRIP_W - PAD * 2.0;
    let total = if count == 0 {
        0.0
    } else {
        count as f64 * stride - SPACE_3
    };
    let max_scroll = (total - view_w).max(0.0);
    let scroll = state.scroll_x.clamp(0.0, max_scroll);
    let first = ((scroll / stride).floor() as usize).saturating_sub(MARGIN_CARDS);
    let last = (((scroll + view_w) / stride).ceil() as usize + MARGIN_CARDS).min(count);
    let first = first.min(last);
    let (card_x, card_y) = chrome.card_origin;
    let card_h = chrome.card_h;
    let clip_at = chrome.clip_at;
    let feed = chrome.feed;
    let root = chrome.root;

    let mut spliced = Vec::new();
    for (index, item) in view.cards.iter().enumerate().take(last).skip(first) {
        let key = (item.item_id, scale.to_bits());
        let card_look = look.for_card(item.item_id);
        cache.tick += 1;
        let tick = cache.tick;
        let reuse = cache
            .cards
            .get(&key)
            .is_some_and(|c| c.view == *item && c.height == card_h && c.look == card_look);
        if !reuse {
            let laid = lay_card(item, scale, card_w, card_h, card_look, measure);
            cache.cards.insert(key, laid);
        }
        let card = cache.cards.get_mut(&key).expect("card is cached");
        card.used = tick;
        let by = Vec2::new(card_x + index as f64 * stride - scroll, card_y);
        for op in &card.ops {
            let mut op = op.clone();
            shift(&mut op, by);
            spliced.push(op);
        }
        let base = scene.a11y.len() as u64;
        for (n, node) in card.a11y.iter().enumerate() {
            let mut node = node.clone();
            node.id = NodeId(node.id.0 + base);
            node.children = node.children.iter().map(|c| NodeId(c.0 + base)).collect();
            move_rect(&mut node.rect, by);
            if n == 0 {
                scene.a11y[root].children.push(node.id);
            }
            scene.a11y.push(node);
        }
        for hit in &card.hits {
            let mut hit = hit.clone();
            move_rect(&mut hit.rect, by);
            hits.push(hit);
        }
        let mut whole = LogicalRect::new(0.0, 0.0, card_w, card_h);
        move_rect(&mut whole, by);
        hits.push(StripHit {
            rect: whole,
            target: StripTarget::Card {
                item_id: item.item_id,
            },
        });
        scene.hits.push(HitRegion {
            rect: whole,
            target: HitTarget::Body,
        });
    }
    cache.evict();
    scene.ops.splice(clip_at + 1..clip_at + 1, spliced);
    StripScene {
        scene,
        hits,
        feed,
        max_scroll,
        scroll_x: scroll,
        visible: first..last,
        card_w,
        card_origin: (card_x, card_y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_columns_fit_the_strip() {
        let w = card_width();
        assert_eq!(w, 233.0);
        assert_eq!(w * 4.0 + SPACE_3 * 3.0, STRIP_W - PAD * 2.0);
    }

    #[test]
    fn the_strip_radius_is_the_extra_large_radius_plus_two() {
        assert_eq!(STRIP_RADIUS, 30.0);
    }

    #[test]
    fn the_feed_is_211_tall_with_a_composer() {
        let devices_y = STRIP_H - PAD - DEVICES_H;
        let composer_y = devices_y - SPACE_3 - H_LARGE;
        let feed = composer_y - SPACE_3 - (PAD + HEAD_H + SPACE_3);
        assert_eq!(feed, 211.0);
    }
}
