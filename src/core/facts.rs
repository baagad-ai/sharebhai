use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::Serialize;

use super::*;
use crate::store::Counts;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceFacts {
    pub connected: bool,
    pub connected_at: u64,
    pub id: String,
    pub name: String,
    pub name_auto: bool,
    pub secure: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SendKind {
    None,
    Sent,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendOutcomeFacts {
    pub id: u64,
    pub item_id: Option<u64>,
    pub kind: SendKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanFacts {
    pub bound: bool,
    pub error: Option<String>,
    pub open: bool,
    pub public: bool,
    pub public_blocked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NoticeFacts {
    pub id: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PickFacts {
    pub count: usize,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "sorted_errors"
    )]
    pub errors: Option<HashMap<String, String>>,
    pub folders: usize,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BoardFacts {
    pub count: u64,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcFacts {
    pub bhai_energy: BhaiEnergy,
    pub boards: Vec<BoardFacts>,
    #[serde(serialize_with = "sorted_clips")]
    pub clips: BTreeMap<u64, HashMap<String, ClipState>>,
    pub devices: Vec<DeviceFacts>,
    pub explorer_menu: bool,
    #[serde(serialize_with = "feed_json")]
    pub feed: Arc<Feed>,
    pub history_counts: Counts,
    pub history_rev: u64,
    pub https_url: Option<String>,
    pub lan: LanFacts,
    pub lan_enabled: bool,
    pub lan_url: String,
    pub last_tip_at: u64,
    pub last_wink_at: u64,
    pub max_file_bytes: u64,
    pub notice: NoticeFacts,
    pub pair_url: String,
    pub pairing_expires_at: u64,
    pub pc_clipboard_push: bool,
    pub pending: Vec<PendingView>,
    pub phone_clipboard_to_pc: bool,
    pub pick: Option<PickFacts>,
    pub private_skipped_at: u64,
    pub receive_dir: String,
    pub retention_count: u32,
    pub retention_days: u32,
    pub rotating_line: RotatingLine,
    pub send_outcome: SendOutcomeFacts,
    pub server_warnings: Vec<String>,
    pub setting_errors: BTreeMap<String, String>,
    pub setup_done: bool,
    pub show_bhai: bool,
    pub start_with_windows: bool,
    pub today_count: u64,
    #[serde(serialize_with = "sorted_transfers")]
    pub transfers: Vec<TransferView>,
}

/// The newest items as a value (for the island) and as the JSON text the page
/// gets, written once per change to history.
#[derive(Debug)]
pub struct Feed {
    pub value: serde_json::Value,
    raw: Box<serde_json::value::RawValue>,
}

impl Feed {
    pub fn new(value: serde_json::Value) -> Feed {
        let raw = serde_json::value::to_raw_value(&value).expect("a JSON value is valid JSON");
        Feed { value, raw }
    }
}

fn feed_json<S: serde::Serializer>(feed: &Arc<Feed>, s: S) -> Result<S::Ok, S::Error> {
    feed.raw.serialize(s)
}

fn sorted_errors<S: serde::Serializer>(
    errors: &Option<HashMap<String, String>>,
    s: S,
) -> Result<S::Ok, S::Error> {
    errors
        .as_ref()
        .map(|e| e.iter().collect::<BTreeMap<_, _>>())
        .serialize(s)
}

fn sorted_clips<S: serde::Serializer>(
    clips: &BTreeMap<u64, HashMap<String, ClipState>>,
    s: S,
) -> Result<S::Ok, S::Error> {
    clips
        .iter()
        .map(|(id, states)| (id.to_string(), states.iter().collect::<BTreeMap<_, _>>()))
        .collect::<BTreeMap<_, _>>()
        .serialize(s)
}

struct SortedTransfer<'a>(&'a TransferView);

impl Serialize for SortedTransfer<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let t = self.0;
        let mut o = s.serialize_struct("TransferView", 8)?;
        o.serialize_field("deviceId", &t.device_id)?;
        o.serialize_field("direction", &t.direction)?;
        o.serialize_field("done", &t.done)?;
        if let Some(e) = &t.error {
            o.serialize_field("error", e)?;
        }
        o.serialize_field("id", &t.id)?;
        o.serialize_field("name", &t.name)?;
        o.serialize_field("size", &t.size)?;
        o.serialize_field("state", &t.state)?;
        o.end()
    }
}

fn sorted_transfers<S: serde::Serializer>(
    transfers: &[TransferView],
    s: S,
) -> Result<S::Ok, S::Error> {
    s.collect_seq(transfers.iter().map(SortedTransfer))
}

impl Core {
    fn overview_since(&self, now: u64) -> u64 {
        local_midnight_ms(now, crate::shell::utc_offset_minutes())
    }

    pub fn pc_facts(&self) -> PcFacts {
        let now = now_ms();
        let overview = self.store.overview(MAX_FEED, self.overview_since(now));
        self.pc_facts_with(now, &overview)
    }

    pub fn snapshot_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&self.pc_facts()).expect("the PC facts serialise")
    }

    pub fn snapshot_bytes_if_cached(&self) -> Option<Vec<u8>> {
        let now = now_ms();
        let overview = self
            .store
            .overview_if_cached(MAX_FEED, self.overview_since(now))?;
        Some(
            serde_json::to_vec(&self.pc_facts_with(now, &overview))
                .expect("the PC facts serialise"),
        )
    }

    fn pc_facts_with(&self, now: u64, overview: &crate::store::Overview) -> PcFacts {
        let g = self.lock();
        let mut pending: Vec<PendingView> = g
            .requests
            .iter()
            .filter(|(_, r)| r.state == ReqState::Pending && now < r.created_at + REQUEST_TTL_MS)
            .map(|(id, r)| PendingView {
                id: id.clone(),
                device_name: r.device_name.clone(),
                code: r.code.clone(),
                created_at: r.created_at,
            })
            .collect();
        pending.sort_by_key(|p| p.created_at);
        let mut devices: Vec<DeviceFacts> = g
            .sessions
            .values()
            .map(|d| DeviceFacts {
                id: d.id.clone(),
                name: d.name.clone(),
                connected_at: d.connected_at,
                secure: g
                    .last_origin
                    .get(&d.id)
                    .is_some_and(|o| o.starts_with("https://")),
                name_auto: d.name_auto,
                connected: self.is_connected(&d.id),
            })
            .collect();
        devices.sort_by_key(|d| (d.connected_at, d.name.clone()));
        let settings = g.settings;
        let expires = g.pairing.expires_at;
        let rev = g.rev;
        let private_skip = g.private_skip_at;
        let notice = g.notice.clone();
        let lan = g.lan.clone();
        let (public_now, public_blocked) = (g.public_now, g.public_blocked);
        let clips = g.clips.clone();
        let setting_errors = g
            .setting_errors
            .iter()
            .map(|(k, v)| (k.json_key().to_string(), v.clone()))
            .collect();
        let send = g.send_result.clone();
        drop(g);
        PcFacts {
            lan_url: self.shown_lan_url(),
            pair_url: self.pair_url(),
            pairing_expires_at: expires,
            pending,
            devices,
            feed: overview.feed.clone(),
            pc_clipboard_push: settings.pc_clipboard_push,
            clips,
            phone_clipboard_to_pc: settings.phone_clipboard_to_pc,
            retention_days: settings.retention_days,
            retention_count: settings.retention_count,
            max_file_bytes: settings.max_file_bytes,
            explorer_menu: settings.explorer_menu,
            start_with_windows: settings.start_with_windows,
            setup_done: settings.setup_done,
            lan_enabled: settings.lan_enabled,
            show_bhai: settings.show_bhai,
            bhai_energy: settings.bhai_energy,
            rotating_line: settings.rotating_line,
            last_wink_at: settings.last_wink_at,
            last_tip_at: settings.last_tip_at,
            today_count: overview.today,
            setting_errors,
            send_outcome: SendOutcomeFacts {
                id: send.id,
                kind: match (send.id, send.failed) {
                    (0, _) => SendKind::None,
                    (_, true) => SendKind::Failed,
                    (_, false) => SendKind::Sent,
                },
                text: send.text,
                item_id: send.item,
            },
            lan: LanFacts {
                open: lan.0,
                bound: lan.1,
                error: lan.2,
                public: public_now,
                public_blocked,
            },
            notice: NoticeFacts {
                id: notice.0,
                text: notice.1,
            },
            pick: self.pick_facts(),
            receive_dir: self.receive_dir().to_string_lossy().into_owned(),
            transfers: self.active_transfers(),
            history_rev: rev,
            history_counts: overview.counts,
            boards: overview
                .boards
                .iter()
                .map(|(name, count)| BoardFacts {
                    name: name.clone(),
                    count: *count,
                })
                .collect(),
            private_skipped_at: private_skip,
            https_url: self.https_url(),
            server_warnings: self.warnings(),
        }
    }

    pub fn island_facts(&self) -> crate::island::facts::IslandFacts {
        crate::island::facts::IslandFacts::from_pc(&self.pc_facts())
            .expect("the feed the store hands out fits the island feed type")
    }

    pub fn snapshot(&self) -> serde_json::Value {
        serde_json::from_slice(&self.snapshot_bytes()).expect("the snapshot is JSON")
    }
}
