use serde::Serialize;
use sharebhai_island_model::{
    ActionId, BhaiState, ButtonVariant, ButtonView, IconName, Lead, PeekBody, PeekKind, PeekRole,
    PeekView,
};

use super::bhai::{BhaiEnergy, REACTION_HOLD_MS, apply_energy};
use super::input::{FeedItem, PendingRequest, Transfer};
use super::link::{is_link, link_parts};
use super::modes::Peek;
use super::time::ago;

pub const PEEK_MS: u64 = 4800;
pub const COPIED_MS: u64 = REACTION_HOLD_MS;
pub const NAME_MAX: usize = 34;

pub const PAIR_SUB_HEAD: &str = "Code ";
pub const PAIR_SUB_TAIL: &str = ". Check it matches the phone.";

pub fn pair_sub(code: &str) -> String {
    format!("{PAIR_SUB_HEAD}{code}{PAIR_SUB_TAIL}")
}

pub fn peek_title(item: &FeedItem) -> String {
    let word = if is_link(&item.text) { "Link" } else { "Text" };
    format!(
        "{word} from {}",
        item.from_device.as_deref().unwrap_or("a phone")
    )
}

pub fn peek_age(at: i64, now: i64) -> String {
    let t = ago(at, now);
    if t == "now" { t } else { format!("{t} ago") }
}

pub struct SubFlags {
    pub to_clipboard: bool,
    pub copy_failed: bool,
    pub now: i64,
}

pub fn peek_sub(item: &FeedItem, o: &SubFlags) -> String {
    if o.to_clipboard && !o.copy_failed {
        "On your clipboard too".to_string()
    } else {
        peek_age(item.created_at, o.now)
    }
}

