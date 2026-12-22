use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sharebhai_island_model::{BhaiState, CapsuleView, IconName, Lead, Right, Tone};

use super::bhai::{BhaiEnergy, BhaiFlags, apply_energy, may_wink, resolve_bhai};
use super::input::{Device, Direction, FeedItem, SendKind, SendOutcome, Transfer, percent};
use super::link::{is_link, link_parts};
use super::public::PUBLIC_CAPSULE;

pub const CONNECTING: &str = "Connecting";
pub const RECONNECTING: &str = "Reconnecting";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReactionState {
    Happy,
    Wink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glance {
    pub text: String,
    #[serde(default)]
    pub em: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub state: ReactionState,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failed {
    pub text: String,
    pub item_id: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsuleInput {
    pub loaded: bool,
    pub live: bool,
    pub sharing_on: bool,
    pub devices: Vec<Device>,
    pub show_bhai: bool,
    pub energy: BhaiEnergy,
    pub reduced_motion: bool,
    pub blink: bool,
    pub moving: Vec<Transfer>,
    pub pending_names: Vec<String>,
    pub failed: Option<Failed>,
    pub reaction: Option<Reaction>,
    pub glance: Option<Glance>,
    #[serde(default)]
    pub notice: Option<String>,
    pub last: Option<FeedItem>,
    pub public_blocked: bool,
}

fn media_word(mime: &str) -> &'static str {
    if mime.starts_with("image/") {
        "Photo"
    } else if mime.starts_with("video/") {
        "Video"
    } else {
        "File"
    }
}

pub fn kind_word(item: &FeedItem) -> &'static str {
    match &item.file {
        Some(file) => media_word(&file.mime),
        None if is_link(&item.text) => "Link",
        None => "Text",
    }
}

pub fn item_label(item: &FeedItem) -> String {
    let word = kind_word(item);
    match (item.direction, item.from_device.as_deref()) {
        (Direction::PhoneToPc, who) => format!("{word} from {}", who.unwrap_or("a phone")),
        (Direction::PcToPhone, Some(who)) => format!("{word} to {who}"),
        (Direction::PcToPhone, None) => format!("{word} from this PC"),
    }
}

fn item_icon(item: &FeedItem) -> IconName {
    match &item.file {
        Some(file) if file.mime.starts_with("image/") => IconName::Image,
        Some(file) if file.mime.starts_with("video/") => IconName::Video,
        Some(_) => IconName::File,
        None if is_link(&item.text) => IconName::Link,
        None => IconName::Text,
    }
}

pub fn item_content(item: &FeedItem) -> String {
    match &item.file {
        Some(file) => file.name.clone(),
        None => {
            let parts = link_parts(&item.text);
            format!("{}{}", parts.host, parts.rest)
        }
    }
}

fn plain_icon(state: BhaiState, last: Option<&FeedItem>) -> IconName {
    match state {
        BhaiState::Worried => IconName::Alert,
        BhaiState::Surprised => IconName::Phone,
        BhaiState::Busy => last.map_or(IconName::File, item_icon),
        BhaiState::Happy | BhaiState::Wink => IconName::Check,
        _ => last.map_or(IconName::Phone, item_icon),
    }
}

pub fn capsule_view(i: &CapsuleInput) -> CapsuleView {
    let phone_connected = i.devices.iter().any(|d| d.connected);
    let moving: &[Transfer] = if i.live { &i.moving } else { &[] };
    let here = |state: BhaiState| -> Lead {
        if i.show_bhai {
            Lead::Bhai {
                state: apply_energy(state, i.energy, i.reduced_motion),
            }
        } else {
            Lead::Icon {
                name: plain_icon(state, i.last.as_ref()),
            }
        }
    };
    let base = |state: BhaiState, text: String, tone: Tone, right: Right| CapsuleView {
        lead: here(state),
        text,
        em: None,
        tone,
        right,
        pct: None,
        phones: 0,
        transfer: false,
        error: false,
    };

    if !i.loaded {
        return base(BhaiState::Sleepy, CONNECTING.into(), Tone::Dim, Right::None);
    }
    if !i.live {
        return base(
            BhaiState::Sleepy,
            RECONNECTING.into(),
            Tone::Dim,
            Right::None,
        );
    }

    let state = resolve_bhai(BhaiFlags {
        error: i.failed.is_some(),
        surprised: !i.pending_names.is_empty(),
        busy: !moving.is_empty(),
        happy: i
            .reaction
            .as_ref()
            .is_some_and(|r| r.state == ReactionState::Happy),
        wink: i
            .reaction
            .as_ref()
            .is_some_and(|r| r.state == ReactionState::Wink),
        glance: i.glance.is_some(),
        listening: false,
        phone_connected,
        sharing_on: i.sharing_on,
    });

    if let Some(failed) = &i.failed {
        return CapsuleView {
            error: true,
            ..base(state, failed.text.clone(), Tone::Bad, Right::Retry)
        };
    }
    if let Some(first) = i.pending_names.first() {
        return base(
            state,
            format!("{first} wants to connect"),
            Tone::Normal,
            Right::None,
        );
    }
    if !moving.is_empty() {
        let total: f64 = moving
            .iter()
            .map(|t| f64::from(percent(t.done, t.size)))
            .sum();
        let done = total / moving.len() as f64;
        let text = if moving.len() > 1 {
            format!("{} files moving", moving.len())
        } else {
            moving[0].name.clone()
        };
        return CapsuleView {
            pct: Some(done.floor() as u8),
            transfer: true,
            ..base(BhaiState::Busy, text, Tone::Normal, Right::Pct)
        };
    }
    if let Some(reaction) = &i.reaction {
        return base(state, reaction.text.clone(), Tone::Normal, Right::None);
    }
    if i.public_blocked {
        return base(
            BhaiState::Worried,
            PUBLIC_CAPSULE.into(),
            Tone::Warn,
            Right::Fix,
        );
    }
    if let Some(glance) = &i.glance {
        return CapsuleView {
            em: glance.em.clone(),
            ..base(state, glance.text.clone(), Tone::Normal, Right::None)
        };
    }
    if let Some(notice) = i.notice.as_ref().filter(|n| !n.is_empty()) {
        let shown = if state == BhaiState::Sleepy {
            BhaiState::Sleepy
        } else {
            BhaiState::Rest
        };
        return base(shown, notice.clone(), Tone::Dim, Right::None);
    }
    let blinking = i.blink && state == BhaiState::Rest;
    CapsuleView {
        phones: i.devices.iter().filter(|d| d.connected).count() as u32,
        ..base(
            if blinking { BhaiState::Blink } else { state },
            String::new(),
            Tone::Normal,
            Right::None,
        )
    }
}

pub fn send_reaction(outcome: &SendOutcome, seen_id: u64) -> Option<Reaction> {
    (outcome.kind == SendKind::Sent && outcome.id > seen_id).then(|| Reaction {
        state: ReactionState::Happy,
        text: outcome.text.clone(),
    })
}

pub fn failed_send(outcome: &SendOutcome, feed: &[FeedItem]) -> Option<Failed> {
    if outcome.kind != SendKind::Failed {
        return None;
    }
    let id = outcome.item_id?;
    let item = feed.iter().find(|f| f.id == id)?;
    item.file
        .as_ref()
        .is_some_and(|f| f.state == "failed")
        .then(|| Failed {
            text: outcome.text.clone(),
            item_id: id,
        })
}

pub fn paired_reaction(
    known: &HashSet<String>,
    devices: &[Device],
    last_wink_at: i64,
    previous: Option<BhaiState>,
    now: i64,
) -> Option<Reaction> {
    let fresh = devices.iter().rfind(|d| !known.contains(&d.id))?;
    let wink = may_wink((last_wink_at > 0).then_some(last_wink_at), previous, now);
    Some(Reaction {
        state: if wink {
            ReactionState::Wink
        } else {
            ReactionState::Happy
        },
        text: format!("{} is connected", fresh.name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/capsule.json"),
            |f, a| match f {
                "capsuleView" => out(capsule_view(&arg(a, 0))),
                "itemLabel" => out(item_label(&arg(a, 0))),
                "itemContent" => out(item_content(&arg(a, 0))),
                "linkParts" => out(link_parts(&arg::<String>(a, 0))),
                "isLink" => out(is_link(&arg::<String>(a, 0))),
                "sendReaction" => out(send_reaction(&arg(a, 0), arg(a, 1))),
                "failedSend" => out(failed_send(&arg(a, 0), &arg::<Vec<FeedItem>>(a, 1))),
                "pairedReaction" => out(paired_reaction(
                    &arg::<HashSet<String>>(a, 0),
                    &arg::<Vec<Device>>(a, 1),
                    arg(a, 2),
                    arg(a, 3),
                    arg(a, 4),
                )),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 84);
    }
}
