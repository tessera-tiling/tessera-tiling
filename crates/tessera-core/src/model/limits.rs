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
            win.model.declared_minimum = (!minimum.is_unknown()).then_some(minimum);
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
        crate::overflow::LearnedMinimum {
            width: declared.width.max(learned.width),
            height: declared.height.max(learned.height),
        }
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
            win.model.learned_minimum = None;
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
            (entry.width, entry.height),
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
            win.model.declared_maximum = (!maximum.is_unknown()).then_some(maximum);
        }
    }

    /// The maximum size `window` may take, per dimension: what it declares, or
    /// when it declares nothing what the window manager taught. Zero means unlimited.
    pub fn maximum_ceiling(&self, window: WindowId) -> crate::overflow::LearnedMaximum {
        let Some(win) = self.window(window) else {
            return crate::overflow::LearnedMaximum::default();
        };
        // A declared ceiling is authoritative; a learned one only fills a gap,
        // and a pending confirming request stands in until the clamp is judged.
        let probe = win.model.ceiling_witness.probe();
        let merge = |declared: u32, learned: u32, probe: u32| match (declared, learned) {
            (0, 0) => probe,
            (0, l) => l,
            (d, _) => d,
        };
        let declared = win.model.declared_maximum.unwrap_or_default();
        let learned = win.model.learned_maximum.unwrap_or_default();
        crate::overflow::LearnedMaximum {
            width: merge(declared.width, learned.width, probe.width),
            height: merge(declared.height, learned.height, probe.height),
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

    /// Drops everything learned from clamps for every window (floors, ceilings
    /// and pending confirmations); what backends declared stays.
    pub fn forget_learned_limits(&mut self) {
        for win in self.windows.values_mut() {
            win.model.learned_minimum = None;
            win.model.learned_maximum = None;
            win.model.ceiling_witness = crate::conciliation::CeilingWitness::default();
            win.model.floor_witness = crate::conciliation::FloorWitness::default();
        }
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

    /// Raises the learned maximum of `window` to a frame it demonstrably accepted.
    ///
    /// A ceiling only tightens through [`Self::record_learned_maximum`]; a frame
    /// the window manager applied wider (or taller) than the ceiling proves that
    /// dimension of the ceiling wrong, so it is raised to the accepted size.
    pub fn raise_learned_maximum(
        &mut self,
        window: WindowId,
        accepted: crate::overflow::LearnedMaximum,
    ) {
        let Some(win) = self.window_mut(window) else {
            return;
        };
        if let Some(mut entry) = win.model.learned_maximum {
            entry.width = entry.width.max(accepted.width);
            entry.height = entry.height.max(accepted.height);
            win.model.learned_maximum = (!entry.is_unknown()).then_some(entry);
        }
    }
}
