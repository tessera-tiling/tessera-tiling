// SPDX-License-Identifier: GPL-3.0-or-later
//! Learned and declared size limits: the minimum floors and maximum ceilings each
//! window reported or was observed to clamp to.

use super::Session;
use crate::layout::WindowId;

impl Session {
    /// The minimum size learned for `window`, when one is known.
    pub fn learned_minimum(&self, window: WindowId) -> Option<crate::overflow::LearnedMinimum> {
        self.window(window).and_then(|w| w.model.learned_minimum)
    }

    /// Records the minimum size `window` declares, replacing the previous
    /// declaration (a client may change its hints at any time). An unknown
    /// (all zero) minimum clears the entry.
    pub fn set_declared_minimum(
        &mut self,
        window: WindowId,
        minimum: crate::overflow::LearnedMinimum,
    ) {
        if let Some(win) = self.window_mut(window) {
            let declared = (!minimum.is_unknown()).then_some(minimum);
            if win.model.declared_minimum != declared
                && matches!(
                    win.model.limit_measurement,
                    super::limit_measurement::LimitMeasurement::Healed(..)
                )
            {
                win.model.limit_measurement = super::limit_measurement::LimitMeasurement::Idle;
            }
            win.model.declared_minimum = declared;
        }
    }

    /// The minimum size `window` must keep: what it declares, raised by what
    /// the window manager taught, per dimension.
    pub fn minimum_floor(&self, window: WindowId) -> crate::overflow::LearnedMinimum {
        let Some(win) = self.window(window) else {
            return crate::overflow::LearnedMinimum::default();
        };
        let declared = win.model.declared_minimum.unwrap_or_default();
        let learned = win.model.learned_minimum.unwrap_or_default();
        let declared_max = win.model.declared_maximum.unwrap_or_default();
        let merge = |declared: u32, learned: u32, ceiling: u32| {
            if ceiling == 0 || learned <= ceiling {
                declared.max(learned)
            } else {
                declared
            }
        };
        crate::overflow::LearnedMinimum {
            width: merge(declared.width, learned.width, declared_max.width),
            height: merge(declared.height, learned.height, declared_max.height),
        }
    }

    /// The same native layout without this window's learned height cap.
    pub fn full_height_recheck(&self, window: WindowId) -> Option<crate::geometry::Rect> {
        let snapshot = self.window(window)?;
        let learned = snapshot.model.learned_maximum?;
        if learned.height == 0
            || snapshot
                .model
                .declared_maximum
                .is_some_and(|max| max.height != 0)
        {
            return None;
        }
        let mut candidate = self.clone();
        candidate.window_mut(window)?.model.learned_maximum =
            Some(crate::overflow::LearnedMaximum {
                width: learned.width,
                height: 0,
            });
        let frame = candidate
            .placements_for_output(snapshot.output())
            .ok()?
            .into_iter()
            .find(|p| p.window == window)?
            .frame;
        (frame.height() > learned.height).then_some(frame)
    }

    /// A fresh size can disprove a learned bound without a geometry request.
    pub fn disprove_observed_limits(&mut self, id: WindowId) -> Option<crate::OutputId> {
        let window = self.window_mut(id)?;
        let frame = window.observed.frame?;
        if window.observed.fullscreen.is_known_true() || window.observed.maximized.is_known_true() {
            return None;
        }
        let mut changed = false;
        if let Some(mut limit) = window.model.learned_maximum {
            if limit.width != 0 && frame.width() > limit.width {
                limit.width = 0;
                changed = true;
            }
            if limit.height != 0 && frame.height() > limit.height {
                limit.height = 0;
                changed = true;
            }
            window.model.learned_maximum = (!limit.is_unknown()).then_some(limit);
        }
        if let Some(mut limit) = window.model.learned_minimum {
            if limit.width != 0 && frame.width() < limit.width && !window.placement().is_tiled() {
                limit.width = 0;
                changed = true;
            }
            if limit.height != 0 && frame.height() < limit.height && !window.placement().is_tiled()
            {
                limit.height = 0;
                changed = true;
            }
            window.model.learned_minimum = (!limit.is_unknown()).then_some(limit);
        }
        if changed
            && let super::limit_measurement::LimitMeasurement::Measured(original, effective, probe) =
                window.model.limit_measurement
        {
            window.model.limit_measurement = super::limit_measurement::LimitMeasurement::Healed(
                original, effective, probe, None,
            );
        }
        changed.then(|| window.output())
    }

    /// Records the minimum size learned for `window`.
    ///
    /// The dimensions are merged: a window that first refused to shrink
    /// horizontally and later refused vertically keeps both minimums. A zero
    /// width and height carries no information, so it clears the entry
    /// instead of storing an unknown minimum.
    pub fn record_learned_minimum(
        &mut self,
        window: WindowId,
        minimum: crate::overflow::LearnedMinimum,
    ) {
        let Some(win) = self.window_mut(window) else {
            return;
        };
        if minimum.is_unknown() {
            return;
        }
        let mut entry = win.model.learned_minimum.unwrap_or_default();
        entry.width = entry.width.max(minimum.width);
        entry.height = entry.height.max(minimum.height);
        win.model.learned_minimum = Some(entry);
    }

