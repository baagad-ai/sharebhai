use serde::Deserialize;
use serde_json::Value;

use super::bhai::BhaiEnergy;
use super::cards::{CardContext, card_view};
use super::cases::{arg, out, run};
use super::input::{Device, FeedItem, PendingRequest, PickState, Transfer};
use super::modes::Peek;
use super::peek::{CopyState, PeekInput, peek_view};
use super::strip::{Live, StripInput, strip_view};
use super::targets::{DraggedFiles, Look, drop_view, pick_view};
use sharebhai_island_model::{StripFilter, StripTab};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PeekCase {
    peek: Peek,
    item: Option<FeedItem>,
    request: Option<PendingRequest>,
    to_clipboard: bool,
    receive_dir: Option<String>,
    sending: Option<Transfer>,
    copy: String,
    error: Option<String>,
    busy: bool,
    held: bool,
    show_bhai: bool,
    energy: BhaiEnergy,
    reduced_motion: bool,
    now: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LookCase {
    show_bhai: bool,
    energy: BhaiEnergy,
    reduced_motion: bool,
}

impl LookCase {
    fn look(&self) -> Look {
        Look {
            show_bhai: self.show_bhai,
            energy: self.energy,
            reduced_motion: self.reduced_motion,
        }
    }
}

fn peek_case(args: &[Value]) -> Value {
    let c: PeekCase = arg(args, 0);
    let copy = match c.copy.as_str() {
        "done" => CopyState::Done,
        "failed" => CopyState::Failed,
        _ => CopyState::Idle,
    };
    out(peek_view(&PeekInput {
        peek: &c.peek,
        item: c.item.as_ref(),
        request: c.request.as_ref(),
        to_clipboard: c.to_clipboard,
        receive_dir: c.receive_dir.as_deref(),
        sending: c.sending.as_ref(),
        copy,
        error: c.error.as_deref(),
        busy: c.busy,
        held: c.held,
        show_bhai: c.show_bhai,
        energy: c.energy,
        reduced_motion: c.reduced_motion,
        now: c.now,
    }))
}

fn call(f: &str, a: &[Value]) -> Value {
    match f {
        "peekView" => peek_case(a),
        "dropView" => {
            let look: LookCase = arg(a, 3);
            out(drop_view(
                &arg::<Vec<Device>>(a, 0),
                arg::<Option<String>>(a, 1).as_deref(),
                arg::<Option<DraggedFiles>>(a, 2).as_ref(),
                &look.look(),
            ))
        }
        "pickView" => {
            let look: LookCase = arg(a, 4);
            out(pick_view(
                &arg::<PickState>(a, 0),
                &arg::<Vec<Device>>(a, 1),
                arg::<Option<String>>(a, 2).as_deref(),
                arg(a, 3),
                &look.look(),
            ))
        }
        other => panic!("no Rust adapter for {other}"),
    }
}

#[test]
fn shared_view_cases() {
    let n = run(include_str!("../../fixtures/island-logic/views.json"), call);
    assert!(n >= 50, "the view cases shrank to {n}");
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CardCtxCase {
    now: i64,
    live: Live,
    devices: Vec<Device>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StripCase {
    tab: StripTab,
    query: String,
    filter: StripFilter,
    draft: String,
    feed: Vec<FeedItem>,
    server_items: Option<Vec<FeedItem>>,
    devices: Vec<Device>,
    pending: Vec<PendingRequest>,
    live: Live,
    pinned_count: u32,
    show_bhai: bool,
    energy: BhaiEnergy,
    reduced_motion: bool,
    public_blocked: bool,
    #[serde(default)]
    search_focused: bool,
    now: i64,
}

fn call_strip(f: &str, a: &[Value]) -> Value {
    match f {
        "cardView" => {
            let ctx: CardCtxCase = arg(a, 1);
            out(card_view(
                &arg::<FeedItem>(a, 0),
                &CardContext {
                    now: ctx.now,
                    live: &ctx.live,
                    devices: &ctx.devices,
                },
            ))
        }
        "stripView" => {
            let c: StripCase = arg(a, 0);
            out(strip_view(&StripInput {
                tab: c.tab,
                query: &c.query,
                filter: c.filter,
                draft: &c.draft,
                feed: &c.feed,
                server_items: c.server_items.as_deref(),
                devices: &c.devices,
                pending: &c.pending,
                live: &c.live,
                pinned_count: c.pinned_count,
                show_bhai: c.show_bhai,
                energy: c.energy,
                reduced_motion: c.reduced_motion,
                public_blocked: c.public_blocked,
                search_focused: c.search_focused,
                now: c.now,
            }))
        }
        other => panic!("no Rust adapter for {other}"),
    }
}

#[test]
fn shared_strip_view_cases() {
    let n = run(
        include_str!("../../fixtures/island-logic/strip-views.json"),
        call_strip,
    );
    assert!(n >= 50, "the strip view cases shrank to {n}");
}
