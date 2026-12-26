// SPDX-License-Identifier: GPL-3.0-or-later
//! The relayout the reconciler owes: who arms it, and when it is paid.

use std::time::{Duration, Instant};

use tessera_backend::{BackendEvent, WindowId};

use super::FrameConciliation;
use super::trace::RelayoutCause;

/// The longest a relayout waits for a drop: the end of a drag can get lost.
const DROP_WAIT_LIMIT: Duration = Duration::from_secs(10);

impl FrameConciliation {
    /// Arms a relayout. The first cause stays until the debt is paid, so one
    /// coalesced re-tile reports the earliest reason.
    pub(in crate::wiring) fn owe(&mut self, cause: RelayoutCause) {
        self.owed.get_or_insert(cause);
    }

    /// Pays the debt: the cause of the relayout owed, if any.
    pub(in crate::wiring) fn take_owed(&mut self) -> Option<RelayoutCause> {
        self.waits_since = None;
        self.owed.take()
    }

    /// Pays the debt, unless the pointer is `moving` a window: then it waits for the drop, so
    /// the other windows stay where the user sees them.
    pub(in crate::wiring) fn take_owed_after_drop(
        &mut self,
        moving: bool,
        now: Instant,
    ) -> Option<RelayoutCause> {
        if moving && self.owed.is_some() {
            let since = *self.waits_since.get_or_insert(now);
            if now.saturating_duration_since(since) < DROP_WAIT_LIMIT {
                return None;
            }
        }
        self.take_owed()
    }

    /// The relayout the events of one tick announce: the first event that
    /// changes what the plan covers decides the cause.
    ///
    /// `held` is the window whose drop waits for the system's tiler: its frame changes are the
    /// tiler's own writes and its drop is handled when the wait ends, so neither announces a
    /// relayout.
    pub(in crate::wiring) fn cause_of_events(
        events: &[BackendEvent],
        held: Option<WindowId>,
    ) -> Option<RelayoutCause> {
        // Exhaustive on purpose: a new `BackendEvent` must decide whether it
        // changes the topology, or it would silently skip the relayout.
        events.iter().find_map(|event| match event {
            BackendEvent::WindowFrameChanged { window, .. }
            | BackendEvent::WindowDropped { window, .. }
                if Some(*window) == held =>
            {
                None
            }
            BackendEvent::WindowAppeared(_)
            | BackendEvent::WindowDisappeared(_)
            | BackendEvent::WindowFrameChanged { .. }
            | BackendEvent::WindowDropped { .. }
            | BackendEvent::WindowResizedByMouse { .. }
            | BackendEvent::WindowStateChanged { .. } => Some(RelayoutCause::WindowTopology),
            BackendEvent::OutputsChanged => Some(RelayoutCause::OutputGeometry),
            BackendEvent::WorkspaceChanged(_) => Some(RelayoutCause::WorkspaceChanged),
            BackendEvent::SnapshotReady { .. } => Some(RelayoutCause::Snapshot),
            BackendEvent::WindowMetadataChanged(_)
            | BackendEvent::WindowClicked(_)
            | BackendEvent::PointerEntered(_)
            | BackendEvent::WindowDragged { .. }
            | BackendEvent::GeometryReconciled(_)
            | BackendEvent::ActiveWindowChanged(_)
            | BackendEvent::KeyboardLayoutChanged
            | BackendEvent::ShortcutTriggered(_)
            | BackendEvent::WindowPicked { .. }
            | BackendEvent::PickCancelled
            | BackendEvent::CapabilitiesChanged
            | BackendEvent::SessionInvalidated { .. } => None,
        })
    }
}
