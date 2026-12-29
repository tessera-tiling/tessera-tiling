// SPDX-License-Identifier: GPL-3.0-or-later
use crate::conciliation::{SettleOutcome, SettleStatus};
use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::model::Session;
use crate::observed::ObsSeq;
use crate::overflow::{LearnedMaximum, LearnedMinimum};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum LimitMeasurement {
    #[default]
    Idle,
    Opening(SettleOutcome, ObsSeq),
    Deferred(SettleOutcome, ObsSeq),
    Confirming(SettleOutcome, Rect, ObsSeq),
    Corroborating {
        original: Rect,
        reply: SettleOutcome,
        sequence: ObsSeq,
        floor: LearnedMinimum,
        ceiling: LearnedMaximum,
    },
    Measured(Rect, Rect, Option<Rect>),
    Healed(Rect, Rect, Option<Rect>, Option<Rect>),
}

fn measurable_axis(status: SettleStatus, requested: u32, effective: u32) -> bool {
    effective > requested
        || (effective < requested
            && (status == SettleStatus::Rejected
                || requested - effective >= crate::conciliation::CEILING_PROBE_MIN_SHORTFALL))
}

pub(crate) fn confirmed_axes(first: SettleOutcome, second: SettleOutcome) -> (u32, u32) {
    let confirm = |a: u32, b: u32, observed: u32, new: u32| {
        if measurable_axis(first.status, a, observed)
            && a != b
            && observed == new
            && b != new
            && (a < observed) == (b < new)
        {
            new
        } else {
            0
        }
    };
    (
        confirm(
            first.requested.width(),
            second.requested.width(),
            first.effective.width(),
            second.effective.width(),
        ),
        confirm(
            first.requested.height(),
            second.requested.height(),
            first.effective.height(),
            second.effective.height(),
        ),
    )
}

impl Session {
    /// Stores attributed replies until an independent request confirms the same bound.
    pub fn measure_size_reply(&mut self, outcome: SettleOutcome) -> bool {
        use LimitMeasurement::*;
        let sequence = self.observed_seq;
        let Some(window) = self.window_mut(outcome.window) else {
            return false;
        };
        let measurement = &mut window.model.limit_measurement;
        if outcome.status == SettleStatus::Suppressed
            || (outcome.status == SettleStatus::Rejected
                && (outcome.requested.x(), outcome.requested.y())
                    != (outcome.effective.x(), outcome.effective.y()))
        {
            return false;
        }
        let constrained = |sample: SettleOutcome| {
            measurable_axis(
                sample.status,
                sample.requested.width(),
                sample.effective.width(),
            ) || measurable_axis(
                sample.status,
                sample.requested.height(),
                sample.effective.height(),
            )
        };
        let first = match *measurement {
            Confirming(first, target, _) if target == outcome.requested => {
                *measurement = Healed(
                    first.requested,
                    first.effective,
                    Some(target),
                    Some(outcome.effective),
                );
                first
            }
            Deferred(_, _) => return false,
            Opening(first, _) if first.requested == outcome.requested => {
                return false;
            }
            Confirming(first, _, _) if first.requested == outcome.requested => return false,
            Corroborating {
                original, reply, ..
            } if original == outcome.requested || reply.requested == outcome.requested => {
                return false;
            }
            Measured(original, previous, _)
                if original == outcome.requested
                    && (previous.width(), previous.height())
                        == (outcome.effective.width(), outcome.effective.height()) =>
            {
                return false;
            }
            Healed(original, previous, probe, second)
                if original == outcome.requested
                    && ((previous.width(), previous.height())
                        == (outcome.effective.width(), outcome.effective.height())
                        || probe == Some(outcome.effective)
                        || second == Some(outcome.effective)) =>
            {
                return false;
            }
            Measured(_, _, _) | Healed(_, _, _, _) if !constrained(outcome) => return false,
            _ => {
                *measurement = if constrained(outcome) {
                    Opening(outcome, sequence)
                } else {
                    Idle
                };
                return false;
            }
        };
        let (width, height) = confirmed_axes(first, outcome);
        let floor = LearnedMinimum {
            width: if outcome.requested.width() < width {
                width
            } else {
                0
            },
            height: if outcome.requested.height() < height {
                height
            } else {
                0
            },
        };
        let ceiling = LearnedMaximum {
            width: if outcome.requested.width() > width {
                width
            } else {
                0
            },
            height: if outcome.requested.height() > height {
                height
            } else {
                0
            },
        };
        if !floor.is_unknown() || !ceiling.is_unknown() {
            *measurement = Corroborating {
                original: first.requested,
                reply: outcome,
                sequence,
                floor,
                ceiling,
            };
        }
        false
    }