pub fn to_fixed1(x: f64) -> String {
    let exact = format!("{x:.30}");
    let (whole, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let digits = frac.as_bytes();
    let first = digits.first().map_or(0, |d| d - b'0') as i64;
    let round_up = digits.get(1).is_some_and(|d| *d >= b'5');
    let tenths = whole.parse::<i64>().unwrap_or(0) * 10 + first + i64::from(round_up);
    format!("{}.{}", tenths / 10, tenths % 10)
}

pub fn fmt_bytes(n: i64) -> String {
    if n < 0 {
        return String::new();
    }
    if n < 1000 {
        return format!("{n} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut v = n as f64 / 1000.0;
    let mut i = 0;
    while v >= 1000.0 && i < units.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    let one = to_fixed1(v);
    let shown = if one.parse::<f64>().unwrap_or(f64::MAX) < 10.0 {
        one
    } else {
        format!("{}", (v + 0.5).floor() as i64)
    };
    format!("{shown} {}", units[i])
}

pub fn size_progress(done: u64, size: u64) -> String {
    let (div, unit) = [(1e9, "GB"), (1e6, "MB"), (1e3, "KB")]
        .into_iter()
        .find(|(d, _)| size as f64 >= *d)
        .unwrap_or((1.0, "B"));
    let one = |n: u64| {
        if div == 1.0 {
            n.to_string()
        } else {
            to_fixed1(n as f64 / div)
        }
    };
    format!("{} of {} {unit}", one(done), one(size))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NoticePeek {
    pub state: BhaiState,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
}

pub fn notice_peek(text: &str) -> NoticePeek {
    let plain = |state| NoticePeek {
        state,
        title: text.to_string(),
        sub: None,
    };
    if text.starts_with("Sending ") {
        plain(BhaiState::Busy)
    } else if text.starts_with("Kept ") {
        plain(BhaiState::Happy)
    } else if text.starts_with("Drop onto ") {
        NoticePeek {
            sub: Some("The file was let go outside the targets.".to_string()),
            ..plain(BhaiState::Glance)
        }
    } else {
        plain(BhaiState::Worried)
    }
}

pub fn peek_held(hover: bool, focus: bool) -> bool {
    hover || focus
}

pub fn saved_to(dir: &str) -> String {
    let mut parts: Vec<&str> = dir.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    if parts.first().is_some_and(|p| {
        let b = p.as_bytes();
        b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
    }) {
        parts.remove(0);
    }
    if parts.is_empty() {
        return String::new();
    }
    if parts[0].to_lowercase() == "users" {
        parts.drain(..parts.len().min(2));
        if parts.is_empty() {
            return "your user folder".to_string();
        }
    }
    parts[parts.len().saturating_sub(2)..].join("\\")
}

fn extension_len(name: &str) -> usize {
    match name.rfind('.') {
        Some(dot) => {
            let tail = &name[dot + 1..];
            if (1..=8).contains(&tail.len()) && tail.bytes().all(|b| b.is_ascii_alphanumeric()) {
                tail.len() + 1
            } else {
                0
            }
        }
        None => 0,
    }
}

pub fn middle_ellipsis(name: &str, max: usize) -> String {
    let units: Vec<u16> = name.encode_utf16().collect();
    if units.len() <= max {
        return name.to_string();
    }
    let ext_len = extension_len(name);
    let stem = &units[..units.len() - ext_len];
    let stem_len = stem.len() as i64;
    let budget = max as i64 - ext_len as i64 - 1;
    let tail = 6.min(budget.div_euclid(3));
    let head = budget - tail;
    let head_end = if head < 0 {
        (stem_len + head).max(0)
    } else {
        head.min(stem_len)
    } as usize;
    let mut out: Vec<u16> = stem[..head_end].to_vec();
    out.push(0x2026);
    if tail > 0 {
        out.extend_from_slice(&stem[(stem_len - tail).max(0) as usize..]);
    }
    out.extend_from_slice(&units[units.len() - ext_len..]);
    String::from_utf16_lossy(&out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyState {
    Idle,
    Done,
    Failed,
}

pub struct PeekInput<'a> {
    pub peek: &'a Peek,
    pub item: Option<&'a FeedItem>,
    pub request: Option<&'a PendingRequest>,
    pub to_clipboard: bool,
    pub receive_dir: Option<&'a str>,
    pub sending: Option<&'a Transfer>,
    pub copy: CopyState,
    pub error: Option<&'a str>,
    pub busy: bool,
    pub held: bool,
    pub show_bhai: bool,
    pub energy: BhaiEnergy,
    pub reduced_motion: bool,
    pub now: i64,
}

fn button(
    action: ActionId,
    label: &str,
    icon: Option<IconName>,
    variant: ButtonVariant,
    disabled: bool,
) -> ButtonView {
    ButtonView {
        action,
        label: label.to_string(),
        icon,
        variant,
        disabled,
    }
}

pub fn peek_view(i: &PeekInput) -> Option<PeekView> {
    let lead = |state: BhaiState, icon: IconName| {
        if i.show_bhai {
            Lead::Bhai {
                state: apply_energy(state, i.energy, i.reduced_motion),
            }
        } else {
            Lead::Icon { name: icon }
        }
    };
    let errors = |mut lines: Vec<String>| {
        lines.extend(i.error.filter(|e| !e.is_empty()).map(str::to_string));
        lines
    };
    match i.peek {
        Peek::Pair { .. } => {
            let request = i.request?;
            Some(PeekView {
                kind: PeekKind::Pair,
                role: PeekRole::AlertDialog,
                label: Some("A device wants to connect".to_string()),
                lead: lead(BhaiState::Surprised, IconName::Phone),
                title: format!("{} wants to connect", request.device_name),
                full_title: None,
                sub: Some(pair_sub(&request.code)),
                body: PeekBody::Code {
                    code: request.code.clone(),
                },
                errors: errors(vec![]),
                actions: vec![
                    button(ActionId::Deny, "Deny", None, ButtonVariant::Glass, i.busy),
                    button(
                        ActionId::Allow,
                        "Allow",
                        Some(IconName::Check),
                        ButtonVariant::Primary,
                        i.busy,
                    ),
                ],
                held: i.held,
            })
        }
        Peek::Notice { text, .. } => {
            let n = notice_peek(text);
            let moving = n.state == BhaiState::Busy;
            let progress = i.sending.filter(|_| moving);
            let kind = match n.state {
                BhaiState::Busy => PeekKind::Sending,
                BhaiState::Glance => PeekKind::Missed,
                BhaiState::Worried if text.starts_with("Folders") => PeekKind::Folder,
                _ => PeekKind::Notice,
            };
            let icon = if n.state == BhaiState::Worried {
                IconName::Alert
            } else {
                IconName::Send
            };
            Some(PeekView {
                kind,
                role: PeekRole::Status,
                label: None,
                lead: lead(n.state, icon),
                title: n.title,
                full_title: None,
                sub: match progress {
                    Some(t) => Some(size_progress(t.done, t.size)),
                    None => n.sub,
                },
                body: match progress {
                    Some(t) => PeekBody::Progress {
                        value: if t.size > 0 {
                            (t.done as f64 / t.size as f64 * 100.0) as f32
                        } else {
                            0.0
                        },
                        label: format!("Sending {}", t.name),
                    },
                    None => PeekBody::None,
                },
                errors: errors(vec![]),
                actions: progress
                    .map(|t| {
                        vec![button(
                            ActionId::CancelTransfer { transfer_id: t.id },
                            "Cancel",
                            None,
                            ButtonVariant::Quiet,
                            false,
                        )]
                    })
                    .unwrap_or_default(),
                held: i.held,
            })
        }
        Peek::Item { .. } => {
            let item = i.item?;
            if let Some(file) = &item.file {
                let folder = i.receive_dir.map(saved_to).unwrap_or_default();
                let place = if folder.is_empty() {
                    String::new()
                } else {
                    format!(" · saved to {folder}")
                };
                return Some(PeekView {
                    kind: PeekKind::Item,
                    role: PeekRole::Status,
                    label: None,
                    lead: lead(BhaiState::Happy, IconName::File),
                    title: middle_ellipsis(&file.name, NAME_MAX),
                    full_title: Some(file.name.clone()),
                    sub: Some(format!(
                        "From {} · {}{place}",
                        item.from_device.as_deref().unwrap_or("a phone"),
                        fmt_bytes(file.size as i64)
                    )),
                    body: if file.thumb {
                        PeekBody::Thumb { item_id: item.id }
                    } else {
                        PeekBody::None
                    },
                    errors: errors(vec![]),
                    actions: vec![
                        button(
                            ActionId::ShowInFolder,
                            "Show in folder",
                            Some(IconName::Folder),
                            ButtonVariant::Glass,
                            false,
                        ),
                        button(
                            ActionId::View { item_id: item.id },
                            "View",
                            Some(IconName::Eye),
                            ButtonVariant::Primary,
                            false,
                        ),
                    ],
                    held: i.held,
                });
            }
            let link = is_link(&item.text);
            let (state, kind) = match i.copy {
                CopyState::Done => (BhaiState::Happy, PeekKind::Copied),
                CopyState::Failed => (BhaiState::Worried, PeekKind::Blocked),
                CopyState::Idle => (BhaiState::Glance, PeekKind::Item),
            };
            let copy = if i.copy == CopyState::Done {
                button(ActionId::Copy, "Copied", None, ButtonVariant::Done, false)
            } else {
                let variant = if link || i.copy == CopyState::Failed {
                    ButtonVariant::Glass
                } else {
                    ButtonVariant::Primary
                };
                button(ActionId::Copy, "Copy", Some(IconName::Copy), variant, false)
            };
            let mut actions = vec![copy];
            if link {
                actions.push(button(
                    ActionId::Open,
                    "Open",
                    Some(IconName::Open),
                    ButtonVariant::Primary,
                    false,
                ));
            }
            let parts = link_parts(&item.text);
            let mut lines = vec![];
            if i.copy == CopyState::Failed {
                lines.push("Could not copy. Select the text and press Ctrl+C.".to_string());
            }
            Some(PeekView {
                kind,
                role: PeekRole::Status,
                label: None,
                lead: lead(state, if link { IconName::Link } else { IconName::Text }),
                title: peek_title(item),
                full_title: None,
                sub: Some(peek_sub(
                    item,
                    &SubFlags {
                        to_clipboard: i.to_clipboard,
                        copy_failed: i.copy == CopyState::Failed,
                        now: i.now,
                    },
                )),
                body: if link {
                    PeekBody::Link {
                        host: parts.host,
                        rest: parts.rest,
                    }
                } else {
                    PeekBody::Text {
                        text: item.text.clone(),
                    }
                },
                errors: errors(lines),
                actions,
                held: i.held,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use crate::island::input::{Direction, FileMeta, TransferState};
    use serde_json::json;

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/peek.json"),
            |f, a| match f {
                "constants" => json!({"peekMs": PEEK_MS, "copiedMs": COPIED_MS}),
                "peekTitle" => out(peek_title(&arg(a, 0))),
                "pairSub" => out(pair_sub(&arg::<String>(a, 0))),
                "peekAge" => out(peek_age(arg(a, 0), arg(a, 1))),
                "peekSub" => {
                    let o = &a[1];
                    out(peek_sub(
                        &arg(a, 0),
                        &SubFlags {
                            to_clipboard: o["toClipboard"].as_bool().unwrap(),
                            copy_failed: o["copyFailed"].as_bool().unwrap(),
                            now: o["now"].as_i64().unwrap(),
                        },
                    ))
                }
                "sizeProgress" => out(size_progress(arg(a, 0), arg(a, 1))),
                "noticePeek" => out(notice_peek(&arg::<String>(a, 0))),
                "peekHeld" => out(peek_held(
                    a[0]["hover"].as_bool().unwrap(),
                    a[0]["focus"].as_bool().unwrap(),
                )),
                "savedTo" => out(saved_to(&arg::<String>(a, 0))),
                "middleEllipsis" => out(middle_ellipsis(&arg::<String>(a, 0), arg(a, 1))),
                "fmtBytes" => out(fmt_bytes(arg(a, 0))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 55);
    }

    fn text_item(text: &str) -> FeedItem {
        FeedItem {
            id: 2,
            direction: Direction::PhoneToPc,
            kind: "text".into(),
            text: text.into(),
            created_at: 1_800_000_000_000 - 4_000,
            from_device: Some("Pixel 8".into()),
            device_id: None,
            pinned: false,
            board: None,
            file: None,
        }
    }

    fn input<'a>(peek: &'a Peek, item: Option<&'a FeedItem>) -> PeekInput<'a> {
        PeekInput {
            peek,
            item,
            request: None,
            to_clipboard: true,
            receive_dir: None,
            sending: None,
            copy: CopyState::Idle,
            error: None,
            busy: false,
            held: false,
            show_bhai: true,
            energy: BhaiEnergy::Lively,
            reduced_motion: false,
            now: 1_800_000_000_000,
        }
    }

    #[test]
    fn a_text_peek_offers_copy_as_the_primary_action() {
        let item = text_item("Meet at the east gate at 6.");
        let peek = Peek::Item { item_id: 2 };
        let v = peek_view(&input(&peek, Some(&item))).unwrap();
        assert_eq!(v.kind, PeekKind::Item);
        assert_eq!(v.title, "Text from Pixel 8");
        assert_eq!(v.sub.as_deref(), Some("On your clipboard too"));
        assert_eq!(v.actions.len(), 1);
        assert_eq!(v.actions[0].variant, ButtonVariant::Primary);
        assert!(matches!(v.body, PeekBody::Text { .. }));
    }

    #[test]
    fn a_link_peek_splits_the_address_and_adds_open() {
        let item = text_item("https://www.example.com/a/b?x=1");
        let peek = Peek::Item { item_id: 2 };
        let v = peek_view(&input(&peek, Some(&item))).unwrap();
        assert_eq!(v.title, "Link from Pixel 8");
        assert_eq!(
            v.body,
            PeekBody::Link {
                host: "example.com".into(),
                rest: "/a/b?x=1".into()
            }
        );
        assert_eq!(v.actions[0].variant, ButtonVariant::Glass);
        assert_eq!(v.actions[1].action, ActionId::Open);
    }

    #[test]
    fn copying_turns_the_button_into_done_and_the_peek_into_copied() {
        let item = text_item("hello");
        let peek = Peek::Item { item_id: 2 };
        let mut i = input(&peek, Some(&item));
        i.copy = CopyState::Done;
        let v = peek_view(&i).unwrap();
        assert_eq!(v.kind, PeekKind::Copied);
        assert_eq!(v.actions[0].label, "Copied");
        assert_eq!(v.actions[0].variant, ButtonVariant::Done);
        assert_eq!(
            v.lead,
            Lead::Bhai {
                state: BhaiState::Happy
            }
        );
    }

    #[test]
    fn a_failed_copy_is_blocked_with_the_help_line_and_the_age() {
        let item = text_item("hello");
        let peek = Peek::Item { item_id: 2 };
        let mut i = input(&peek, Some(&item));
        i.copy = CopyState::Failed;
        i.error = Some("Could not open.");
        let v = peek_view(&i).unwrap();
        assert_eq!(v.kind, PeekKind::Blocked);
        assert_eq!(v.sub.as_deref(), Some("now"));
        assert_eq!(
            v.errors,
            vec![
                "Could not copy. Select the text and press Ctrl+C.".to_string(),
                "Could not open.".to_string()
            ]
        );
    }

    #[test]
    fn a_file_peek_shows_the_short_name_size_and_folder() {
        let mut item = text_item("x");
        item.file = Some(FileMeta {
            name: "Screenshot_2026-12-11_at_17.41.22_final_final_v3_really_long_name.jpg".into(),
            size: 2_100_000,
            mime: "image/jpeg".into(),
            state: "done".into(),
            thumb: true,
        });
        let peek = Peek::Item { item_id: 2 };
        let mut i = input(&peek, Some(&item));
        i.receive_dir = Some("C:\\Users\\Sam\\Downloads");
        let v = peek_view(&i).unwrap();
        assert_eq!(v.title.encode_utf16().count(), 34);
        assert!(v.full_title.unwrap().ends_with("long_name.jpg"));
        assert_eq!(
            v.sub.as_deref(),
            Some("From Pixel 8 · 2.1 MB · saved to Downloads")
        );
        assert_eq!(v.body, PeekBody::Thumb { item_id: 2 });
        assert_eq!(v.actions[1].action, ActionId::View { item_id: 2 });
    }

    #[test]
    fn a_pairing_peek_is_an_alert_dialog_with_the_code() {
        let peek = Peek::Pair {
            request_id: "r1".into(),
        };
        let request = PendingRequest {
            id: "r1".into(),
            device_name: "Pixel 8".into(),
            code: "4719".into(),
            created_at: 1,
        };
        let mut i = input(&peek, None);
        i.request = Some(&request);
        i.busy = true;
        let v = peek_view(&i).unwrap();
        assert_eq!(v.role, PeekRole::AlertDialog);
        assert_eq!(v.title, "Pixel 8 wants to connect");
        assert_eq!(
            v.sub.as_deref(),
            Some("Code 4719. Check it matches the phone.")
        );
        assert_eq!(
            v.body,
            PeekBody::Code {
                code: "4719".into()
            }
        );
        assert!(v.actions.iter().all(|a| a.disabled));
    }

    #[test]
    fn a_sending_notice_shows_progress_and_a_cancel() {
        let peek = Peek::Notice {
            id: 1,
            text: "Sending report.pdf to Pixel 8".into(),
        };
        let t = Transfer {
            id: 9,
            device_id: "d1".into(),
            direction: Direction::PcToPhone,
            name: "report.pdf".into(),
            size: 5_000_000,
            done: 2_100_000,
            state: TransferState::Sending,
            error: None,
        };
        let mut i = input(&peek, None);
        i.sending = Some(&t);
        let v = peek_view(&i).unwrap();
        assert_eq!(v.kind, PeekKind::Sending);
        assert_eq!(v.sub.as_deref(), Some("2.1 of 5.0 MB"));
        assert_eq!(
            v.body,
            PeekBody::Progress {
                value: 42.0,
                label: "Sending report.pdf".into()
            }
        );
        assert_eq!(
            v.actions[0].action,
            ActionId::CancelTransfer { transfer_id: 9 }
        );
    }

    #[test]
    fn the_other_notices_are_missed_folder_or_plain() {
        let view = |text: &str| {
            let peek = Peek::Notice {
                id: 1,
                text: text.into(),
            };
            peek_view(&input(&peek, None)).unwrap()
        };
        assert_eq!(
            view("Drop onto a device or Keep on shelf").kind,
            PeekKind::Missed
        );
        assert_eq!(
            view("Folders are skipped. Only files can be sent.").kind,
            PeekKind::Folder
        );
        assert_eq!(view("Kept a.pdf on the shelf").kind, PeekKind::Notice);
    }

    #[test]
    fn with_bhai_off_the_lead_is_an_icon() {
        let item = text_item("hello");
        let peek = Peek::Item { item_id: 2 };
        let mut i = input(&peek, Some(&item));
        i.show_bhai = false;
        assert_eq!(
            peek_view(&i).unwrap().lead,
            Lead::Icon {
                name: IconName::Text
            }
        );
    }

    #[test]
    fn a_peek_with_nothing_to_show_is_none() {
        let peek = Peek::Item { item_id: 2 };
        assert!(peek_view(&input(&peek, None)).is_none());
    }
}