    /// Learns the floor a clamp taught for `window` after judging it (see
    /// [`crate::conciliation::FloorWitness`]): returns whether the learned minimum changed.
    pub fn learn_floor(
        &mut self,
        window: WindowId,
        requested: crate::geometry::Rect,
        minimum: crate::overflow::LearnedMinimum,
    ) -> bool {
        use crate::conciliation::FloorJudgement::{Drop, Ignore, Teach};
        let sequence = self.observed_seq;
        let Some(win) = self.window_mut(window) else {
            return false;
        };
        let before = win.model.learned_minimum;
        let mut entry = before.unwrap_or_default();
        let effective = (
            requested.width().max(minimum.width),
            requested.height().max(minimum.height),
        );
        let (width, height) = win.model.floor_witness.observe(
            sequence,
            (requested.width(), requested.height()),
            effective,
        );
        for (judgement, slot) in [(width, &mut entry.width), (height, &mut entry.height)] {
            match judgement {
                Teach(size) => *slot = (*slot).max(size),
                Drop => *slot = 0,
                Ignore => {}
            }
        }
        win.model.learned_minimum = (!entry.is_unknown()).then_some(entry);
        win.model.learned_minimum != before
    }

    /// Lowers the learned minimum of `window` to a frame it demonstrably accepted.
    ///
    /// A floor only grows through [`Self::record_learned_minimum`]; a frame the
    /// window manager applied narrower (or shorter) than the floor proves that
    /// dimension of the floor wrong, so it is capped at the accepted size.
    pub fn cap_learned_minimum(
        &mut self,
        window: WindowId,
        accepted: crate::overflow::LearnedMinimum,
    ) {
        let Some(win) = self.window_mut(window) else {
            return;
        };
        if let Some(mut entry) = win.model.learned_minimum {
            entry.width = entry.width.min(accepted.width);
            entry.height = entry.height.min(accepted.height);
            win.model.learned_minimum = (!entry.is_unknown()).then_some(entry);
        }
    }

    /// The maximum size learned for `window`, when one is known.
    pub fn learned_maximum(&self, window: WindowId) -> Option<crate::overflow::LearnedMaximum> {
        self.window(window).and_then(|w| w.model.learned_maximum)
    }

    /// Records the maximum size `window` declares, replacing the previous
    /// declaration (a client may change its hints at any time). An unknown
    /// (all zero) maximum clears the entry.
    pub fn set_declared_maximum(
        &mut self,
        window: WindowId,
        maximum: crate::overflow::LearnedMaximum,
    ) {
        if let Some(win) = self.window_mut(window) {
            let declared = (!maximum.is_unknown()).then_some(maximum);
            if win.model.declared_maximum != declared
                && matches!(
                    win.model.limit_measurement,
                    super::limit_measurement::LimitMeasurement::Healed(..)
                )
            {
                win.model.limit_measurement = super::limit_measurement::LimitMeasurement::Idle;
            }
            win.model.declared_maximum = declared;
        }
    }

    /// The maximum size `window` may take, per dimension: what it declares, or
    /// when it declares nothing what the window manager taught. Zero means unlimited.
    pub fn maximum_ceiling(&self, window: WindowId) -> crate::overflow::LearnedMaximum {
        let Some(win) = self.window(window) else {
            return crate::overflow::LearnedMaximum::default();
        };
        let merge = |declared: u32, learned: u32| if declared == 0 { learned } else { declared };
        let declared = win.model.declared_maximum.unwrap_or_default();
        let learned = win.model.learned_maximum.unwrap_or_default();
        crate::overflow::LearnedMaximum {
            width: merge(declared.width, learned.width),
            height: merge(declared.height, learned.height),
        }
    }

    /// Judges one `Applied` or `Clamped` answer for `window`: a smaller answer
    /// that repeats the same size at two requested sizes teaches a ceiling on
    /// an axis the backend declared none for. Returns whether a ceiling was
    /// learned, so the caller can retile.
    pub fn observe_clamp(
        &mut self,
        window: WindowId,
        outcome: crate::conciliation::SettleOutcome,
    ) -> bool {
        let Some(win) = self.window_mut(window) else {
            return false;
        };
        let taught = win.model.ceiling_witness.observe(outcome);
        let declared = win.model.declared_maximum.unwrap_or_default();
        let taught = crate::overflow::LearnedMaximum {
            width: if declared.width == 0 { taught.width } else { 0 },
            height: if declared.height == 0 {
                taught.height
            } else {
                0
            },
        };
        if taught.is_unknown() {
            return false;
        }
        self.record_learned_maximum(window, taught);
        true
    }

    /// Records the maximum size learned for `window`.
    ///
    /// The dimensions are merged by the tighter bound: a window that first
    /// refused to grow horizontally and later refused vertically keeps both
    /// ceilings. A zero width and height carries no information, so it clears
    /// the entry instead of storing an unknown maximum.
    pub fn record_learned_maximum(
        &mut self,
        window: WindowId,
        maximum: crate::overflow::LearnedMaximum,
    ) {
        let Some(win) = self.window_mut(window) else {
            return;
        };
        if maximum.is_unknown() {
            win.model.learned_maximum = None;
            return;
        }
        let mut entry = win.model.learned_maximum.unwrap_or_default();
        entry.width = if maximum.width == 0 {
            entry.width
        } else if entry.width == 0 {
            maximum.width
        } else {
            entry.width.min(maximum.width)
        };
        entry.height = if maximum.height == 0 {
            entry.height
        } else if entry.height == 0 {
            maximum.height
        } else {
            entry.height.min(maximum.height)
        };
        win.model.learned_maximum = Some(entry);
    }

    /// Drops only the learned ceiling axes that `accepted` exceeds.
    pub fn disprove_learned_maximum(&mut self, window: WindowId, accepted: crate::geometry::Rect) {
        let Some(win) = self.window_mut(window) else {
            return;
        };
        if let Some(mut entry) = win.model.learned_maximum {
            if accepted.width() > entry.width {
                entry.width = 0;
            }
            if accepted.height() > entry.height {
                entry.height = 0;
            }
            win.model.learned_maximum = (!entry.is_unknown()).then_some(entry);
        }
    }
}
