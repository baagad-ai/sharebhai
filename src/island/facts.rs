use std::collections::BTreeMap;

use crate::core::facts::{
    BoardFacts, DeviceFacts, LanFacts, NoticeFacts, PcFacts, PickFacts, SendKind as FactsSendKind,
    SendOutcomeFacts,
};
use crate::core::{BhaiEnergy, PendingView, TransferView};

use super::arrival::Notice;
use super::input::{
    Device, FeedItem, PendingRequest, PickState, SendKind, SendOutcome, Transfer, TransferState,
};
use super::public;
use super::setup::SetupFacts;
use super::strip::{ClipState, ServerQuery};

#[derive(Clone, Debug)]
pub struct IslandFacts {
    pub devices: Vec<DeviceFacts>,
    pub pending: Vec<PendingView>,
    pub feed: Vec<FeedItem>,
    pub transfers: Vec<TransferView>,
    pub show_bhai: bool,
    pub bhai_energy: BhaiEnergy,
    pub last_wink_at: u64,
    pub setup_done: bool,
    pub lan_enabled: bool,
    pub phone_clipboard_to_pc: bool,
    pub send_outcome: SendOutcomeFacts,
    pub notice: NoticeFacts,
    pub lan: LanFacts,
    pub pick: Option<PickFacts>,
    pub receive_dir: String,
    pub private_skipped_at: u64,
    pub pinned_count: u32,
    pub clips: BTreeMap<String, BTreeMap<String, ClipState>>,
    pub boards: Vec<BoardFacts>,
}

impl IslandFacts {
    pub fn from_pc(pc: &PcFacts) -> Result<Self, serde_json::Error> {
        Ok(IslandFacts {
            devices: pc.devices.clone(),
            pending: pc.pending.clone(),
            feed: serde_json::from_value(pc.feed.value.clone())?,
            transfers: pc.transfers.clone(),
            show_bhai: pc.show_bhai,
            bhai_energy: pc.bhai_energy,
            last_wink_at: pc.last_wink_at,
            setup_done: pc.setup_done,
            lan_enabled: pc.lan_enabled,
            phone_clipboard_to_pc: pc.phone_clipboard_to_pc,
            send_outcome: pc.send_outcome.clone(),
            notice: pc.notice.clone(),
            lan: pc.lan.clone(),
            pick: pc.pick.clone(),
            receive_dir: pc.receive_dir.clone(),
            private_skipped_at: pc.private_skipped_at,
            pinned_count: u32::try_from(pc.history_counts.pinned).unwrap_or(u32::MAX),
            clips: pc
                .clips
                .iter()
                .map(|(id, states)| {
                    (
                        id.to_string(),
                        states
                            .iter()
                            .map(|(device, state)| (device.clone(), ClipState::from(*state)))
                            .collect(),
                    )
                })
                .collect(),
            boards: pc.boards.clone(),
        })
    }

    pub fn devices_input(&self) -> Vec<Device> {
        self.devices.iter().map(Device::from).collect()
    }

    pub fn pending_input(&self) -> Vec<PendingRequest> {
        self.pending.iter().map(PendingRequest::from).collect()
    }

    pub fn transfers_input(&self) -> Result<Vec<Transfer>, UnknownTransferState> {
        self.transfers.iter().map(Transfer::try_from).collect()
    }

    pub fn send_outcome_input(&self) -> SendOutcome {
        SendOutcome::from(&self.send_outcome)
    }

    pub fn pick_input(&self) -> Option<PickState> {
        self.pick.as_ref().map(PickState::from)
    }

    pub fn notice_input(&self) -> Notice {
        Notice {
            id: self.notice.id,
            text: self.notice.text.clone(),
        }
    }

    pub fn lan_input(&self) -> public::LanFacts {
        public::LanFacts {
            open: self.lan.open,
            public_blocked: self.lan.public_blocked,
        }
    }

    pub fn setup_input(&self) -> SetupFacts {
        SetupFacts {
            setup_done: self.setup_done,
            devices: self.devices_input(),
        }
    }
}

impl From<crate::core::ClipState> for ClipState {
    fn from(state: crate::core::ClipState) -> Self {
        match state {
            crate::core::ClipState::Waiting => ClipState::Waiting,
            crate::core::ClipState::Synced => ClipState::Synced,
            crate::core::ClipState::Copied => ClipState::Copied,
        }
    }
}

pub const STRIP_PAGE: usize = 100;

#[derive(Debug)]
pub enum StripItemsError {
    Store(crate::core::CoreError),
    Shape(serde_json::Error),
}

