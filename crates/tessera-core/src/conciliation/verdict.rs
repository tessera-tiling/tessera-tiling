// SPDX-License-Identifier: GPL-3.0-or-later
use crate::overflow::{LearnedMaximum, LearnedMinimum};

use super::settle::{SettleOutcome, SettleStatus};

/// What an answered frame request teaches about the window's size bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// The answer says nothing about the bounds and asks for nothing: a
    /// request that was not sent on purpose, or a clamp that came back
    /// smaller.
    ///
    /// A `Clamped` answer that came back smaller is a documented slack, not a
    /// learned grain: the window's real size step is unknown, so the request
    /// stays unlearned and the smaller frame is settled as an explained
    /// `Clamped`. Neither floor nor ceiling is taught — a size-step snap is
    /// not a hard maximum, and freezing it would stop the window from ever
    /// receiving a larger slot.
    Nothing,
    /// The window manager applied the frame: its size caps the floor, because
    /// a window that sits at a size smaller than the learned floor proves the
    /// floor wrong. The same size raises a learned ceiling that sits below it.
    Fits(LearnedMinimum),
    /// The window manager refused or clamped the request. The refusal asks
    /// for the single retile the overflow handling may schedule; `floor` is
    /// the minimum it teaches and `ceiling` the maximum, when it teaches one.
    Refused {
        floor: Option<LearnedMinimum>,
        ceiling: Option<LearnedMaximum>,
    },
}

impl Verdict {
    /// The verdict on one answer. It depends on the answer alone.
    #[must_use]
    pub fn of(outcome: SettleOutcome) -> Self {
        match outcome.status {
            SettleStatus::Applied => Self::Fits(LearnedMinimum {
                width: outcome.effective.width(),
                height: outcome.effective.height(),
            }),
            SettleStatus::Suppressed => Self::Nothing,
            SettleStatus::Clamped => {
                let floor = learned_minimum(outcome);
                let ceiling = learned_maximum(outcome);
                if floor.is_none() && ceiling.is_none() {
                    Self::Nothing
                } else {
                    Self::Refused { floor, ceiling }
                }
            }
            SettleStatus::Rejected => Self::Refused {
                floor: learned_minimum(outcome),
                ceiling: learned_maximum(outcome),
            },
        }
    }

    /// The minimum the answer teaches, when it teaches one.
    #[must_use]
    pub fn floor(self) -> Option<LearnedMinimum> {
        match self {
            Self::Refused { floor, .. } => floor,
            Self::Nothing | Self::Fits(_) => None,
        }
    }

    /// The maximum the answer teaches, when it teaches one.
    #[must_use]
    pub fn ceiling(self) -> Option<LearnedMaximum> {
        match self {
            Self::Refused { ceiling, .. } => ceiling,
            Self::Nothing | Self::Fits(_) => None,
        }
    }
}

/// The minimum a refusal teaches, when the refusal teaches one.
///
/// A refusal teaches a floor when the manager produced a frame *larger* than
/// the one that was asked for: that is the window's real minimum size. The
/// window manager reports this as `Clamped` when the frame changed, and the
/// manager demonstrably processed the request.
///
/// `Rejected` means the window kept the frame it already had, which is only
/// evidence of a minimum when the request asked for nothing but a smaller
/// size: the window already sat at the requested origin. A rejection that
/// also left the origin where it was says the manager never applied the
/// request at all — some managers drop move/resize requests while the user
/// is moving or resizing the window, and a slow client can
/// outlive the settle deadline — so its old size is not a minimum. Learning it
/// would freeze a stale width as a floor that never shrinks back.
///
/// A manager that returned something smaller said nothing about the minimum,
/// so no floor is learned. Only the dimension that was refused is learned. A
/// window that refused to shrink horizontally says nothing about its minimum
/// height, and treating its current height as a minimum would make every
/// layout that stacks windows believe it does not fit.
fn learned_minimum(outcome: SettleOutcome) -> Option<LearnedMinimum> {
    let requested = outcome.requested;
    let effective = outcome.effective;
    let processed = match outcome.status {
        SettleStatus::Clamped => true,
        SettleStatus::Rejected => (effective.x(), effective.y()) == (requested.x(), requested.y()),
        SettleStatus::Applied | SettleStatus::Suppressed => false,
    };
    if !processed {
        return None;
    }
    let width = if effective.width() > requested.width() {
        effective.width()
    } else {
        0
    };
    let height = if effective.height() > requested.height() {
        effective.height()
    } else {
        0
    };
    if width == 0 && height == 0 {
        return None;
    }
    Some(LearnedMinimum { width, height })
}

