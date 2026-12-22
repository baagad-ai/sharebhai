use serde::{Deserialize, Serialize};
use sharebhai_island_model::{CardAction, CardLink, CardView, IconName, TargetTone};

use super::input::{Device, Direction, FeedItem};
use super::link::{is_link, link_parts};
use super::peek::{fmt_bytes, size_progress};
use super::strip::{
    Live, delivery_line, file_menu_of, is_media, is_shelved, progress_of, transfer_state_word,
};
use super::time::ago;

pub struct CardContext<'a> {
    pub now: i64,
    pub live: &'a Live,
    pub devices: &'a [Device],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyOutcome {
    Idle,
    Ok,
    Fail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CardKind {
    Text,
    Link,
    Photo,
    Video,
    File,
}

impl CardKind {
    pub fn word(self) -> &'static str {
        match self {
            CardKind::Text => "Text",
            CardKind::Link => "Link",
            CardKind::Photo => "Photo",
            CardKind::Video => "Video",
            CardKind::File => "File",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmCopy {
    pub question: String,
    pub detail: String,
    pub safe_label: String,
    pub risky_label: String,
}

pub fn state_of(item: &FeedItem, live: &Live) -> String {
    live.get(&item.id)
        .map(|t| transfer_state_word(t.state).to_string())
        .or_else(|| item.file.as_ref().map(|f| f.state.clone()))
        .unwrap_or_default()
}

pub fn is_failed(item: &FeedItem, live: &Live) -> bool {
    state_of(item, live) == "failed"
}

pub fn card_actions_for(item: &FeedItem, live: &Live) -> Vec<CardAction> {
    if is_shelved(item) {
        return vec![CardAction::SendTo, CardAction::Remove];
    }
    if item.file.is_none() {
        return vec![CardAction::Copy, CardAction::More];
    }
    match state_of(item, live).as_str() {
        "receiving" | "sending" => vec![CardAction::Cancel, CardAction::More],
        "done" => vec![CardAction::View, CardAction::More],
        "failed" if item.direction == Direction::PcToPhone => {
            vec![CardAction::Retry, CardAction::More]
        }
        _ => vec![CardAction::More],
    }
}

pub fn copy_status(outcome: CopyOutcome) -> &'static str {
    if outcome == CopyOutcome::Fail {
        "Could not copy. Select the text and press Ctrl+C."
    } else {
        ""
    }
}

pub fn delete_copy(item: &FeedItem) -> ConfirmCopy {
    let (question, detail) = match &item.file {
        Some(f) => (
            format!("Delete {}?", f.name),
            "Removes it from history only. Files stay where they are on this PC.".to_string(),
        ),
        None => (
            "Delete this item?".to_string(),
            "Removes it from history.".to_string(),
        ),
    };
    ConfirmCopy {
        question,
        detail,
        safe_label: "Keep it".to_string(),
        risky_label: "Yes, delete".to_string(),
    }
}

pub fn bulk_delete_copy(n: u32) -> ConfirmCopy {
    ConfirmCopy {
        question: format!("Delete {n} items from history?"),
        detail: "Files stay on this PC.".to_string(),
        safe_label: "Keep".to_string(),
        risky_label: format!("Yes, delete {n}"),
    }
}

pub fn sender_of(item: &FeedItem) -> String {
    match item.direction {
        Direction::PhoneToPc => item
            .from_device
            .clone()
            .unwrap_or_else(|| "A phone".to_string()),
        Direction::PcToPhone => "This PC".to_string(),
    }
}

pub fn kind_label(item: &FeedItem) -> CardKind {
    match &item.file {
        Some(f) if f.mime.starts_with("image/") => CardKind::Photo,
        Some(f) if f.mime.starts_with("video/") => CardKind::Video,
        Some(_) => CardKind::File,
        None if is_link(&item.text) => CardKind::Link,
        None => CardKind::Text,
    }
}

pub fn kind_icon(item: &FeedItem) -> IconName {
    match kind_label(item) {
        CardKind::Photo => IconName::Image,
        CardKind::Video => IconName::Video,
        CardKind::File => IconName::File,
        CardKind::Link => IconName::Link,
        CardKind::Text => IconName::Text,
    }
}

pub fn failed_line(item: &FeedItem) -> String {
    let name = item.file.as_ref().map_or("this item", |f| f.name.as_str());
    if item.direction == Direction::PcToPhone {
        format!("Couldn't send {name}")
    } else {
        format!("Couldn't receive {name}. Ask the phone to send it again.")
    }
}

pub fn transition_line(before: Option<&str>, after: &str, item: &FeedItem) -> String {
    let Some(before) = before.filter(|b| !b.is_empty() && *b != after) else {
        return String::new();
    };
    let name = item.file.as_ref().map_or("this item", |f| f.name.as_str());
    if after == "failed" {
        return failed_line(item);
    }
    match (before, after) {
        (_, "receiving") => format!("Receiving {name}"),
        (_, "sending") => format!("Sending {name}"),
        ("receiving", "done") => format!("Received {name}"),
        ("sending", "done") => format!("Sent {name}"),
        _ => String::new(),
    }
}

pub fn name_in_row(item: &FeedItem) -> bool {
    item.file
        .as_ref()
        .is_some_and(|f| is_shelved(item) || !is_media(&f.mime))
}

fn utf16_prefix(text: &str, units: usize) -> String {
    let all: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&all[..units.min(all.len())])
}

