use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sharebhai_island_model::{
    BhaiState, DeviceLineView, EmptyAction, EmptyView, FilterChipView, PresenceKind, StripFilter,
    StripTab, StripTabView, StripView,
};

use super::bhai::{BhaiEnergy, apply_energy};
use super::cards::{CardContext, card_view};
use super::input::{
    Device, Direction, FeedItem, PendingRequest, Transfer, TransferState, js_trim, percent,
};
use super::link::is_link;
use super::modes::Peek;
use super::peek::{CopyState, PeekInput, peek_view};
use super::public::{PresenceState, presence_of};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Section {
    All,
    Pinned,
    Received,
    Sent,
    Moving,
    Board { name: String },
    Devices,
    Addphone,
    Security,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KindFilter {
    All,
    Text,
    Links,
    Media,
    Files,
}

impl KindFilter {
    fn word(self) -> &'static str {
        match self {
            KindFilter::All => "all",
            KindFilter::Text => "text",
            KindFilter::Links => "links",
            KindFilter::Media => "media",
            KindFilter::Files => "files",
        }
    }
}

impl From<StripFilter> for KindFilter {
    fn from(filter: StripFilter) -> Self {
        match filter {
            StripFilter::All => KindFilter::All,
            StripFilter::Media => KindFilter::Media,
            StripFilter::Files => KindFilter::Files,
        }
    }
}

pub type Live = BTreeMap<u64, Transfer>;

pub fn is_shelved(i: &FeedItem) -> bool {
    i.file.as_ref().is_some_and(|f| f.state == "shelf")
}

pub fn is_moving(i: &FeedItem) -> bool {
    i.file
        .as_ref()
        .is_some_and(|f| f.state == "receiving" || f.state == "sending")
}

pub fn is_media(mime: &str) -> bool {
    mime.starts_with("image/") || mime.starts_with("video/")
}

fn is_list_section(s: &Section) -> bool {
    !matches!(
        s,
        Section::Devices | Section::Addphone | Section::Security | Section::Settings
    )
}

pub fn matches_kind(i: &FeedItem, filter: KindFilter) -> bool {
    match filter {
        KindFilter::All => true,
        KindFilter::Text => i.file.is_none() && !is_link(&i.text),
        KindFilter::Links => i.file.is_none() && is_link(&i.text),
        KindFilter::Media => i.file.as_ref().is_some_and(|f| is_media(&f.mime)),
        KindFilter::Files => i.file.as_ref().is_some_and(|f| !is_media(&f.mime)),
    }
}

