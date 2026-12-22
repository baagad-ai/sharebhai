use std::collections::BTreeMap;

use tokio::sync::{broadcast, mpsc};

use super::input::{Transfer, TransferState};
use crate::core::Event;

pub const MIN_FRAME_GAP_MS: i64 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    Changed,
    Progress(Transfer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    Rebuild,
    Progress(Vec<Transfer>),
}

pub fn signal_of(event: &Event) -> Signal {
    match event {
        Event::Progress(view) => match Transfer::try_from(view) {
            Ok(t)
                if matches!(
                    t.state,
                    TransferState::Receiving | TransferState::Sending | TransferState::Offered
                ) =>
            {
                Signal::Progress(t)
            }
            _ => Signal::Changed,
        },
        Event::Changed
        | Event::Item(_)
        | Event::Revoked(_)
        | Event::Renamed(_, _)
        | Event::Secure(_) => Signal::Changed,
    }
}

#[derive(Debug, Default)]
pub struct Coalescer {
    dirty: bool,
    moved: BTreeMap<u64, Transfer>,
    last_frame: Option<i64>,
}

impl Coalescer {
    pub fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::Changed => self.dirty = true,
            Signal::Progress(t) => {
                self.moved.insert(t.id, t);
            }
        }
    }

    pub fn frame(&mut self, now: i64) -> Option<Update> {
        if self
            .last_frame
            .is_some_and(|at| now - at < MIN_FRAME_GAP_MS)
        {
            return None;
        }
        if self.dirty {
            self.dirty = false;
            self.moved.clear();
            self.last_frame = Some(now);
            return Some(Update::Rebuild);
        }
        if self.moved.is_empty() {
            return None;
        }
        self.last_frame = Some(now);
        Some(Update::Progress(
            std::mem::take(&mut self.moved).into_values().collect(),
        ))
    }
}

pub async fn run(
    mut events: broadcast::Receiver<Event>,
    mut frames: mpsc::Receiver<i64>,
    mut sink: impl FnMut(Update),
) {
    let mut coalescer = Coalescer::default();
    while let Some(now) = frames.recv().await {
        loop {
            match events.try_recv() {
                Ok(event) => coalescer.signal(signal_of(&event)),
                Err(broadcast::error::TryRecvError::Lagged(_)) => coalescer.signal(Signal::Changed),
                Err(broadcast::error::TryRecvError::Empty) => break,
                Err(broadcast::error::TryRecvError::Closed) => {
                    if let Some(update) = coalescer.frame(now) {
                        sink(update);
                    }
                    return;
                }
            }
        }
        if let Some(update) = coalescer.frame(now) {
            sink(update);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::TransferView;

    fn view(id: u64, done: u64, state: &'static str) -> TransferView {
        TransferView {
            id,
            device_id: "d".into(),
            direction: crate::core::Direction::PhoneToPc,
            name: "a.zip".into(),
            size: 1000,
            done,
            state,
            error: None,
        }
    }

    fn progress(id: u64, done: u64) -> Signal {
        signal_of(&Event::Progress(view(id, done, "receiving")))
    }

    #[test]
    fn a_burst_of_changes_is_one_rebuild() {
        let mut c = Coalescer::default();
        for _ in 0..50 {
            c.signal(Signal::Changed);
        }
        assert_eq!(c.frame(1000), Some(Update::Rebuild));
        assert_eq!(c.frame(1016), None);
    }

    #[test]
    fn progress_alone_updates_the_transfers_without_a_rebuild() {
        let mut c = Coalescer::default();
        c.signal(progress(1, 100));
        c.signal(progress(2, 10));
        c.signal(progress(1, 400));
        let Some(Update::Progress(list)) = c.frame(1000) else {
            panic!("expected a progress update");
        };
        assert_eq!(
            list.iter().map(|t| (t.id, t.done)).collect::<Vec<_>>(),
            [(1, 400), (2, 10)]
        );
        assert_eq!(c.frame(1016), None);
    }

    #[test]
    fn a_rebuild_makes_pending_progress_redundant() {
        let mut c = Coalescer::default();
        c.signal(progress(1, 100));
        c.signal(Signal::Changed);
        assert_eq!(c.frame(1000), Some(Update::Rebuild));
        assert_eq!(c.frame(1016), None);
    }

    #[test]
    fn frames_closer_than_the_gap_wait_for_the_next_one() {
        let mut c = Coalescer::default();
        c.signal(Signal::Changed);
        assert_eq!(c.frame(1000), Some(Update::Rebuild));
        c.signal(Signal::Changed);
        assert_eq!(c.frame(1005), None);
        assert_eq!(c.frame(1016), Some(Update::Rebuild));
    }

    #[test]
    fn a_finished_or_failed_transfer_asks_for_a_rebuild() {
        assert_eq!(
            signal_of(&Event::Progress(view(1, 1000, "done"))),
            Signal::Changed
        );
        assert_eq!(
            signal_of(&Event::Progress(view(1, 5, "failed"))),
            Signal::Changed
        );
        assert_eq!(
            signal_of(&Event::Progress(view(1, 5, "paused"))),
            Signal::Changed
        );
        assert!(matches!(progress(1, 5), Signal::Progress(t) if t.done == 5));
    }

    #[test]
    fn every_other_event_asks_for_a_rebuild() {
        assert_eq!(signal_of(&Event::Changed), Signal::Changed);
        assert_eq!(signal_of(&Event::Revoked("d".into())), Signal::Changed);
        assert_eq!(
            signal_of(&Event::Renamed("d".into(), "n".into())),
            Signal::Changed
        );
        assert_eq!(signal_of(&Event::Secure("d".into())), Signal::Changed);
    }

    struct Loop {
        events: broadcast::Sender<Event>,
        frames: mpsc::Sender<i64>,
        updates: mpsc::UnboundedReceiver<Update>,
        task: tokio::task::JoinHandle<()>,
    }

    fn start(capacity: usize) -> Loop {
        let (events, rx) = broadcast::channel(capacity);
        let (frames, frame_rx) = mpsc::channel(64);
        let (out, updates) = mpsc::unbounded_channel();
        let task = tokio::spawn(run(rx, frame_rx, move |u| {
            out.send(u).unwrap();
        }));
        Loop {
            events,
            frames,
            updates,
            task,
        }
    }

    #[tokio::test]
    async fn the_loop_turns_a_burst_into_one_rebuild_per_frame() {
        let mut l = start(64);
        for _ in 0..5 {
            l.events.send(Event::Changed).unwrap();
        }
        l.frames.send(1000).await.unwrap();
        assert_eq!(l.updates.recv().await, Some(Update::Rebuild));
        l.events
            .send(Event::Progress(view(1, 100, "receiving")))
            .unwrap();
        l.frames.send(1020).await.unwrap();
        let Some(Update::Progress(list)) = l.updates.recv().await else {
            panic!("expected a progress update");
        };
        assert_eq!((list.len(), list[0].done), (1, 100));
        l.frames.send(1040).await.unwrap();
        drop(l.frames);
        l.task.await.unwrap();
        assert_eq!(l.updates.recv().await, None);
    }

    #[tokio::test]
    async fn a_lagging_receiver_rebuilds_instead_of_losing_the_change() {
        let mut l = start(8);
        for i in 0..40 {
            l.events
                .send(Event::Progress(view(1, i, "receiving")))
                .unwrap();
        }
        l.frames.send(1000).await.unwrap();
        assert_eq!(l.updates.recv().await, Some(Update::Rebuild));
    }
}