    /// Cancels an unfinished measurement when held or its planned frame changes.
    pub fn cancel_size_measurement(&mut self, id: WindowId, planned: Option<Rect>) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let measurement = &mut window.model.limit_measurement;
        let original = match *measurement {
            LimitMeasurement::Opening(outcome, _)
            | LimitMeasurement::Deferred(outcome, _)
            | LimitMeasurement::Confirming(outcome, _, _) => outcome.requested,
            LimitMeasurement::Corroborating { original, .. }
            | LimitMeasurement::Healed(original, _, _, _) => original,
            LimitMeasurement::Idle | LimitMeasurement::Measured(_, _, _) => return,
        };
        if planned != Some(original) {
            *measurement = LimitMeasurement::Idle;
        }
    }

    /// Retains the opening reply if another frame measurement is still in flight.
    pub fn defer_size_measurement(&mut self, id: WindowId) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if let LimitMeasurement::Confirming(first, _, sequence) = window.model.limit_measurement {
            window.model.limit_measurement = LimitMeasurement::Deferred(first, sequence);
        }
    }

    /// Promotes a distinct settled reply only when a newer inventory confirms it.
    pub fn corroborate_size_reply(&mut self, id: WindowId, planned: Rect, observed: Rect) -> bool {
        let now = self.observed_seq;
        let Some(window) = self.window_mut(id) else {
            return false;
        };
        let LimitMeasurement::Corroborating {
            original,
            reply,
            sequence,
            floor,
            ceiling,
        } = window.model.limit_measurement
        else {
            return false;
        };
        if planned != original {
            window.model.limit_measurement = LimitMeasurement::Idle;
            return false;
        }
        if now <= sequence || reply.effective != observed {
            return false;
        }
        window.model.limit_measurement =
            LimitMeasurement::Measured(original, reply.effective, Some(reply.requested));
        let before = (self.minimum_floor(id), self.maximum_ceiling(id));
        if !floor.is_unknown() {
            self.record_learned_minimum(id, floor);
        }
        if !ceiling.is_unknown() {
            self.record_learned_maximum(id, ceiling);
        }
        before != (self.minimum_floor(id), self.maximum_ceiling(id))
    }

    /// Chooses a retry only from a fresh inventory that corroborates the latest reply.
    pub fn size_measurement_request(
        &mut self,
        id: WindowId,
        observed: Rect,
    ) -> Option<(SettleOutcome, Rect)> {
        use LimitMeasurement::*;
        let sequence = self.observed_seq;
        let window = self.window_mut(id)?;
        let measurement = &mut window.model.limit_measurement;
        let (sample, since, deferred) = match *measurement {
            Opening(sample, since) => (sample, since, false),
            Deferred(sample, since) => (sample, since, true),
            _ => return None,
        };
        if sequence <= since {
            return None;
        }
        if deferred {
            let changed_width = measurable_axis(
                sample.status,
                sample.requested.width(),
                sample.effective.width(),
            ) && observed.width() != sample.effective.width();
            let changed_height = measurable_axis(
                sample.status,
                sample.requested.height(),
                sample.effective.height(),
            ) && observed.height() != sample.effective.height();
            if changed_width || changed_height {
                *measurement = Idle;
                return None;
            }
        } else if observed != sample.effective {
            return None;
        }
        let original = sample.requested;
        let midpoint = |asked: u32, reached: u32| {
            if asked.abs_diff(reached) < 2 || !measurable_axis(sample.status, asked, reached) {
                asked
            } else {
                asked.midpoint(reached)
            }
        };
        let width = midpoint(original.width(), sample.effective.width());
        let height = midpoint(original.height(), sample.effective.height());
        let target = Rect::new(original.x(), original.y(), width, height)?;
        if target == original {
            *measurement = Measured(original, sample.effective, None);
            return None;
        }
        *measurement = Confirming(sample, target, since);
        Some((sample, target))
    }
}
