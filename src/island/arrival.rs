use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::input::{Direction, FeedItem, PendingRequest, Transfer};
use super::modes::Peek;

pub const SKIP_NOTICE_MS: i64 = 6000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub last_item_id: u64,
    pub pairs: BTreeSet<String>,
    pub done_files: BTreeSet<u64>,
    pub notice_id: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Notice {
    pub id: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Arrival {
    pub peek: Option<Peek>,
    pub seen: Seen,
}

fn is_done_received(i: &FeedItem) -> bool {
    i.direction == Direction::PhoneToPc && i.file.as_ref().is_some_and(|f| f.state == "done")
}

pub fn detect_arrival(
    seen: Option<&Seen>,
    feed: &[FeedItem],
    pending: &[PendingRequest],
    notice: &Notice,
) -> Arrival {
    let last_item_id = feed.iter().map(|i| i.id).max().unwrap_or(0);
    let pairs: BTreeSet<String> = pending.iter().map(|p| p.id.clone()).collect();
    let done_now: BTreeSet<u64> = feed
        .iter()
        .filter(|i| is_done_received(i))
        .map(|i| i.id)
        .collect();
    let Some(seen) = seen else {
        return Arrival {
            peek: None,
            seen: Seen {
                last_item_id,
                pairs,
                done_files: done_now,
                notice_id: notice.id,
            },
        };
    };
    let peek = if let Some(new_pair) = pending.iter().find(|p| !seen.pairs.contains(&p.id)) {
        Some(Peek::Pair {
            request_id: new_pair.id.clone(),
        })
    } else if notice.id > seen.notice_id && !notice.text.is_empty() {
        Some(Peek::Notice {
            id: notice.id,
            text: notice.text.clone(),
        })
    } else {
        feed.iter()
            .rfind(|i| {
                i.direction == Direction::PhoneToPc
                    && if i.file.is_some() {
                        is_done_received(i) && !seen.done_files.contains(&i.id)
                    } else {
                        i.id > seen.last_item_id
                    }
            })
            .map(|i| Peek::Item { item_id: i.id })
    };
    Arrival {
        peek,
        seen: Seen {
            last_item_id: last_item_id.max(seen.last_item_id),
            pairs,
            done_files: done_now,
            notice_id: notice.id.max(seen.notice_id),
        },
    }
}

pub fn active_transfers(snapshot: &[Transfer], live: &BTreeMap<u64, Transfer>) -> Vec<Transfer> {
    let mut by_id: BTreeMap<u64, Transfer> = snapshot.iter().map(|t| (t.id, t.clone())).collect();
    for t in live.values() {
        by_id.insert(t.id, t.clone());
    }
    by_id.into_values().filter(Transfer::is_moving).collect()
}

pub fn skip_notice_left(at: i64, now: i64) -> i64 {
    if at > 0 {
        (SKIP_NOTICE_MS - (now - at)).max(0)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde_json::Value;

    #[derive(Deserialize)]
    struct Step {
        feed: Vec<FeedItem>,
        pending: Vec<PendingRequest>,
        notice: Option<Notice>,
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/arrival.json"),
            |f, a| match f {
                "detectArrival" => {
                    let seen: Option<Seen> = arg(a, 0);
                    let notice: Option<Notice> = a.get(3).and_then(|v| match v {
                        Value::Null => None,
                        v => serde_json::from_value(v.clone()).ok(),
                    });
                    out(detect_arrival(
                        seen.as_ref(),
                        &arg::<Vec<FeedItem>>(a, 1),
                        &arg::<Vec<PendingRequest>>(a, 2),
                        &notice.unwrap_or_default(),
                    ))
                }
                "arrivalPeeks" => {
                    let mut seen: Option<Seen> = None;
                    let peeks: Vec<Option<Peek>> = arg::<Vec<Step>>(a, 0)
                        .iter()
                        .map(|s| {
                            let r = detect_arrival(
                                seen.as_ref(),
                                &s.feed,
                                &s.pending,
                                &s.notice.clone().unwrap_or_default(),
                            );
                            seen = Some(r.seen);
                            r.peek
                        })
                        .collect();
                    out(peeks)
                }
                "activeTransfers" => out(active_transfers(
                    &arg::<Vec<Transfer>>(a, 0),
                    &arg::<BTreeMap<u64, Transfer>>(a, 1),
                )),
                "skipNoticeLeft" => out(skip_notice_left(arg(a, 0), arg(a, 1))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 24);
    }
}
