// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame hold while a client-decorated window leaves fullscreen.

use super::{BackendTimings, FrameExtents, FrameRequestLedger, Instant, WindowId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::confirm) enum HoldState {
    Idle,
    Held,
}

impl HoldState {
    /// Zero or changing client extents hold the request until the grace limit.
    pub(in crate::confirm) fn step(
        timings: &BackendTimings,
        client_side: Option<FrameExtents>,
        left_fullscreen_at: Option<Instant>,
        extents_since: Option<Instant>,
        now: Instant,
    ) -> Self {
        let left_recently = left_fullscreen_at
            .is_some_and(|at| now.saturating_duration_since(at) < timings.csd_hold);
        let extents_zero = client_side.is_some_and(FrameExtents::is_zero);
        let extents_moving = extents_since
            .is_some_and(|since| now.saturating_duration_since(since) < timings.csd_quiet);
        if client_side.is_some() && left_recently && (extents_zero || extents_moving) {
            Self::Held
        } else {
            Self::Idle
        }
    }

    pub(in crate::confirm) fn due(
        timings: &BackendTimings,
        held_at: Instant,
        extents_since: Option<Instant>,
        now: Instant,
    ) -> Instant {
        let grace = held_at + timings.csd_hold;
        extents_since
            .map(|since| since + timings.csd_quiet)
            .filter(|&quiet| quiet > now)
            .map_or(grace, |quiet| quiet.min(grace))
    }
}

/// The client decoration state needed to decide whether a request must wait.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ClientNotes {
    pub(super) left_fullscreen_at: Option<Instant>,
    pub(super) extents: Option<(Option<FrameExtents>, Instant)>,
}

impl FrameRequestLedger {
    /// Records when a window left fullscreen so its client extents can settle.
    pub fn left_fullscreen(&mut self, window: WindowId, now: Instant) {
        self.notes.entry(window).or_default().left_fullscreen_at = Some(now);
    }

    /// Records when client extents last changed. Only recent fullscreen exits need a hold.
    pub fn extents_changed(
        &mut self,
        window: WindowId,
        client_side: Option<FrameExtents>,
        now: Instant,
    ) {
        let recent = self
            .notes
            .get(&window)
            .and_then(|notes| notes.left_fullscreen_at)
            .is_some_and(|at| now.saturating_duration_since(at) < self.timings.csd_hold);
        if !recent {
            self.notes.remove(&window);
            return;
        }
        let notes = self.notes.entry(window).or_default();
        if notes.extents.is_none_or(|(seen, _)| seen != client_side) {
            notes.extents = Some((client_side, now));
        }
    }
}
