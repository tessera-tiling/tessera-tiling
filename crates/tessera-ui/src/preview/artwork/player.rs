// SPDX-License-Identifier: GPL-3.0-or-later
use super::{PictureCancellation, PictureContext, PictureSource, Playback};

#[derive(Clone, Debug, PartialEq)]
pub struct PictureSpec {
    pub source: PictureSource,
    pub context: PictureContext,
    pub pixels: (u32, u32),
    pub reduced_motion: bool,
    pub still_bytes: Option<usize>,
    pub frame_bytes: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PictureEvent {
    Input(Box<PictureSpec>),
    Empty,
    Visibility {
        visible: bool,
        attached: bool,
    },
    Occlusion {
        visible: bool,
    },
    SourceChanged,
    ScaleChanged,
    ThemeChanged,
    MotionChanged(bool),
    Prepared {
        ticket: u64,
        duration_ms: u32,
        loop_ms: u32,
        frame_ms: u32,
        letters_pending: bool,
    },
    Queued {
        ticket: u64,
    },
    Busy {
        ticket: u64,
    },
    BudgetBlocked {
        ticket: u64,
    },
    BudgetAvailable {
        ticket: u64,
    },
    Failed {
        ticket: u64,
    },
    /// The time of [`PictureAction::wake_ms`] is over. An adapter may send this late, to keep the
    /// pace of its surface, but never leaves it out: the player decides which frame is due by then,
    /// or that none is.
    Wake,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PictureAction {
    pub prepare: Option<(u64, Playback)>,
    pub show: Option<Playback>,
    pub wake_ms: Option<u64>,
    pub drop: bool,
    /// Discard retained future frames and their reservation before preparing, but keep the visible frame.
    pub discard_non_visible: bool,
    pub clear: bool,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Unavailable,
    Idle,
    Preparing { ticket: u64, playback: Playback },
    Pending { ticket: u64, playback: Playback },
    BudgetWait { ticket: u64, playback: Playback },
    Retry { playback: Playback, deadline: u128 },
    Waiting { deadline: u128 },
    AwaitingLetters,
}

/// How often a still without its letters looks whether the font scan has ended.
const LETTERS_WAIT_MS: u64 = 100;

#[derive(Debug)]
pub struct PicturePlayer {
    visible: bool,
    attached: bool,
    reduced: bool,
    occluded: bool,
    generation: u64,
    timing: Option<(u32, u32, u32)>,
    started: Option<u128>,
    /// How far into its loop the animation was when `started` was taken.
    ahead_ms: u32,
    /// The animation of the still in preparation is asked for after it.
    still_first: bool,
    /// The last picture shown is a still.
    at_rest: bool,
    /// When a picture was first asked for in a place that shows none yet.
    created: Option<u128>,
    /// `created` of a picture whose first frame lacks its letters, until it has them.
    letters_missing: Option<u128>,
    visible_since: Option<u128>,
    /// When the frame in preparation was asked for.
    asked: u128,
    phase: Phase,
    spec: Option<PictureSpec>,
    displayed: Option<PictureSource>,
    early_budget_wake: Option<u64>,
    cancellation: PictureCancellation,
}

impl Drop for PicturePlayer {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

impl Default for PicturePlayer {
    fn default() -> Self {
        Self {
            visible: false,
            attached: false,
            reduced: false,
            occluded: false,
            generation: 0,
            timing: None,
            started: None,
            ahead_ms: 0,
            still_first: false,
            at_rest: false,
            created: None,
            letters_missing: None,
            visible_since: None,
            asked: 0,
            spec: None,
            displayed: None,
            early_budget_wake: None,
            cancellation: PictureCancellation::default(),
            phase: Phase::Idle,
        }
    }
}

impl PicturePlayer {
    pub fn spec(&self) -> Option<&PictureSpec> {
        self.spec.as_ref()
    }

    pub fn cancellation(&self) -> PictureCancellation {
        self.cancellation.clone()
    }

    fn prepare(&mut self, playback: Playback) -> PictureAction {
        self.early_budget_wake = None;
        self.generation = self.generation.wrapping_add(1);
        let ticket = self.generation;
        self.phase = Phase::Preparing { ticket, playback };
        PictureAction {
            prepare: Some((ticket, playback)),
            ..PictureAction::default()
        }
    }

    /// Where the animation is on its own timeline, once it has started.
    fn elapsed(&self, now_ms: u128) -> Option<u128> {
        let started = self.started?;
        Some(now_ms.saturating_sub(started) + u128::from(self.ahead_ms))
    }

    fn frame_bytes(&self) -> Option<usize> {
        self.spec.as_ref()?.frame_bytes
    }

    fn reset(&mut self) -> PictureAction {
        if self.spec.is_none() && self.displayed.is_none() && matches!(self.phase, Phase::Idle) {
            return PictureAction::default();
        }
        self.cancellation.cancel();
        self.early_budget_wake = None;
        self.cancellation = PictureCancellation::default();
        self.phase = if self.spec.as_ref().is_some_and(|spec| {
            spec.still_bytes
                .is_none_or(|bytes| bytes > super::PREPARED_BYTES_LIMIT)
        }) {
            Phase::Unavailable
        } else {
            Phase::Idle
        };
        self.timing = None;
        self.started = None;
        self.ahead_ms = 0;
        self.still_first = false;
        let mut action = if self.visible
            && self.attached
            && self.spec.is_some()
            && !matches!(self.phase, Phase::Unavailable)
        {
            let animates = !self.reduced
                && !self.occluded
                && self
                    .frame_bytes()
                    .is_some_and(|bytes| bytes <= super::PREPARED_BYTES_LIMIT);
            // A place that shows nothing gets its still first, the same for every toolkit. One that
            // shows a still goes on from it: the start of a loop is an empty screen.
            self.still_first = animates && (self.displayed.is_none() || self.at_rest);
            self.prepare(if animates && !self.still_first {
                Playback::At(0)
            } else {
                Playback::Still
            })
        } else {
            PictureAction::default()
        };
        action.drop = true;
        action.discard_non_visible = true;
        action
    }

    fn clear_input(&mut self) -> PictureAction {
        if self.spec.is_none() && self.displayed.is_none() {
            return PictureAction::default();
        }
        self.spec = None;
        self.created = None;
        self.letters_missing = None;
        let clear = self.displayed.is_some();
        let mut action = self.reset();
        self.displayed = None;
        action.clear = clear;
        action
    }

    pub fn event(&mut self, now_ms: u128, event: PictureEvent) -> PictureAction {
        let action = self.step(now_ms, event);
        if let Some((ticket, playback)) = action.prepare {
            tracing::trace!(target: "tessera_ui::artwork_first_frame", picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())), diagnostic = %"request", ticket, ?playback);
            self.asked = now_ms;
        }
        action
    }

    fn step(&mut self, now_ms: u128, event: PictureEvent) -> PictureAction {
        if matches!(&event, PictureEvent::Wake) {
            tracing::trace!(target: "tessera_ui::artwork_playback", picture = ?self.spec.as_ref().map(|spec| spec.source.id()), "picture playback tick");
        }
        match event {
            PictureEvent::Input(spec) => {
                if !spec.source.has_picture() {
                    return self.clear_input();
                }
                if self.spec.as_ref() == Some(spec.as_ref()) {
                    return PictureAction::default();
                }
                if self.displayed.is_none() {
                    self.created.get_or_insert(now_ms);
                } else if self
                    .spec
                    .as_ref()
                    .is_some_and(|old| old.pixels != spec.pixels)
                {
                    tracing::debug!(
                        target: "tessera_ui::artwork_first_frame",
                        picture = %spec.source.id(),
                        resized = ?spec.pixels,
                        "picture place resized after its first frame"
                    );
                }
                if self
                    .spec
                    .as_ref()
                    .is_some_and(|old| !old.source.same_subject(&spec.source))
                {
                    self.letters_missing = None;
                }
                self.reduced = spec.reduced_motion;
                self.spec = Some(*spec);
                let mut action = self.reset();
                if matches!(self.phase, Phase::Unavailable) {
                    tracing::warn!("artwork picture exceeds the shared byte budget");
                    action.clear = self.displayed.as_ref().is_some_and(|displayed| {
                        !displayed.same_subject(&self.spec.as_ref().expect("input set").source)
                    });
                    if action.clear {
                        self.displayed = None;
                    }
                }
                action
            }
            PictureEvent::Empty => self.clear_input(),
            PictureEvent::Visibility { visible, attached } => {
                if (self.visible, self.attached) == (visible, attached) {
                    return PictureAction::default();
                }
                self.visible = visible;
                self.attached = attached;
                self.visible_since = (visible && attached).then_some(now_ms);
                self.reset()
            }
            PictureEvent::Occlusion { visible } => {
                let occluded = !visible;
                if self.occluded == occluded {
                    return PictureAction::default();
                }
                self.occluded = occluded;
                self.reset()
            }
            PictureEvent::SourceChanged
            | PictureEvent::ScaleChanged
            | PictureEvent::ThemeChanged => self.reset(),
            PictureEvent::MotionChanged(reduced) => {
                if self.reduced == reduced {
                    return PictureAction::default();
                }
                self.reduced = reduced;
                self.reset()
            }
            PictureEvent::Queued { ticket } => {
                if let Phase::Preparing {
                    ticket: current,
                    playback,
                } = self.phase
                    && current == ticket
                {
                    self.phase = Phase::Pending { ticket, playback };
                    PictureAction {
                        wake_ms: Some(10),
                        ..PictureAction::default()
                    }
                } else {
                    PictureAction::default()
                }
            }
            PictureEvent::Busy { ticket } => {
                if let Phase::Preparing {
                    ticket: current,
                    playback,
                } = self.phase
                    && current == ticket
                {
                    self.phase = Phase::Retry {
                        playback,
                        deadline: now_ms.saturating_add(20),
                    };
                    PictureAction {
                        wake_ms: Some(20),
                        ..PictureAction::default()
                    }
                } else {
                    PictureAction::default()
                }
            }
            PictureEvent::BudgetBlocked { ticket } => {
                if let Phase::Preparing {
                    ticket: current,
                    playback,
                } = self.phase
                    && current == ticket
                {
                    if self.early_budget_wake.take() == Some(ticket) {
                        return PictureAction {
                            prepare: Some((ticket, playback)),
                            ..PictureAction::default()
                        };
                    }
                    self.phase = Phase::BudgetWait { ticket, playback };
                }
                PictureAction::default()
            }
            PictureEvent::BudgetAvailable { ticket } => match self.phase {
                Phase::Preparing {
                    ticket: current, ..
                } if current == ticket => {
                    self.early_budget_wake = Some(ticket);
                    PictureAction::default()
                }
                Phase::BudgetWait {
                    ticket: current,
                    playback,
                } if current == ticket => {
                    self.phase = Phase::Preparing { ticket, playback };
                    PictureAction {
                        prepare: Some((ticket, playback)),
                        ..PictureAction::default()
                    }
                }
                _ => PictureAction::default(),
            },
            PictureEvent::Failed { ticket } => {
                let playback = match self.phase {
                    Phase::Preparing {
                        ticket: current,
                        playback,
                    }
                    | Phase::Pending {
                        ticket: current,
                        playback,
                    } if current == ticket => playback,
                    _ => return PictureAction::default(),
                };
                tracing::trace!(target: "tessera_ui::artwork_first_frame", picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())), diagnostic = %"failed", ticket, ?playback);
                if matches!(playback, Playback::At(_)) {
                    return self.prepare(Playback::Still);
                }
                self.phase = Phase::Idle;
                let clear = self.displayed.take().is_some();
                PictureAction {
                    clear,
                    ..PictureAction::default()
                }
            }
            PictureEvent::Prepared {
                ticket,
                duration_ms,
                loop_ms,
                frame_ms,
                letters_pending,
            } => {
                let (current, playback) = match self.phase {
                    Phase::Preparing { ticket, playback } | Phase::Pending { ticket, playback } => {
                        (ticket, playback)
                    }
                    _ => return PictureAction::default(),
                };
                if ticket != current {
                    return PictureAction::default();
                }
                tracing::trace!(
                    target: "tessera_ui::artwork_first_frame",
                    picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())),
                    pixels = ?self.spec.as_ref().map(|spec| spec.pixels),
                    ?playback,
                    prepare_ms = now_ms.saturating_sub(self.asked) as u64,
                    "picture frame prepared"
                );
                // Showing a completed frame keeps slow animations moving; request the due frame next.
                let due = self.elapsed(now_ms).map(|elapsed| {
                    Playback::scheduled(duration_ms, loop_ms, frame_ms, elapsed, self.reduced)
                });
                if matches!(playback, Playback::At(_)) && due == Some(Playback::Still) {
                    return self.prepare(Playback::Still);
                }
                self.timing = Some((duration_ms, loop_ms, frame_ms.max(1)));
                self.displayed = self.spec.as_ref().map(|spec| spec.source.clone());
                self.at_rest = matches!(playback, Playback::Still);
                let wake_ms = if std::mem::take(&mut self.still_first) {
                    let delay = if loop_ms > 0 {
                        // The still is the moment every window has arrived: the loop goes on from
                        // there, with its hold, and does not bring the windows in again.
                        self.started = Some(now_ms);
                        self.ahead_ms = duration_ms;
                        let interval = frame_ms.max(1);
                        interval - duration_ms % interval
                    } else {
                        // Without a loop the animation is asked for on the next turn and its clock
                        // starts with its own first frame.
                        0
                    };
                    self.phase = Phase::Waiting {
                        deadline: now_ms.saturating_add(u128::from(delay)),
                    };
                    Some(u64::from(delay))
                } else {
                    self.started.get_or_insert(now_ms);
                    if matches!(playback, Playback::Still) || (duration_ms == 0 && loop_ms == 0) {
                        // An occluded picture asks again by itself when it can be seen.
                        let wait = letters_pending && !self.occluded;
                        self.phase = if wait {
                            Phase::AwaitingLetters
                        } else {
                            Phase::Idle
                        };
                        wait.then_some(LETTERS_WAIT_MS)
                    } else {
                        let interval = u128::from(frame_ms.max(1));
                        let elapsed = self.elapsed(now_ms).expect("the clock has started");
                        let delay = if due.is_some_and(|frame| frame != playback) {
                            0
                        } else {
                            interval - elapsed % interval
                        };
                        self.phase = Phase::Waiting {
                            deadline: now_ms.saturating_add(delay),
                        };
                        Some(delay as u64)
                    }
                };
                // After a failed scan the worker leaves the letters out for good.
                if !letters_pending
                    && super::FontScan::now() != super::FontScan::Failed
                    && let Some(created) = self.letters_missing.take()
                {
                    tracing::trace!(target: "tessera_ui::artwork_first_frame", picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())), diagnostic = %"letters", created_ms = now_ms.saturating_sub(created) as u64);
                }
                if let Some(created) = self.created.take() {
                    if letters_pending {
                        self.letters_missing = Some(created);
                        tracing::trace!(target: "tessera_ui::artwork_first_frame", picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())), diagnostic = %"without_letters", ?playback);
                    }
                    let seen = self.visible_since.unwrap_or(created).max(created);
                    tracing::debug!(
                        target: "tessera_ui::artwork_first_frame",
                        picture = self.spec.as_ref().map(|spec| tracing::field::display(spec.source.id())),
                        ?playback,
                        created_ms = now_ms.saturating_sub(created) as u64,
                        visible_ms = now_ms.saturating_sub(seen) as u64,
                        "picture first frame"
                    );
                }
                PictureAction {
                    show: Some(playback),
                    wake_ms,
                    ..PictureAction::default()
                }
            }
            PictureEvent::Wake => match self.phase {
                Phase::Pending { .. } => PictureAction {
                    wake_ms: Some(10),
                    ..PictureAction::default()
                },
                Phase::Retry { playback, deadline } if now_ms >= deadline => self.prepare(playback),
                Phase::Waiting { deadline } if now_ms >= deadline => {
                    let Some(elapsed) = self.elapsed(now_ms) else {
                        return self.prepare(Playback::At(0));
                    };
                    let (duration, loop_ms, frame_ms) = self.timing.expect("waiting has timing");
                    self.prepare(Playback::scheduled(
                        duration,
                        loop_ms,
                        frame_ms,
                        elapsed,
                        self.reduced,
                    ))
                }
                Phase::AwaitingLetters if super::FontScan::now() != super::FontScan::Running => {
                    self.prepare(Playback::Still)
                }
                Phase::AwaitingLetters => PictureAction {
                    wake_ms: Some(LETTERS_WAIT_MS),
                    ..PictureAction::default()
                },
                Phase::Retry { deadline, .. } | Phase::Waiting { deadline } => PictureAction {
                    wake_ms: Some(
                        u64::try_from(deadline.saturating_sub(now_ms)).unwrap_or(u64::MAX),
                    ),
                    ..PictureAction::default()
                },
                _ => PictureAction::default(),
            },
        }
    }
}