/// The maximum a refusal teaches, when the refusal teaches one.
///
/// The dual of [`learned_minimum`]: a refusal teaches a ceiling when the
/// manager produced a frame *smaller* than the one that was asked for and the
/// request asked to *grow* the window. A `Rejected` answer that kept the
/// window at the requested origin while the size stayed below the request is
/// the hard signal — the manager did not move at all — so the kept size is
/// the largest the window will sit at. A `Clamped` answer that came back
/// smaller is deliberately not treated as a ceiling: a size-step snap (a
/// terminal answering 941 with 937) is not a maximum, and freezing it would
/// stop the window from ever receiving a larger slot.
fn learned_maximum(outcome: SettleOutcome) -> Option<LearnedMaximum> {
    let requested = outcome.requested;
    let effective = outcome.effective;
    let at_requested_origin = (effective.x(), effective.y()) == (requested.x(), requested.y());
    if !at_requested_origin {
        return None;
    }
    let width = if effective.width() < requested.width() {
        effective.width()
    } else {
        0
    };
    let height = if effective.height() < requested.height() {
        effective.height()
    } else {
        0
    };
    if width == 0 && height == 0 {
        return None;
    }
    // Only a rejection (nothing changed) teaches a ceiling; a clamp that came
    // back smaller may be a size step.
    if outcome.status != SettleStatus::Rejected {
        return None;
    }
    Some(LearnedMaximum { width, height })
}

/// The smallest shortfall, in pixels, that justifies a confirming request. A
/// size-step snap (a terminal answering 941 with 937) is smaller than a step,
/// so a shortfall below this never probes and never teaches a ceiling alone.
pub const CEILING_PROBE_MIN_SHORTFALL: u32 = 24;

/// What one axis has seen of a window that answered a request smaller.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct AxisWitness {
    requested: u32,
    effective: u32,
    /// The size of the confirming request the layout should place, or zero.
    probe: u32,
    /// The requested size a confirming request showed the window does accept.
    refuted: u32,
}

impl AxisWitness {
    /// Records one answer on this axis; returns the ceiling it teaches, or zero.
    fn observe(&mut self, requested: u32, effective: u32) -> u32 {
        if effective >= requested {
            if self.probe != 0 && requested == self.probe {
                self.refuted = self.requested;
            }
            *self = Self {
                refuted: self.refuted,
                ..Self::default()
            };
            return 0;
        }
        if self.requested != 0 && self.effective == effective && self.requested != requested {
            *self = Self::default();
            return effective;
        }
        let shortfall = requested - effective;
        let probe = if shortfall >= CEILING_PROBE_MIN_SHORTFALL && self.refuted != requested {
            effective + shortfall / 2
        } else {
            0
        };
        *self = Self {
            requested,
            effective,
            probe,
            refuted: self.refuted,
        };
        0
    }
}

/// Learns a ceiling from smaller `Clamped` answers: only when the same
/// effective size repeats for two different requested sizes. One clamp alone
/// may be a size-step snap and teaches nothing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CeilingWitness {
    width: AxisWitness,
    height: AxisWitness,
}

impl CeilingWitness {
    /// Records an `Applied` or `Clamped` answer; returns the ceiling it teaches.
    pub fn observe(&mut self, outcome: SettleOutcome) -> LearnedMaximum {
        LearnedMaximum {
            width: self
                .width
                .observe(outcome.requested.width(), outcome.effective.width()),
            height: self
                .height
                .observe(outcome.requested.height(), outcome.effective.height()),
        }
    }

    /// The width and height of the pending confirming request, zero when none.
    #[must_use]
    pub fn probe(&self) -> LearnedMaximum {
        LearnedMaximum {
            width: self.width.probe,
            height: self.height.probe,
        }
    }
}

/// What one answer says about a floor on one axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloorJudgement {
    /// A real minimum: learn this size.
    Teach(u32),
    /// The learned floor is not stable: forget it.
    Drop,
    /// Not enough evidence: change nothing.
    Ignore,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct AxisFloor {
    suspect: bool,
    requested: u32,
    effective: u32,
}

impl AxisFloor {
    fn observe(&mut self, learned: u32, requested: u32, effective: u32) -> FloorJudgement {
        // A window asked for the floor it taught that answers bigger again has no stable
        // minimum: the answer follows something else (a user drag, a size step).
        if learned != 0 && effective > learned && requested <= learned {
            *self = Self {
                suspect: true,
                requested,
                effective,
            };
            return FloorJudgement::Drop;
        }
        if !self.suspect {
            return FloorJudgement::Teach(effective);
        }
        if self.effective == effective && self.requested != requested {
            self.suspect = false;
            return FloorJudgement::Teach(effective);
        }
        self.requested = requested;
        self.effective = effective;
        FloorJudgement::Ignore
    }
}

/// Judges the floors a clamp teaches. The first clamp teaches a floor, but a window that answers
/// bigger again when asked for that floor (the ratchet of a live drag read as a clamp) loses it,
/// and afterwards a floor is learned only when the same size repeats for two different requests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FloorWitness {
    width: AxisFloor,
    height: AxisFloor,
}

impl FloorWitness {
    /// Judges one answer on each axis; `learned` is the floor known so far.
    pub fn observe(
        &mut self,
        learned: (u32, u32),
        requested: (u32, u32),
        effective: (u32, u32),
    ) -> (FloorJudgement, FloorJudgement) {
        let axis = |witness: &mut AxisFloor, learned, requested, effective| {
            if effective > requested {
                witness.observe(learned, requested, effective)
            } else {
                FloorJudgement::Ignore
            }
        };
        (
            axis(&mut self.width, learned.0, requested.0, effective.0),
            axis(&mut self.height, learned.1, requested.1, effective.1),
        )
    }
}
