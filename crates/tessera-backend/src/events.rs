// SPDX-License-Identifier: GPL-3.0-or-later
//! What a session reports since the last drain: events and drop targets.

pub mod drag;
pub mod drop_hold;
pub mod gate;
pub mod pick;
pub mod queue;
pub mod shell;
pub mod sink;

pub mod lifecycle;
pub mod move_size;
pub mod retention;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_core::WorkspaceId;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

use crate::events::queue::{Eviction, Slot};

/// Where a dragged window was released, as far as the backend can tell.
///
/// Pattern: none; a closed set of answers matched exhaustively, with no
/// behaviour that varies per answer. A backend that cannot read the global
/// pointer (Wayland) names the window under the drop or says it does not
/// know; it never invents a position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropTarget {
    /// The pointer position at the release, in the same coordinates as the
    /// frames of the snapshot. An adapter that observes the pointer always reports this.
    Position { x: i32, y: i32 },
    /// The window under the release, resolved by the backend itself.
    ///
    /// Only an eligible tiled window is a swap target; any other answer keeps
    /// the dragged window in its slot. On a backend that can only emit
    /// `OverWindow` or `Unknown`, "drag outside the grid floats the window" is
    /// therefore unreachable, by decision.
    OverWindow(WindowId),
    /// The backend cannot say where the window was released. The application
    /// neither swaps nor floats the window: it returns to its slot.
    Unknown,
}

/// Why a session stopped being trustworthy.
///
/// The reason is protocol-neutral and stable: the window manager restarted, the
/// integration disconnected, the permission was withdrawn, or the event stream
/// lost events. In every case the previous snapshot stops being current state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionInvalidation {
    /// The window manager or the compositor restarted: a new session epoch.
    SessionRestarted,
    /// The integration, helper or session bus the adapter talked to is gone.
    IntegrationLost,
    /// The permission the operation needed was withdrawn.
    PermissionRevoked,
    /// The permission the adapter lacked when the session opened was granted
    /// since: the open session's capabilities are outdated and it must be re-opened.
    PermissionGranted,
    /// The event stream lost events: the snapshot can no longer be trusted.
    EventLoss,
}

impl SessionInvalidation {
    /// Stable short identifier for logs and diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionRestarted => "session-restarted",
            Self::IntegrationLost => "integration-lost",
            Self::PermissionRevoked => "permission-revoked",
            Self::PermissionGranted => "permission-granted",
            Self::EventLoss => "event-loss",
        }
    }
}

/// Whether the permission a session works under was granted when it was last looked at.
///
/// Pattern: edge detector. A grant or a revocation is an invalidation of the open session; the
/// same answer again is nothing.
#[derive(Debug)]
pub struct TrustWatch(AtomicBool);

impl TrustWatch {
    pub const fn new(trusted: bool) -> Self {
        Self(AtomicBool::new(trusted))
    }

    /// The answer last recorded.
    pub fn trusted(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Records the answer now; the invalidation it implies when it differs from the last one.
    pub fn changed(&self, trusted: bool) -> Option<SessionInvalidation> {
        if self.0.swap(trusted, Ordering::Relaxed) == trusted {
            return None;
        }
        Some(if trusted {
            SessionInvalidation::PermissionGranted
        } else {
            SessionInvalidation::PermissionRevoked
        })
    }
}

/// A change observed since the last [`SessionDriver::events`](crate::SessionDriver::events) drain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendEvent {
    WindowAppeared(WindowId),
    WindowDisappeared(WindowId),
    /// Client-side geometry changed; the frame is the re-read outer frame.
    WindowFrameChanged {
        window: WindowId,
        frame: tessera_core::geometry::Rect,
    },
    WindowStateChanged {
        window: WindowId,
        state: crate::facets::WindowState,
    },
    /// Classification inputs or desktop membership changed; re-read metadata/snapshot.
    WindowMetadataChanged(WindowId),
    /// Debounced hover, not a request to steal focus from modal clients.
    PointerEntered(WindowId),
    /// A completed primary click on a managed window, excluding moves and resizes.
    WindowClicked(WindowId),
    /// Position-only change observed while a pointer button was held.
    /// Policy (swap versus float) belongs to the application.
    WindowDragged {
        window: WindowId,
        frame: tessera_core::geometry::Rect,
    },
    /// Window was dragged with the mouse and released at `target`.
    WindowDropped {
        window: WindowId,
        target: DropTarget,
    },
    /// Frame observed during a pointer resize or at release. The hold identifies a live grab.
    WindowResizedByMouse {
        window: WindowId,
        frame: tessera_core::geometry::Rect,
    },
    GeometryReconciled(crate::GeometryOutcome),
    ActiveWindowChanged(Option<WindowId>),
    WorkspaceChanged(WorkspaceId),
    OutputsChanged,
    /// The keyboard layout changed, so grabs were recomputed.
    KeyboardLayoutChanged,
    /// A registered global shortcut chord was triggered.
    ShortcutTriggered(crate::facets::ShortcutAction),
    /// The running pick ended on `window`, the client the user clicked.
    WindowPicked {
        window: WindowId,
    },
    /// The running pick ended without a window: Escape, the deadline, a click
    /// on no managed window, or a cancel request.
    PickCancelled,
    /// The session stopped being trustworthy: the window manager restarted, the
    /// integration disconnected, a permission was withdrawn, or the event
    /// stream lost events.
    ///
    /// The session enters `ResyncRequired` before any mutating dispatch: the
    /// previous snapshot never becomes current state. Whoever reports one owes the matching
    /// [`SnapshotReady`](Self::SnapshotReady): [`ResyncTracker`](crate::ResyncTracker) does the
    /// bookkeeping.
    SessionInvalidated {
        epoch: tessera_core::handle::SessionEpoch,
        reason: SessionInvalidation,
    },
    /// The operations the session serves changed, for example after a permission was
    /// withdrawn; [`BackendSession::capabilities`](crate::BackendSession::capabilities) holds
    /// the new report.
    CapabilitiesChanged,
    /// A complete snapshot for `epoch` was validated and is ready.
    ///
    /// The session is only released again once this arrives: an inventory that
    /// was never validated leaves the session in `ResyncRequired`.
    SnapshotReady {
        epoch: tessera_core::handle::SessionEpoch,
        sequence: u64,
    },
}