impl crate::core::Core {
    pub fn island_strip_items(&self, q: &ServerQuery) -> Result<Vec<FeedItem>, StripItemsError> {
        let found = self
            .search_items(&crate::store::Query {
                q: Some(q.q.clone()),
                board: q.board.clone(),
                pinned_only: q.pinned.unwrap_or(false),
                before: None,
                limit: STRIP_PAGE,
                filter: q.filter.clone(),
            })
            .map_err(StripItemsError::Store)?;
        found
            .iter()
            .map(|item| {
                serde_json::to_value(item)
                    .and_then(serde_json::from_value)
                    .map_err(StripItemsError::Shape)
            })
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownTransferState(pub String);

impl std::fmt::Display for UnknownTransferState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown transfer state {:?}", self.0)
    }
}

impl std::error::Error for UnknownTransferState {}

impl From<&DeviceFacts> for Device {
    fn from(d: &DeviceFacts) -> Self {
        Device {
            id: d.id.clone(),
            name: d.name.clone(),
            connected_at: d.connected_at as i64,
            secure: d.secure,
            connected: d.connected,
        }
    }
}

impl From<&PendingView> for PendingRequest {
    fn from(p: &PendingView) -> Self {
        PendingRequest {
            id: p.id.clone(),
            device_name: p.device_name.clone(),
            code: p.code.clone(),
            created_at: p.created_at as i64,
        }
    }
}

impl TryFrom<&TransferView> for Transfer {
    type Error = UnknownTransferState;

    fn try_from(t: &TransferView) -> Result<Self, Self::Error> {
        let state = match t.state {
            "receiving" => TransferState::Receiving,
            "sending" => TransferState::Sending,
            "offered" => TransferState::Offered,
            "done" => TransferState::Done,
            "failed" => TransferState::Failed,
            "cancelled" => TransferState::Cancelled,
            other => return Err(UnknownTransferState(other.to_string())),
        };
        Ok(Transfer {
            id: t.id,
            device_id: t.device_id.clone(),
            direction: match t.direction {
                crate::core::Direction::PhoneToPc => super::input::Direction::PhoneToPc,
                crate::core::Direction::PcToPhone => super::input::Direction::PcToPhone,
            },
            name: t.name.clone(),
            size: t.size,
            done: t.done,
            state,
            error: t.error.clone(),
        })
    }
}

impl From<&SendOutcomeFacts> for SendOutcome {
    fn from(o: &SendOutcomeFacts) -> Self {
        SendOutcome {
            id: o.id,
            kind: match o.kind {
                FactsSendKind::None => SendKind::None,
                FactsSendKind::Sent => SendKind::Sent,
                FactsSendKind::Failed => SendKind::Failed,
            },
            text: o.text.clone(),
            item_id: o.item_id,
        }
    }
}