pub fn local_list(
    feed: &[FeedItem],
    section: &Section,
    filter: KindFilter,
    q: &str,
) -> Vec<FeedItem> {
    if !is_list_section(section) {
        return Vec::new();
    }
    let needle = js_trim(q).to_lowercase();
    let in_section = |i: &FeedItem| match section {
        Section::Received => i.file.is_some() && i.direction == Direction::PhoneToPc,
        Section::Sent => i.file.is_some() && i.direction == Direction::PcToPhone && !is_shelved(i),
        Section::Moving => is_moving(i),
        Section::Pinned => i.pinned,
        Section::Board { name } => i.board.as_deref() == Some(name.as_str()),
        _ => true,
    };
    let matches_text = |i: &FeedItem| {
        needle.is_empty()
            || format!(
                "{} {}",
                i.text,
                i.file.as_ref().map_or("", |f| f.name.as_str())
            )
            .to_lowercase()
            .contains(&needle)
    };
    let mut list: Vec<FeedItem> = feed
        .iter()
        .filter(|i| in_section(i) && matches_kind(i, filter) && matches_text(i))
        .cloned()
        .collect();
    list.sort_by_key(|i| std::cmp::Reverse(i.id));
    list
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServerQuery {
    pub q: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
}

pub fn server_query(section: &Section, q: &str, filter: KindFilter) -> Option<ServerQuery> {
    let text = js_trim(q).to_string();
    let kind = (filter != KindFilter::All).then(|| filter.word().to_string());
    let plain = |text: String| ServerQuery {
        q: text,
        board: None,
        pinned: None,
        filter: None,
    };
    match section {
        Section::Moving => None,
        Section::Board { name } => Some(ServerQuery {
            board: Some(name.clone()),
            filter: kind,
            ..plain(text)
        }),
        Section::Received => Some(ServerQuery {
            filter: Some("received".to_string()),
            ..plain(text)
        }),
        Section::Sent => Some(ServerQuery {
            filter: Some("sent".to_string()),
            ..plain(text)
        }),
        _ if text.is_empty() && kind.is_none() => None,
        _ => Some(ServerQuery {
            pinned: (*section == Section::Pinned).then_some(true),
            filter: kind,
            ..plain(text)
        }),
    }
}

pub fn shelf_first(list: &[FeedItem]) -> Vec<FeedItem> {
    let (shelved, rest): (Vec<_>, Vec<_>) = list.iter().cloned().partition(is_shelved);
    shelved.into_iter().chain(rest).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: u64,
    pub size: u64,
    pub pct: u8,
}

pub fn progress_of(i: &FeedItem, live: &Live) -> Progress {
    let size = i.file.as_ref().map_or(0, |f| f.size);
    let done = match live.get(&i.id) {
        Some(t) => t.done,
        None if i.file.as_ref().is_some_and(|f| f.state == "done") => size,
        None => 0,
    };
    Progress {
        done,
        size,
        pct: percent(done, size),
    }
}

pub fn transfer_state_word(state: TransferState) -> &'static str {
    match state {
        TransferState::Receiving => "receiving",
        TransferState::Sending => "sending",
        TransferState::Offered => "offered",
        TransferState::Done => "done",
        TransferState::Failed => "failed",
        TransferState::Cancelled => "cancelled",
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMenu {
    pub file_actions: bool,
    pub note: Option<String>,
}

pub fn file_menu_of(i: &FeedItem, live: &Live) -> FileMenu {
    let Some(f) = &i.file else {
        return FileMenu {
            file_actions: false,
            note: None,
        };
    };
    let state = live
        .get(&i.id)
        .map_or(f.state.as_str(), |t| transfer_state_word(t.state));
    if state == "receiving" || state == "sending" {
        return FileMenu {
            file_actions: false,
            note: Some(
                "Open, Show in folder and Send to… work once the file has finished.".to_string(),
            ),
        };
    }
    if i.direction == Direction::PcToPhone || state == "done" {
        return FileMenu {
            file_actions: true,
            note: None,
        };
    }
    FileMenu {
        file_actions: false,
        note: Some("This file did not arrive, so there is nothing to open.".to_string()),
    }
}

pub fn delivery_line(i: &FeedItem, connected: bool, state: &str) -> String {
    let who = i.from_device.as_deref().unwrap_or("the phone");
    match state {
        "offered" if connected => format!("Ready for {who} to download"),
        "offered" => format!("Waits until {who} opens sharebhai"),
        "sending" => format!("Sending to {who}"),
        "done" => format!("Sent to {who}"),
        _ => String::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipState {
    Waiting,
    Synced,
    Copied,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipRow {
    pub id: String,
    pub name: String,
    pub state: ClipState,
    pub here: bool,
}

pub fn clip_rows(
    item: &FeedItem,
    clips: &BTreeMap<String, BTreeMap<String, ClipState>>,
    devices: &[Device],
) -> Vec<ClipRow> {
    if item.direction != Direction::PcToPhone || item.file.is_some() {
        return Vec::new();
    }
    let Some(states) = clips.get(&item.id.to_string()) else {
        return Vec::new();
    };
    devices
        .iter()
        .filter_map(|d| {
            states.get(&d.id).map(|state| ClipRow {
                id: d.id.clone(),
                name: d.name.clone(),
                state: *state,
                here: d.connected,
            })
        })
        .collect()
}

pub fn clip_word(state: ClipState, here: bool) -> &'static str {
    match state {
        ClipState::Waiting if here => "Arriving",
        ClipState::Waiting => "Gets it when it opens",
        ClipState::Synced => "On the phone",
        ClipState::Copied => "Copied",
    }
}

pub fn clip_line(rows: &[ClipRow]) -> String {
    if rows.iter().all(|r| r.state == ClipState::Copied) {
        return String::new();
    }
    let names = |pick: &dyn Fn(&ClipRow) -> bool| {
        rows.iter()
            .filter(|r| pick(r))
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let groups = [
        ("Copied on ", names(&|r| r.state == ClipState::Copied), ""),
        ("On ", names(&|r| r.state == ClipState::Synced), ""),
        (
            "To ",
            names(&|r| r.state == ClipState::Waiting && r.here),
            " now",
        ),
        (
            "To ",
            names(&|r| r.state == ClipState::Waiting && !r.here),
            " on open",
        ),
    ];
    groups
        .iter()
        .filter(|(_, list, _)| !list.is_empty())
        .map(|(head, list, tail)| format!("{head}{list}{tail}"))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StripEmpty {
    pub face: BhaiState,
    pub heading: String,
    pub text: String,
    pub action: Option<EmptyAction>,
    pub action_label: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripEmptyInput {
    pub tab: StripTab,
    pub query: String,
    pub searching: bool,
    pub device_count: usize,
    pub filter: StripFilter,
}

pub fn strip_empty(i: &StripEmptyInput) -> StripEmpty {
    let q = js_trim(&i.query);
    let say = |face, heading: &str, text: &str, action, label: &str| StripEmpty {
        face,
        heading: heading.to_string(),
        text: text.to_string(),
        action,
        action_label: label.to_string(),
    };
    if !q.is_empty() && i.searching {
        return say(
            BhaiState::Rest,
            "Searching",
            "Looking through your history.",
            None,
            "",
        );
    }
    if !q.is_empty() {
        return say(
            BhaiState::Glance,
            &format!("Nothing matches \"{q}\""),
            "Try fewer words.",
            Some(EmptyAction::Clear),
            "Clear search",
        );
    }
    if i.filter != StripFilter::All {
        let what = if i.filter == StripFilter::Media {
            "photos or videos"
        } else {
            "files"
        };
        let heading = if i.tab == StripTab::Pinned {
            format!("No {what} pinned yet")
        } else {
            format!("No {what} yet")
        };
        return say(
            BhaiState::Rest,
            &heading,
            "Show all to see everything.",
            Some(EmptyAction::All),
            "Show all",
        );
    }
    if i.tab == StripTab::Pinned {
        return say(
            BhaiState::Rest,
            "Nothing pinned yet",
            "Use More on a card to pin it.",
            None,
            "",
        );
    }
    if i.device_count == 0 {
        return say(
            BhaiState::Sleepy,
            "Pair a phone to start sending",
            "Scan a code with its camera. It takes a minute.",
            Some(EmptyAction::Pair),
            "Add your phone",
        );
    }
    say(
        BhaiState::Rest,
        "Nothing shared yet",
        "Copy something on this PC, or send text from a paired phone.",
        None,
        "",
    )
}

pub struct StripInput<'a> {
    pub tab: StripTab,
    pub query: &'a str,
    pub filter: StripFilter,
    pub draft: &'a str,
    pub feed: &'a [FeedItem],
    pub server_items: Option<&'a [FeedItem]>,
    pub devices: &'a [Device],
    pub pending: &'a [PendingRequest],
    pub live: &'a Live,
    pub pinned_count: u32,
    pub show_bhai: bool,
    pub energy: BhaiEnergy,
    pub reduced_motion: bool,
    pub public_blocked: bool,
    pub search_focused: bool,
    pub now: i64,
}

fn filter_chips(selected: StripFilter) -> Vec<FilterChipView> {
    [
        (StripFilter::All, "All"),
        (StripFilter::Media, "Photos and videos"),
        (StripFilter::Files, "Files"),
    ]
    .into_iter()
    .map(|(filter, label)| FilterChipView {
        filter,
        label: label.to_string(),
        selected: filter == selected,
    })
    .collect()
}

pub fn strip_view(i: &StripInput) -> StripView {
    let section = if i.tab == StripTab::Pinned {
        Section::Pinned
    } else {
        Section::All
    };
    let filter = KindFilter::from(i.filter);
    let query = server_query(&section, i.query, filter);
    let list = match i.server_items {
        Some(items) => shelf_first(items),
        None if query.is_some() => Vec::new(),
        None => shelf_first(&local_list(i.feed, &section, filter, "")),
    };
    let searching = !js_trim(i.query).is_empty() && i.server_items.is_none();
    let ctx = CardContext {
        now: i.now,
        live: i.live,
        devices: i.devices,
    };
    let cards: Vec<_> = list.iter().map(|item| card_view(item, &ctx)).collect();
    let empty = cards.is_empty().then(|| {
        let e = strip_empty(&StripEmptyInput {
            tab: i.tab,
            query: i.query.to_string(),
            searching,
            device_count: i.devices.len(),
            filter: i.filter,
        });
        EmptyView {
            title: e.heading,
            sub: e.text,
            face: Some(e.face),
            action: e.action,
            action_label: (!e.action_label.is_empty()).then_some(e.action_label),
        }
    });
    let pairings = i
        .pending
        .iter()
        .filter_map(|request| {
            let peek = Peek::Pair {
                request_id: request.id.clone(),
            };
            peek_view(&PeekInput {
                peek: &peek,
                item: None,
                request: Some(request),
                to_clipboard: false,
                receive_dir: None,
                sending: None,
                copy: CopyState::Idle,
                error: None,
                busy: false,
                held: false,
                show_bhai: i.show_bhai,
                energy: i.energy,
                reduced_motion: i.reduced_motion,
                now: i.now,
            })
        })
        .collect();
    let devices = i
        .devices
        .iter()
        .map(|d| {
            let p = presence_of(d.connected, i.public_blocked);
            DeviceLineView {
                id: d.id.clone(),
                name: d.name.clone(),
                presence: match p.state {
                    PresenceState::Here => PresenceKind::Here,
                    PresenceState::Away => PresenceKind::Away,
                    PresenceState::Blocked => PresenceKind::Blocked,
                },
                label: p.label.to_string(),
            }
        })
        .collect();
    StripView {
        face: i
            .show_bhai
            .then(|| apply_energy(BhaiState::Rest, i.energy, i.reduced_motion)),
        tabs: vec![
            StripTabView {
                tab: StripTab::Recent,
                label: "Recent".to_string(),
                count: None,
            },
            StripTabView {
                tab: StripTab::Pinned,
                label: "Pinned".to_string(),
                count: Some(i.pinned_count),
            },
        ],
        tab: i.tab,
        query: i.query.to_string(),
        pairings,
        cards,
        empty,
        draft: i.draft.to_string(),
        filters: filter_chips(i.filter),
        devices,
        composer: !i.devices.is_empty(),
        public_fix: i.public_blocked,
        search_focused: i.search_focused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde_json::{Value, json};

    fn ids(list: Vec<FeedItem>) -> Value {
        json!(list.iter().map(|i| i.id).collect::<Vec<_>>())
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/strip.json"),
            |f, a| match f {
                "stripEmpty" => out(strip_empty(&arg(a, 0))),
                "localListIds" => ids(local_list(
                    &arg::<Vec<FeedItem>>(a, 0),
                    &arg(a, 1),
                    arg(a, 2),
                    &arg::<String>(a, 3),
                )),
                "serverQuery" => out(server_query(&arg(a, 0), &arg::<String>(a, 1), arg(a, 2))),
                "shelfFirstIds" => ids(shelf_first(&arg::<Vec<FeedItem>>(a, 0))),
                "matchesKind" => out(matches_kind(&arg(a, 0), arg(a, 1))),
                "progressOf" => out(progress_of(&arg(a, 0), &arg(a, 1))),
                "deliveryLine" => out(delivery_line(&arg(a, 0), arg(a, 1), &arg::<String>(a, 2))),
                "fileMenuOf" => out(file_menu_of(&arg(a, 0), &arg(a, 1))),
                "clipRows" => out(clip_rows(&arg(a, 0), &arg(a, 1), &arg::<Vec<Device>>(a, 2))),
                "clipWord" => out(clip_word(arg(a, 0), arg(a, 1))),
                "clipLine" => out(clip_line(&arg::<Vec<ClipRow>>(a, 0))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 79);
    }

    fn feed_item(id: u64, over: Value) -> FeedItem {
        let mut v = json!({"id": id, "direction": "phone->pc", "kind": "text", "text": format!("t{id}"), "createdAt": 1_800_000_000_000_i64, "fromDevice": "iPhone"});
        v.as_object_mut()
            .unwrap()
            .extend(over.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    fn device(id: &str, name: &str, connected: bool) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            connected,
            ..Device::default()
        }
    }

    fn view(
        tab: StripTab,
        query: &str,
        filter: StripFilter,
        feed: &[FeedItem],
        devices: &[Device],
    ) -> StripView {
        let live = Live::new();
        strip_view(&StripInput {
            tab,
            query,
            filter,
            draft: "",
            feed,
            server_items: None,
            devices,
            pending: &[],
            live: &live,
            pinned_count: 1,
            show_bhai: true,
            energy: BhaiEnergy::Lively,
            reduced_motion: false,
            public_blocked: false,
            search_focused: false,
            now: 1_800_000_000_000,
        })
    }

    #[test]
    fn the_strip_lists_cards_newest_first_with_the_shelf_on_top() {
        let feed = [
            feed_item(1, json!({})),
            feed_item(
                2,
                json!({"direction": "pc->phone", "kind": "file", "file": {"name": "a.jpg", "size": 10, "mime": "image/jpeg", "state": "shelf", "thumb": true}}),
            ),
            feed_item(3, json!({})),
        ];
        let v = view(
            StripTab::Recent,
            "",
            StripFilter::All,
            &feed,
            &[device("d1", "Pixel 8", true)],
        );
        let order: Vec<u64> = v.cards.iter().map(|c| c.item_id).collect();
        assert_eq!(order, vec![2, 3, 1]);
        assert!(v.empty.is_none());
        assert!(v.composer && !v.public_fix);
        assert_eq!(v.tabs[1].count, Some(1));
        assert_eq!(v.filters.iter().filter(|f| f.selected).count(), 1);
        assert_eq!(v.devices[0].label, "Here now");
    }

    #[test]
    fn an_empty_strip_says_why_and_offers_the_next_step() {
        let v = view(StripTab::Recent, "", StripFilter::All, &[], &[]);
        let e = v.empty.unwrap();
        assert_eq!(e.title, "Pair a phone to start sending");
        assert_eq!(e.face, Some(BhaiState::Sleepy));
        assert_eq!(e.action, Some(EmptyAction::Pair));
        assert_eq!(e.action_label.as_deref(), Some("Add your phone"));
        assert!(!v.composer);

        let v = view(
            StripTab::Recent,
            "milk",
            StripFilter::All,
            &[feed_item(1, json!({}))],
            &[device("d1", "Pixel 8", true)],
        );
        let e = v.empty.unwrap();
        assert_eq!(e.title, "Searching");
        assert!(v.cards.is_empty());
    }

    #[test]
    fn pinned_shows_only_pins_and_a_pending_phone_becomes_a_pairing_row() {
        let feed = [
            feed_item(1, json!({"pinned": true})),
            feed_item(2, json!({})),
        ];
        let live = Live::new();
        let pending = [PendingRequest {
            id: "r1".into(),
            device_name: "Pixel 8".into(),
            code: "4719".into(),
            created_at: 1,
        }];
        let v = strip_view(&StripInput {
            tab: StripTab::Pinned,
            query: "",
            filter: StripFilter::All,
            draft: "hi",
            feed: &feed,
            server_items: None,
            devices: &[],
            pending: &pending,
            live: &live,
            pinned_count: 1,
            show_bhai: false,
            energy: BhaiEnergy::Lively,
            reduced_motion: false,
            public_blocked: true,
            search_focused: false,
            now: 1_800_000_000_000,
        });
        assert_eq!(v.cards.len(), 1);
        assert_eq!(v.pairings.len(), 1);
        assert_eq!(v.face, None);
        assert_eq!(v.draft, "hi");
        assert!(v.public_fix);
    }
}
