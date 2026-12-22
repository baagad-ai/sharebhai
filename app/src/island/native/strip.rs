use std::collections::BTreeMap;

use phone_share::island::facts::IslandFacts;
use phone_share::island::input::FeedItem;
use phone_share::island::modes::StripUi;
use phone_share::island::public;
use phone_share::island::strip::{
    KindFilter, Section, ServerQuery, StripInput, server_query, strip_view,
};
use sharebhai_glass::{Appearance, ShellShape, StripHit, StripScene};
use sharebhai_island_model::{StripTab, StripView};

pub const PX_PER_NOTCH: f64 = 100.0;
pub const NOTCH: f64 = 120.0;

#[derive(Default)]
pub struct Side {
    pub hits: Vec<StripHit>,
    pub max_scroll: f64,
    pub items: Option<(ServerQuery, Vec<FeedItem>)>,
    pub asked: Option<(ServerQuery, usize, u32)>,
}

impl Side {
    pub fn take(&mut self, scene: &StripScene) {
        self.hits = scene.hits.clone();
        self.max_scroll = scene.max_scroll;
    }
}

pub fn section(ui: &StripUi) -> Section {
    if ui.tab == StripTab::Pinned {
        Section::Pinned
    } else {
        Section::All
    }
}

pub fn wanted(ui: &StripUi) -> Option<ServerQuery> {
    server_query(&section(ui), &ui.query, KindFilter::from(ui.filter))
}

pub fn view(
    ui: &StripUi,
    facts: &IslandFacts,
    items: Option<&[FeedItem]>,
    appearance: Appearance,
    now: i64,
) -> StripView {
    let live: BTreeMap<u64, _> = facts
        .transfers_input()
        .unwrap_or_default()
        .into_iter()
        .map(|t| (t.id, t))
        .collect();
    strip_view(&StripInput {
        tab: ui.tab,
        query: &ui.query,
        filter: ui.filter,
        draft: &ui.draft,
        search_focused: false,
        feed: &facts.feed,
        server_items: items,
        devices: &facts.devices_input(),
        pending: &facts.pending_input(),
        live: &live,
        pinned_count: facts.pinned_count,
        show_bhai: facts.show_bhai,
        energy: facts.bhai_energy,
        reduced_motion: appearance.reduced_motion,
        public_blocked: public::is_public_blocked(Some(facts.lan_input())),
        now,
    })
}

pub fn shape(scene: &sharebhai_glass::Scene) -> ShellShape {
    let radius = scene
        .ops
        .iter()
        .find_map(|op| match op {
            sharebhai_glass::DrawOp::Shell { radius, .. } => Some(*radius),
            _ => None,
        })
        .unwrap_or(0.0);
    ShellShape::of(scene.shell, radius)
}

pub fn wheel_px(delta: i16) -> f64 {
    f64::from(delta) / NOTCH * PX_PER_NOTCH
}

pub fn scrolled(current: u32, by: f64, max: f64) -> u32 {
    (f64::from(current) + by).clamp(0.0, max.max(0.0)).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_notch_moves_one_hundred_pixels() {
        assert_eq!(wheel_px(120), 100.0);
        assert_eq!(wheel_px(-60), -50.0);
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        assert_eq!(scrolled(10, -50.0, 400.0), 0);
        assert_eq!(scrolled(350, 100.0, 400.0), 400);
        assert_eq!(scrolled(0, 100.0, 0.0), 0);
        assert_eq!(scrolled(100, 33.4, 400.0), 133);
    }

    #[test]
    fn a_search_or_a_filter_asks_the_server_and_plain_tabs_do_not() {
        let mut ui = StripUi::default();
        assert_eq!(wanted(&ui), None);
        ui.tab = StripTab::Pinned;
        assert_eq!(wanted(&ui), None);
        ui.filter = sharebhai_island_model::StripFilter::Media;
        let q = wanted(&ui).unwrap();
        assert_eq!((q.pinned, q.filter.as_deref()), (Some(true), Some("media")));
        ui.filter = sharebhai_island_model::StripFilter::All;
        ui.tab = StripTab::Recent;
        ui.query = "pdf".into();
        assert_eq!(wanted(&ui).unwrap().q, "pdf");
    }
}