/// The platform-neutral kind used to classify event queue behavior.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendEventKind {
    WindowMovement,
    WindowRename,
    PickCompletion,
    Shortcut,
    ShellRestart,
    Other,
}

impl BackendEventKind {
    /// Whether adjacent events of this kind can collapse to one.
    #[must_use]
    pub const fn coalesces(self) -> bool {
        matches!(self, Self::WindowMovement | Self::WindowRename)
    }

    /// Whether this event kind must survive a full producer queue.
    #[must_use]
    pub const fn survives_flood(self) -> bool {
        matches!(
            self,
            Self::PickCompletion | Self::Shortcut | Self::ShellRestart
        )
    }
}

impl BackendEvent {
    /// Whether this event may have changed the window, output or workspace inventory.
    ///
    /// Exhaustive on purpose: each new event must declare whether it invalidates
    /// the inventory. Transient input and interaction events leave it valid.
    #[must_use]
    pub const fn invalidates_inventory(&self) -> bool {
        match self {
            Self::WindowAppeared(_)
            | Self::WindowDisappeared(_)
            | Self::WindowFrameChanged { .. }
            | Self::WindowStateChanged { .. }
            | Self::WindowMetadataChanged(_)
            | Self::WindowDragged { .. }
            | Self::WindowDropped { .. }
            | Self::WindowResizedByMouse { .. }
            | Self::GeometryReconciled(_)
            | Self::ActiveWindowChanged(_)
            | Self::WorkspaceChanged(_)
            | Self::OutputsChanged
            | Self::SessionInvalidated { .. }
            | Self::SnapshotReady { .. } => true,
            Self::PointerEntered(_)
            | Self::WindowClicked(_)
            | Self::KeyboardLayoutChanged
            | Self::ShortcutTriggered(_)
            | Self::WindowPicked { .. }
            | Self::PickCancelled
            | Self::CapabilitiesChanged => false,
        }
    }

    /// How willingly a full backlog gives up `self`, queued, for the `incoming` event.
    ///
    /// A critical event (a destroyed window, an invalidated session, a snapshot) is never given
    /// up: the backlog grows past its bound by the critical events that arrive while it is full,
    /// and what is never lost is the fact of the loss. A repeatable event replaces the queued one
    /// about the same window, and a critical one makes room by dropping any frame or drag update.
    /// A queued layout change survives that, because the consumer re-registers keyboard state on it.
    #[must_use]
    pub fn eviction(&self, incoming: &Self) -> Eviction {
        let gives_way = if incoming.is_repeatable() {
            self.is_superseded_by(incoming)
        } else {
            matches!(
                self,
                Self::WindowFrameChanged { .. } | Self::WindowDragged { .. }
            )
        };
        if gives_way {
            Eviction::First
        } else {
            Eviction::Never
        }
    }

    /// What a drained backlog hands the application: a loss becomes the invalidation that leads
    /// the events, so the consumer enters resync before it applies anything that follows.
    #[must_use]
    pub fn from_drained(
        epoch: SessionEpoch,
        drained: impl IntoIterator<Item = Slot<Self>>,
    ) -> Vec<Self> {
        drained
            .into_iter()
            .map(|slot| match slot {
                Slot::Event(event) => event,
                Slot::Lost { .. } => Self::SessionInvalidated {
                    epoch,
                    reason: SessionInvalidation::EventLoss,
                },
            })
            .collect()
    }