pub fn pick_label(item: &FeedItem) -> String {
    let name = item.file.as_ref().map_or(item.text.as_str(), |f| &f.name);
    format!("Select {}", utf16_prefix(name, 40))
}

pub fn ext_of(name: &str) -> String {
    if !name.contains('.') {
        return String::new();
    }
    let last = name.rsplit('.').next().unwrap_or_default();
    utf16_prefix(last, 5).to_uppercase()
}

fn join_parts(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn card_meta(item: &FeedItem, ctx: &CardContext) -> String {
    let board = item.board.clone().unwrap_or_default();
    let Some(file) = &item.file else {
        let head = if item.direction == Direction::PhoneToPc {
            format!("From {}", sender_of(item))
        } else {
            "From this PC".to_string()
        };
        return join_parts(&[format!("{head} · {}", ago(item.created_at, ctx.now)), board]);
    };
    let state = state_of(item, ctx.live);
    let device = ctx
        .devices
        .iter()
        .find(|d| item.device_id.as_deref() == Some(d.id.as_str()));
    let other = item
        .from_device
        .clone()
        .or_else(|| device.map(|d| d.name.clone()))
        .unwrap_or_else(|| "a phone".to_string());
    if state == "receiving" || state == "sending" {
        let p = progress_of(item, ctx.live);
        let dir = if state == "sending" {
            format!("To {other}")
        } else {
            format!("From {other}")
        };
        return join_parts(&[format!("{dir} · {}", size_progress(p.done, p.size)), board]);
    }
    if is_shelved(item) {
        return join_parts(&["Kept on the shelf · choose a phone".to_string(), board]);
    }
    let connected = device.is_some_and(|d| d.connected);
    let to_phone = item.direction == Direction::PcToPhone;
    let sent_row = to_phone && state == "done" && name_in_row(item);
    let where_ = if state == "failed" {
        format!("{} {other}", if to_phone { "To" } else { "From" })
    } else if to_phone {
        if sent_row {
            format!("To {other}")
        } else {
            delivery_line(item, connected, &state)
        }
    } else {
        other
    };
    let size = fmt_bytes(file.size as i64);
    let mut parts = if sent_row {
        vec![where_, size]
    } else {
        vec![
            if name_in_row(item) {
                String::new()
            } else {
                file.name.clone()
            },
            size,
            where_,
        ]
    };
    parts.push(board);
    join_parts(&parts)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuId {
    Reveal,
    Open,
    Send,
    Pin,
    Board,
    Unboard,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Trailing {
    Chev,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuRow {
    pub id: MenuId,
    pub label: String,
    pub icon: IconName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_of: Option<MenuId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trailing: Option<Trailing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub danger: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separator_before: Option<bool>,
}

fn row(id: MenuId, label: &str, icon: IconName) -> MenuRow {
    MenuRow {
        id,
        label: label.to_string(),
        icon,
        disabled: None,
        note: None,
        note_of: None,
        trailing: None,
        danger: None,
        separator_before: None,
    }
}

pub fn card_menu_rows(item: &FeedItem, live: &Live) -> Vec<MenuRow> {
    let menu = file_menu_of(item, live);
    let mut rows = Vec::new();
    if item.file.is_some() {
        let off = Some(!menu.file_actions);
        let note_of = menu.note.as_ref().map(|_| MenuId::Send);
        rows.push(MenuRow {
            disabled: off,
            note_of,
            ..row(MenuId::Reveal, "Show in folder", IconName::Folder)
        });
        rows.push(MenuRow {
            disabled: off,
            note_of,
            ..row(MenuId::Open, "Open", IconName::Open)
        });
        rows.push(MenuRow {
            disabled: off,
            note: menu.note.clone(),
            trailing: Some(Trailing::Chev),
            ..row(MenuId::Send, "Send to…", IconName::Send)
        });
    }
    rows.push(row(
        MenuId::Pin,
        if item.pinned { "Unpin" } else { "Pin" },
        IconName::Pin,
    ));
    rows.push(row(
        MenuId::Board,
        if item.board.is_some() {
            "Change board"
        } else {
            "Add to board"
        },
        IconName::Board,
    ));
    if let Some(board) = &item.board {
        rows.push(row(
            MenuId::Unboard,
            &format!("Remove from {board}"),
            IconName::X,
        ));
    }
    rows.push(MenuRow {
        danger: Some(true),
        separator_before: Some(true),
        ..row(MenuId::Delete, "Delete", IconName::Trash)
    });
    rows
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SendTarget {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub icon: IconName,
    pub tone: TargetTone,
}

pub fn send_targets(devices: &[Device], show_ready: bool) -> Vec<SendTarget> {
    let mut targets: Vec<SendTarget> = devices
        .iter()
        .map(|d| SendTarget {
            id: d.id.clone(),
            title: d.name.clone(),
            sub: if d.connected {
                show_ready.then(|| "Ready".to_string())
            } else {
                Some("waits".to_string())
            },
            icon: IconName::Phone,
            tone: if d.connected {
                TargetTone::Default
            } else {
                TargetTone::Away
            },
        })
        .collect();
    if devices.len() > 1 {
        targets.push(SendTarget {
            id: "all".to_string(),
            title: "All phones".to_string(),
            sub: None,
            icon: IconName::Phones,
            tone: TargetTone::Default,
        });
    }
    targets
}

pub fn card_view(item: &FeedItem, ctx: &CardContext) -> CardView {
    let state = state_of(item, ctx.live);
    let moving = state == "receiving" || state == "sending";
    let failed = state == "failed";
    let file = item.file.as_ref();
    CardView {
        item_id: item.id,
        icon: kind_icon(item),
        kind: kind_label(item).word().to_string(),
        title: file.map_or_else(|| item.text.clone(), |f| f.name.clone()),
        meta: card_meta(item, ctx),
        thumb: file.filter(|f| f.thumb).map(|_| item.id),
        progress: file
            .filter(|_| moving)
            .map(|_| f32::from(progress_of(item, ctx.live).pct)),
        failed,
        pinned: item.pinned,
        actions: card_actions_for(item, ctx.live),
        file_name: file.map(|f| f.name.clone()),
        name_in_row: name_in_row(item),
        ext: file
            .filter(|f| !f.thumb)
            .map(|f| ext_of(&f.name))
            .filter(|e| !e.is_empty()),
        link: (file.is_none() && is_link(&item.text)).then(|| {
            let parts = link_parts(&item.text);
            CardLink {
                host: parts.host,
                rest: parts.rest,
            }
        }),
        failed_line: failed.then(|| failed_line(item)),
        aria: format!("{}: {}", sender_of(item), utf16_prefix(&item.text, 80)),
        pick_label: pick_label(item),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde_json::{Value, json};

    fn actions(list: Vec<CardAction>) -> Value {
        json!(
            list.iter()
                .map(|a| match a {
                    CardAction::Copy => "copy",
                    CardAction::View => "view",
                    CardAction::Cancel => "cancel",
                    CardAction::SendTo => "send-to",
                    CardAction::Remove => "remove",
                    CardAction::Retry => "retry",
                    CardAction::More => "more",
                })
                .collect::<Vec<_>>()
        )
    }

    fn ctx<'a>(now: i64, live: &'a Live, devices: &'a [Device]) -> CardContext<'a> {
        CardContext { now, live, devices }
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/cards.json"),
            |f, a| match f {
                "cardActionsFor" => actions(card_actions_for(&arg(a, 0), &arg(a, 1))),
                "copyStatus" => out(copy_status(arg(a, 0))),
                "deleteCopy" => out(delete_copy(&arg(a, 0))),
                "bulkDeleteCopy" => out(bulk_delete_copy(arg(a, 0))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 16);
    }

    #[test]
    fn shared_text_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/cardText.json"),
            |f, a| match f {
                "kindLabel" => out(kind_label(&arg(a, 0))),
                "kindIcon" => out(kind_icon(&arg(a, 0))),
                "nameInRow" => out(name_in_row(&arg(a, 0))),
                "cardMeta" => {
                    #[derive(Deserialize)]
                    struct Ctx {
                        now: i64,
                        live: Live,
                        devices: Vec<Device>,
                    }
                    let c: Ctx = arg(a, 1);
                    out(card_meta(&arg(a, 0), &ctx(c.now, &c.live, &c.devices)))
                }
                "isFailed" => out(is_failed(&arg(a, 0), &arg(a, 1))),
                "stateOf" => out(state_of(&arg(a, 0), &arg(a, 1))),
                "failedLine" => out(failed_line(&arg(a, 0))),
                "senderOf" => out(sender_of(&arg(a, 0))),
                "pickLabel" => out(pick_label(&arg(a, 0))),
                "transitionLine" => out(transition_line(
                    arg::<Option<String>>(a, 0).as_deref(),
                    &arg::<String>(a, 1),
                    &arg(a, 2),
                )),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 55);
    }

    #[test]
    fn shared_menu_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/cardMenu.json"),
            |f, a| match f {
                "cardMenuRows" => out(card_menu_rows(&arg(a, 0), &arg(a, 1))),
                "sendTargets" => out(send_targets(&arg::<Vec<Device>>(a, 0), arg(a, 1))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 8);
    }

    #[test]
    fn a_file_extension_is_the_last_five_letters_in_capitals() {
        assert_eq!(ext_of("report.pdf"), "PDF");
        assert_eq!(ext_of("archive.tar.gz"), "GZ");
        assert_eq!(ext_of("README"), "");
        assert_eq!(ext_of("a.verylongext"), "VERYL");
    }

    fn item(value: Value) -> FeedItem {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_card_view_carries_what_the_web_card_shows() {
        let live = Live::new();
        let devices: Vec<Device> = vec![];
        let c = ctx(1_800_000_000_000, &live, &devices);
        let file = item(json!({
            "id": 2, "direction": "phone->pc", "kind": "file", "text": "report.pdf",
            "createdAt": 1_800_000_000_000_i64, "fromDevice": "iPhone", "pinned": true,
            "file": {"name": "report.pdf", "size": 4_200_000, "mime": "application/pdf", "state": "done", "thumb": false}
        }));
        let v = card_view(&file, &c);
        assert_eq!(v.kind, "File");
        assert_eq!(v.icon, IconName::File);
        assert_eq!(v.title, "report.pdf");
        assert_eq!(v.meta, "4.2 MB · iPhone");
        assert_eq!(v.ext.as_deref(), Some("PDF"));
        assert!(v.name_in_row && v.pinned && !v.failed);
        assert_eq!(v.actions, vec![CardAction::View, CardAction::More]);
        assert_eq!(v.thumb, None);
        assert_eq!(v.pick_label, "Select report.pdf");

        let link = item(json!({
            "id": 3, "direction": "phone->pc", "kind": "text", "text": "https://www.example.com/a/b?c=1",
            "createdAt": 1_800_000_000_000_i64, "fromDevice": "iPhone"
        }));
        let v = card_view(&link, &c);
        assert_eq!(v.kind, "Link");
        let parts = v.link.unwrap();
        assert_eq!(
            (parts.host.as_str(), parts.rest.as_str()),
            ("example.com", "/a/b?c=1")
        );
        assert_eq!(v.aria, "iPhone: https://www.example.com/a/b?c=1");
    }

    #[test]
    fn a_moving_card_shows_its_progress_and_a_failed_one_its_line() {
        let devices: Vec<Device> = vec![];
        let mut live = Live::new();
        live.insert(
            2,
            serde_json::from_value(json!({
                "id": 2, "deviceId": "d", "direction": "phone->pc", "name": "a.zip",
                "size": 1000, "done": 250, "state": "receiving"
            }))
            .unwrap(),
        );
        let zip = item(json!({
            "id": 2, "direction": "phone->pc", "kind": "file", "text": "a.zip", "createdAt": 1,
            "file": {"name": "a.zip", "size": 1000, "mime": "application/zip", "state": "receiving", "thumb": false}
        }));
        let v = card_view(&zip, &ctx(1, &live, &devices));
        assert_eq!(v.progress, Some(25.0));
        assert_eq!(v.actions, vec![CardAction::Cancel, CardAction::More]);

        let none = Live::new();
        let bad = item(json!({
            "id": 4, "direction": "pc->phone", "kind": "file", "text": "a.zip", "createdAt": 1,
            "file": {"name": "a.zip", "size": 1000, "mime": "application/zip", "state": "failed", "thumb": false}
        }));
        let v = card_view(&bad, &ctx(1, &none, &devices));
        assert!(v.failed);
        assert_eq!(v.failed_line.as_deref(), Some("Couldn't send a.zip"));
        assert_eq!(v.actions, vec![CardAction::Retry, CardAction::More]);
    }
}
