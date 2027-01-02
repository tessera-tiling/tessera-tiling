// SPDX-License-Identifier: GPL-3.0-or-later
//! The ordered intake of the events a compositor-extension bridge receives.
//!
//! The compositor script and the shell extension number the events they push. A bridge trusts
//! the stream only while the numbers arrive in order: after a gap, a replay, an overflowing
//! backlog or an invalidation announced by the peer, something may be lost, so nothing mutates
//! until a snapshot is read after it. The gate keeps that verdict, the backlog a session drains
//! from, and the last known frame of every window, which a move is compared against.
//!
//! One decision is made here so both bridges agree on it: a gap is an `Err`
//! ([`EventSequenceGap`]), never an `Ok`. The event is dropped and a resnapshot is
//! demanded either way; what the adapter answers its own caller is the adapter's contract (the
//! shell-extension adapter hands the fault up, the script bridge acknowledges the push to
//! the script and logs the fault).

use std::collections::HashMap;

use tessera_core::geometry::Rect;

use crate::events::queue::{EventQueue, Eviction, Slot};

/// An event arrived out of order: events between `expected_seq` and `observed_seq` may be lost.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("event sequence gap detected: expected {expected_seq}, observed {observed_seq}")]
pub struct EventSequenceGap {
    pub expected_seq: u64,
    pub observed_seq: u64,
}

/// What an in-order event changes in what the gate keeps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventEffect {
    /// The window has a new frame. `None` for a frame without area, which teaches nothing: the
    /// last known one stays.
    Frame { window: u64, frame: Option<Rect> },
    /// The window is gone.
    Disappeared { window: u64 },
    /// What the peer knew before is gone: only a snapshot read after this is truthful.
    Invalidated,
    /// Nothing the gate tracks.
    Other,
}

/// An event of a numbered stream.
pub trait SequencedEvent {
    /// Its place in the stream; the first event of a session or connection is `1`.
    fn seq(&self) -> u64;

    /// What it changes in what the gate keeps.
    fn effect(&self) -> EventEffect;

    /// Command observations count toward the sequence but stay out of the session queue.
    fn command_only(&self) -> bool {
        false
    }
}

/// How an in-order event was taken in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Intake {
    /// Waiting for the next drain.
    Queued,
    /// Waiting for the next drain, but the backlog was full: the oldest event is gone for good,
    /// so the gate demands a resnapshot.
    Overflowed,
}

/// Sequence check, resnapshot verdict, event backlog and known frames of one bridge session.
#[derive(Debug)]
pub struct EventGate<E> {
    expected_seq: u64,
    resnapshot_required: bool,
    backlog: EventQueue<Slot<E>>,
    frames: HashMap<u64, Rect>,
    frame_reply_before: HashMap<u64, u64>,
}

impl<E: SequencedEvent> EventGate<E> {
    /// A gate for a stream that starts at `1`, holding nothing and demanding no resnapshot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            expected_seq: 1,
            resnapshot_required: false,
            backlog: EventQueue::new(|_, _| Eviction::First),
            frames: HashMap::new(),
            frame_reply_before: HashMap::new(),
        }
    }

    /// Starts a new stream: numbering restarts at `1` and nothing of the previous one survives,
    /// neither its events nor its frames. `resnapshot_required` says whether the new peer's
    /// state must be read before anything mutates.
    pub fn restart(&mut self, resnapshot_required: bool) {
        self.expected_seq = 1;
        self.resnapshot_required = resnapshot_required;
        self.backlog.clear();
        self.frames.clear();
        self.frame_reply_before.clear();
    }

    /// Takes one event in.
    ///
    /// An event out of order is dropped, demands a resnapshot and is reported as
    /// [`EventSequenceGap`]. Only a real gap moves the expectation forward; a replay
    /// (an older number) never rewinds it. An in-order event updates what it names, then waits for
    /// the next [`drain`](Self::drain): the oldest one is dropped when the backlog is full, which
    /// demands a resnapshot as well.
    pub fn ingest(&mut self, event: E) -> Result<Intake, EventSequenceGap> {
        let seq = event.seq();
        if seq != self.expected_seq {
            let gap = EventSequenceGap {
                expected_seq: self.expected_seq,
                observed_seq: seq,
            };
            self.resnapshot_required = true;
            if seq > self.expected_seq {
                self.expected_seq = seq.saturating_add(1);
            }
            // Preserve the position of the break relative to queued drag starts.
            self.backlog.push(Slot::Lost { dropped: 1 });
            return Err(gap);
        }
        // shortcut: at seq == u64::MAX the expectation saturates, so a duplicate of u64::MAX is taken as in order; unreachable in practice.
        self.expected_seq = seq.saturating_add(1);
        match event.effect() {
            EventEffect::Frame {
                window,
                frame: Some(frame),
            } => {
                self.frames.insert(window, frame);
            }
            EventEffect::Disappeared { window } => {
                self.frames.remove(&window);
            }
            EventEffect::Invalidated => self.resnapshot_required = true,
            EventEffect::Frame { frame: None, .. } | EventEffect::Other => {}
        }
        if !event.command_only() && self.backlog.push(Slot::Event(event)) {
            self.resnapshot_required = true;
            return Ok(Intake::Overflowed);
        }
        Ok(Intake::Queued)
    }

    /// Takes events and loss markers in stream order, including any leading overflow.
    pub fn drain(&mut self) -> Vec<Slot<E>> {
        let slots = self
            .backlog
            .drain()
            .filter_map(|slot| match slot {
                Slot::Event(Slot::Event(event)) => {
                    if let EventEffect::Frame { window, .. } = event.effect()
                        && self
                            .frame_reply_before
                            .get(&window)
                            .is_some_and(|before| event.seq() < *before)
                    {
                        return None;
                    }
                    Some(Slot::Event(event))
                }
                Slot::Event(Slot::Lost { dropped }) | Slot::Lost { dropped } => {
                    Some(Slot::Lost { dropped })
                }
            })
            .collect();
        self.frame_reply_before.clear();
        slots
    }

    /// Whether nothing may mutate until a snapshot is read.
    #[must_use]
    pub fn resnapshot_required(&self) -> bool {
        self.resnapshot_required
    }

    /// Demands a resnapshot: what the bridge knows can no longer be trusted.
    pub fn require_resnapshot(&mut self) {
        self.resnapshot_required = true;
    }

    /// Lifts the demand once a snapshot is being read; a gap that lands meanwhile raises it again.
    pub fn clear_resnapshot(&mut self) {
        self.resnapshot_required = false;
    }

    /// The last known frame of `window`.
    #[must_use]
    pub fn frame(&self, window: u64) -> Option<Rect> {
        self.frames.get(&window).copied()
    }

    /// Records a geometry reply at its receipt, after the events already ingested.
    pub fn accept_frame_reply(&mut self, window: u64, frame: Rect) {
        self.set_frame(window, frame);
        self.frame_reply_before.insert(window, self.expected_seq);
    }

    /// Records the frame a window was observed with.
    pub fn set_frame(&mut self, window: u64, frame: Rect) {
        self.frames.insert(window, frame);
    }

    /// Replaces every known frame with the ones a snapshot read.
    pub fn replace_frames(&mut self, frames: impl IntoIterator<Item = (u64, Rect)>) {
        self.frames = frames.into_iter().collect();
    }
}

impl<E: SequencedEvent> Default for EventGate<E> {
    fn default() -> Self {
        Self::new()
    }
}