    /// A frame change and a drag are the repeatable events: only the last one matters. So is a
    /// layout change, which carries no payload. A destroyed window, a session invalidation and a
    /// snapshot are not: each of them changes what the session believes.
    fn is_repeatable(&self) -> bool {
        matches!(
            self,
            Self::WindowFrameChanged { .. }
                | Self::WindowDragged { .. }
                | Self::KeyboardLayoutChanged
        )
    }

    /// Whether `later` replaces `self` because both speak about one window.
    fn is_superseded_by(&self, later: &Self) -> bool {
        match (self, later) {
            (
                Self::WindowFrameChanged { window, .. },
                Self::WindowFrameChanged { window: other, .. },
            )
            | (Self::WindowDragged { window, .. }, Self::WindowDragged { window: other, .. }) => {
                window == other
            }
            (Self::KeyboardLayoutChanged, Self::KeyboardLayoutChanged) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facets::{ShortcutAction, WindowState};
    use tessera_core::geometry::Rect;
    use tessera_core::handle::SessionEpoch;

    #[test]
    fn transient_events_do_not_invalidate_the_inventory() {
        let w = WindowId::new(1);
        let r = Rect::new(0, 0, 100, 100).expect("rect");
        assert!(!BackendEvent::PointerEntered(w).invalidates_inventory());
        assert!(!BackendEvent::KeyboardLayoutChanged.invalidates_inventory());
        assert!(
            !BackendEvent::ShortcutTriggered(ShortcutAction::CycleLayoutForward)
                .invalidates_inventory()
        );
        assert!(!BackendEvent::WindowPicked { window: w }.invalidates_inventory());
        assert!(!BackendEvent::PickCancelled.invalidates_inventory());

        assert!(BackendEvent::WindowAppeared(w).invalidates_inventory());
        assert!(BackendEvent::WindowDisappeared(w).invalidates_inventory());
        assert!(
            BackendEvent::WindowFrameChanged {
                window: w,
                frame: r
            }
            .invalidates_inventory()
        );
        assert!(
            BackendEvent::WindowStateChanged {
                window: w,
                state: WindowState {
                    iconic: tessera_core::observed::Observed::Known(false),
                    fullscreen: tessera_core::observed::Observed::Known(false),
                    maximized: tessera_core::observed::Observed::Known(false),
                    modal: tessera_core::observed::Observed::Known(false),
                    sticky: tessera_core::observed::Observed::Known(false),
                    off_space: tessera_core::observed::Observed::Known(false),
                    fixed_size: tessera_core::observed::Observed::Known(false),
                },
            }
            .invalidates_inventory()
        );
        assert!(BackendEvent::OutputsChanged.invalidates_inventory());
        assert!(
            BackendEvent::SessionInvalidated {
                epoch: SessionEpoch::initial(),
                reason: SessionInvalidation::EventLoss,
            }
            .invalidates_inventory()
        );
    }

    /// Every variant that may change the inventory says so, one assertion each:
    /// a flipped arm would let the snapshot cache serve a stale inventory.
    #[test]
    fn every_inventory_changing_event_invalidates_the_inventory() {
        let w = WindowId::new(1);
        let r = Rect::new(0, 0, 100, 100).expect("rect");
        let invalidating = [
            (
                "WindowMetadataChanged",
                BackendEvent::WindowMetadataChanged(w),
            ),
            (
                "WindowDragged",
                BackendEvent::WindowDragged {
                    window: w,
                    frame: r,
                },
            ),
            (
                "WindowDropped",
                BackendEvent::WindowDropped {
                    window: w,
                    target: DropTarget::Position { x: 1, y: 2 },
                },
            ),
            (
                "WindowResizedByMouse",
                BackendEvent::WindowResizedByMouse {
                    window: w,
                    frame: r,
                },
            ),
            (
                "GeometryReconciled",
                BackendEvent::GeometryReconciled(crate::GeometryOutcome::new(
                    w,
                    r,
                    r,
                    crate::GeometryStatus::Applied,
                )),
            ),
            (
                "ActiveWindowChanged(Some)",
                BackendEvent::ActiveWindowChanged(Some(w)),
            ),
            (
                "ActiveWindowChanged(None)",
                BackendEvent::ActiveWindowChanged(None),
            ),
            (
                "WorkspaceChanged",
                BackendEvent::WorkspaceChanged(WorkspaceId::new(0)),
            ),
            (
                "SnapshotReady",
                BackendEvent::SnapshotReady {
                    epoch: SessionEpoch::initial(),
                    sequence: 1,
                },
            ),
        ];
        for (name, event) in invalidating {
            assert!(event.invalidates_inventory(), "{name} must invalidate");
        }
    }
}