impl From<&PickFacts> for PickState {
    fn from(p: &PickFacts) -> Self {
        PickState {
            count: p.count as u32,
            name: p.name.clone(),
            folders: p.folders as u32,
            errors: p.errors.as_ref().map(|e| {
                e.iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect::<BTreeMap<_, _>>()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::snapshot_oracle::{load, loaded_core};
    use crate::island::capsule::{CapsuleInput, capsule_view};
    use sharebhai_island_model::{Lead, Right};

    #[test]
    fn a_loaded_core_gives_typed_facts() {
        let (c, dir) = loaded_core("island-facts");
        load(&c, &dir);
        let f = c.island_facts();
        assert_eq!(f.devices.len(), 2);
        assert_eq!(f.pending.len(), 1);
        assert_eq!(f.transfers.len(), 2);
        assert!(f.feed.len() >= 5);
        assert_eq!(f.notice.id, 1);
        assert!(f.lan.open);
        assert!(f.pick.is_some());
        assert!(f.receive_dir.ends_with("received"));
        assert!(f.show_bhai);
        assert!(!f.setup_done);
    }

    #[test]
    fn the_facts_and_the_snapshot_come_from_the_same_data() {
        let (c, dir) = loaded_core("island-same");
        load(&c, &dir);
        let pc = c.pc_facts();
        let f = IslandFacts::from_pc(&pc).unwrap();
        let snap = serde_json::to_value(&pc).unwrap();
        assert_eq!(snap["devices"].as_array().unwrap().len(), f.devices.len());
        assert_eq!(snap["feed"].as_array().unwrap().len(), f.feed.len());
        assert_eq!(snap["feed"][0]["id"], f.feed[0].id);
        assert_eq!(snap["notice"]["text"], f.notice.text);
    }

    #[test]
    fn the_facts_convert_into_the_logic_input_types() {
        let (c, dir) = loaded_core("island-input");
        load(&c, &dir);
        let f = c.island_facts();
        let devices = f.devices_input();
        assert_eq!(
            devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            ["Pixel 8", "iPhone"]
        );
        assert!(devices[1].secure);
        let pending = f.pending_input();
        assert_eq!(pending[0].device_name, "Galaxy");
        assert_eq!(pending[0].code.len(), 4);
        let transfers = f.transfers_input().unwrap();
        assert!(transfers.iter().all(Transfer::is_moving));
        assert_eq!(transfers[1].done, 1_000);
        assert_eq!(f.send_outcome_input().kind, SendKind::None);
        let pick = f.pick_input().unwrap();
        assert_eq!((pick.count, pick.folders), (1, 1));
        assert_eq!(pick.name, "shelf.txt");
        assert_eq!(f.notice_input().text, "Sending report.pdf to Pixel 8");
        assert!(!f.lan_input().public_blocked);
        let setup = f.setup_input();
        assert!(!setup.setup_done);
        assert_eq!(setup.devices.len(), 2);
        assert!(
            f.feed
                .iter()
                .any(|i| i.file.as_ref().is_some_and(|x| x.state == "shelf"))
        );
        assert!(f.feed.iter().any(|i| i.text == "https://example.com/a?b=1"));
    }

    #[test]
    fn the_strip_facts_carry_the_pin_count_the_clips_and_the_boards() {
        let (c, dir) = loaded_core("island-strip-facts");
        load(&c, &dir);
        let first = c.island_facts().feed[0].id;
        c.pin(&[first], true).unwrap();
        let pc = c.pc_facts();
        let f = IslandFacts::from_pc(&pc).unwrap();
        assert_eq!(f.pinned_count, 1);
        assert_eq!(f.clips.len(), pc.clips.len());
        assert_eq!(f.boards, pc.boards);
        assert!(f.feed.iter().any(|i| i.id == first && i.pinned));
    }

    #[test]
    fn a_strip_query_reads_history_from_the_store_as_feed_items() {
        let (c, dir) = loaded_core("island-strip-items");
        load(&c, &dir);
        let all = c
            .island_strip_items(&ServerQuery {
                q: String::new(),
                board: None,
                pinned: None,
                filter: None,
            })
            .unwrap();
        assert!(all.len() >= 5);
        assert!(all.windows(2).all(|w| w[0].id > w[1].id));
        let files = c
            .island_strip_items(&ServerQuery {
                q: String::new(),
                board: None,
                pinned: None,
                filter: Some("files".into()),
            })
            .unwrap();
        assert!(!files.is_empty());
        assert!(files.iter().all(|i| i.file.is_some()));
        let pinned = c
            .island_strip_items(&ServerQuery {
                q: String::new(),
                board: None,
                pinned: Some(true),
                filter: None,
            })
            .unwrap();
        assert!(pinned.is_empty());
        c.pin(&[all[0].id], true).unwrap();
        let pinned = c
            .island_strip_items(&ServerQuery {
                q: String::new(),
                board: None,
                pinned: Some(true),
                filter: None,
            })
            .unwrap();
        assert_eq!(
            pinned.iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![all[0].id]
        );
    }

    #[test]
    fn an_unknown_transfer_state_is_an_error_not_a_guess() {
        let view = TransferView {
            id: 1,
            device_id: "d".into(),
            direction: crate::core::Direction::PhoneToPc,
            name: "a".into(),
            size: 1,
            done: 0,
            state: "paused",
            error: None,
        };
        assert_eq!(
            Transfer::try_from(&view),
            Err(UnknownTransferState("paused".into()))
        );
    }

    #[test]
    fn the_capsule_built_from_the_facts_shows_the_moving_files() {
        let (c, dir) = loaded_core("island-capsule");
        load(&c, &dir);
        let f = c.island_facts();
        let input = CapsuleInput {
            loaded: true,
            live: true,
            sharing_on: true,
            devices: f.devices_input(),
            show_bhai: f.show_bhai,
            energy: f.bhai_energy,
            reduced_motion: false,
            blink: false,
            moving: f.transfers_input().unwrap(),
            pending_names: f.pending.iter().map(|p| p.device_name.clone()).collect(),
            failed: None,
            reaction: None,
            glance: None,
            notice: None,
            last: f.feed.last().cloned(),
            public_blocked: false,
        };
        let busy = capsule_view(&CapsuleInput {
            pending_names: vec![],
            ..input.clone()
        });
        assert!(matches!(busy.lead, Lead::Bhai { .. }));
        assert_eq!(busy.right, Right::Pct);
        assert_eq!(busy.text, "2 files moving");
        assert_eq!(capsule_view(&input).text, "Galaxy wants to connect");
    }
}
