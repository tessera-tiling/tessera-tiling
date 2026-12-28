// SPDX-License-Identifier: GPL-3.0-or-later
//! The session contract: the driver an adapter implements and the selected
//! session the application talks to.

mod facets;
mod lifecycle;

use facets::driver_accessors;
pub(crate) use facets::for_each_facet;
pub(crate) use facets::session_accessors;
pub use facets::{FACET_OPERATIONS, Facet};
pub use lifecycle::{BackendSession, BackendTick, ObservationFailure, ObservationStage};

#[cfg(windows)]
pub use crate::wake::descriptor::WakeDescriptor;
use std::collections::{BTreeMap, HashSet};
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::time::Instant;

use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

use crate::capabilities::{BackendOperation, OperationSet, WindowFactSet};
use crate::error::BackendError;
use crate::events::BackendEvent;
use crate::facets::{
    ApplicationName, DecorationFacet, GeometryRequest, GeometrySubmit, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, OutputEnumeration, OutputGeometry, OutputId, PickerFacet,
    PointerPosition, Snapshot, WindowAbove, WindowBackground, WindowFocusRead, WindowFocusRequest,
    WindowFullscreen, WindowMaximize, WindowMinimize, WindowSizeLimitsRead, WindowSticky,
    WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use crate::inspection::InspectionFacet;
///
/// The OS's own wait object, borrowed: a file descriptor on Unix, a kernel
/// wait object (an event a client already owns) on Windows, where the
/// `WakeDescriptor` struct of the `wake::descriptor` module wraps the borrowed
/// handle, so the `SessionDriver` signature names a neutral type. A target with
/// neither has no readiness surface here, and the caller polls at a fixed
/// rate instead of sleeping on a descriptor.
#[cfg(unix)]
pub type WakeDescriptor<'a> = BorrowedFd<'a>;

impl BackendSession {
    /// The descriptor the adapter wakes the caller on, when it has one.
    #[cfg(any(unix, windows))]
    pub fn wake_fd(&self) -> Option<WakeDescriptor<'_>> {
        self.driver().wake_fd()
    }
}

/// The shortcut triggered to wake a script until its event arrives or is refused.
///
/// A compositor can deliver the wake shortcut late after this process has already registered
/// the same sequence; the event must be discarded once so it does not trigger a second action.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WokenShortcut {
    sequence: Option<String>,
    id: Option<u32>,
}

impl WokenShortcut {
    /// Records `sequence` when neither a session is open nor shutdown has begun.
    pub fn begin_wake(&mut self, has_session: bool, leaving: bool, sequence: String) -> bool {
        if has_session || leaving {
            return false;
        }
        *self = Self {
            sequence: Some(sequence),
            id: None,
        };
        true
    }

    /// Updates the registered identifier matching the pending wake sequence.
    pub fn registered<'a>(&mut self, hotkeys: impl IntoIterator<Item = (u32, &'a str)>) {
        self.id = hotkeys
            .into_iter()
            .find(|(_, sequence)| Some(*sequence) == self.sequence.as_deref())
            .map(|(id, _)| id);
    }

    /// Clears pending wake tracking after the event was refused before reaching the session.
    pub fn refused(&mut self) {
        *self = Self::default();
    }

    /// Returns `true` once at most if `id` is the late wake shortcut event.
    pub fn is_late(&mut self, id: u32) -> bool {
        let late = self.id == Some(id);
        if late {
            *self = Self::default();
        }
        late
    }
}

/// Observation and optional operation facets of one selected session.
///
/// Adapters implement this on the same object they use for the facet traits;
/// the default `None` accessors are what make a facet absent, and the
/// session's `CapabilityReport` is derived from the facets these accessors
/// hand out.
pub trait SessionDriver {
    /// Clock domain used by this backend's geometry timestamps.
    fn trace_clock(&self) -> std::sync::Arc<dyn crate::operation::Clock> {
        std::sync::Arc::new(crate::operation::SystemClock)
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError>;
    /// A snapshot for a caller that already reads the inventory often and needs no heal:
    /// an adapter that keeps a fresh observed inventory may serve it. The default reads
    /// like [`snapshot`](Self::snapshot).
    fn snapshot_reusing_inventory(&self) -> Result<Snapshot, BackendError> {
        self.snapshot()
    }

    /// Drains pending changes. Never blocks.
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError>;

    /// One polling transaction: drain semantic events and capture one inventory.
    ///
    /// A drained event is delivered, never dropped. The default holds no
    /// state, so when the inventory read fails it still returns the drained
    /// events, with no snapshot and an [`ObservationStage::Snapshot`] failure;
    /// the caller applies them and skips that tick's observation. What those
    /// events implied for the inventory (a new window, a moved output) is then
    /// not observed by that tick, and the events are not repeated: the caller
    /// owes the next observed tick the relayout they asked for. An adapter
    /// that keeps state may instead hold the events for its next tick and
    /// return the error, so every tick it delivers has its inventory. `Err`
    /// therefore means this tick delivered no event.
    fn tick(&self) -> Result<BackendTick, BackendError> {
        let events = self.events()?;
        Ok(BackendTick::from_read(events, self.snapshot()))
    }

    /// A [`tick`](Self::tick) that reads the inventory even when an adapter would serve a
    /// remembered one: the caller has an order whose deadline is due and must judge it
    /// against what the system holds now. There is no default, so an adapter whose `tick`
    /// serves a remembered inventory cannot inherit a wrong one; where every `tick` reads, it
    /// is `self.tick()`. An adapter that reads on a worker asks it for a read here and
    /// delivers the inventory with a later tick.
    fn tick_fresh(&self) -> Result<BackendTick, BackendError>;

    /// None explicitly means this adapter cannot discover classification metadata.
    fn window_metadata(
        &self,
        _window: WindowId,
        _own_pid: Option<u32>,
    ) -> Result<Option<crate::WindowMetadata>, BackendError> {
        Ok(None)
    }

    /// The output that drives the display built into the machine, when the
    /// adapter can tell one.
    ///
    /// `None` means the adapter does not know: the built-in display is then
    /// never identified, and a preference that depends on it changes nothing.
    /// The identity is the adapter's own stable output identity, never an
    /// enumeration index.
    fn builtin_output(&self) -> Option<OutputId> {
        None
    }

    /// What the system calls `output`, and the keys that earlier builds wrote for it.
    ///
    /// `None`: the handle is the connector, or the name of an output without one
    /// ([`OutputHandle::of`](crate::OutputHandle::of)).
    fn output_handle(&self, _output: OutputId) -> Option<crate::OutputHandle> {
        None
    }

    /// Gives the workspaces of `known`, by the key of [`Snapshot::workspace_keys`], the ids an
    /// earlier session gave them; a new workspace gets `next` or a later id. The caller does it
    /// before the first inventory.
    ///
    /// `false` means that the system numbers its workspaces and nothing was restored.
    fn restore_workspace_ids(
        &self,
        known: &BTreeMap<String, WorkspaceId>,
        next: WorkspaceId,
    ) -> bool {
        self.wrapped()
            .is_some_and(|wrapped| wrapped.restore_workspace_ids(known, next))
    }

    /// The coordinate space of every frame this session reports and accepts:
    /// the snapshot's `screen`, output, window and client rectangles, the
    /// frames of geometry requests and [`DropTarget::Position`](crate::DropTarget::Position).
    ///
    /// Required, with no default: an adapter that does not say would inherit
    /// another adapter's space without noticing (ADR arquitetura-v2, D9). The
    /// root-window adapter declares [`ScreenSpace::Root`](crate::facets::ScreenSpace::Root),
    /// and a wrapper around another driver forwards the wrapped driver's value.
    fn screen_space(&self) -> crate::facets::ScreenSpace;

    /// The windows a pointer drag (move or resize) holds right now.
    ///
    /// A held window belongs to the user's pointer: a geometry request for it
    /// would fight the drag, and an adapter may not even send one. The
    /// default is empty: an adapter that sees no drags holds nothing.
    fn held_windows(&self) -> HashSet<WindowId> {
        HashSet::new()
    }

    /// Whether every open window is in the snapshot or in [`Snapshot::elsewhere`], those that this
    /// process has not met yet included.
    ///
    /// `false` where the system keeps the windows of other workspaces from a new process: such a
    /// window may still appear. The default `true`: the adapter reads the list of the system.
    fn lists_every_window(&self) -> bool {
        true
    }

    /// Whether this adapter reports user drags of a window edge as
    /// `BackendEvent::WindowResizedByMouse` in a tiling session.
    fn reports_mouse_resize(&self) -> bool {
        false
    }

    /// Whether the system tiles a window by itself after a drag.
    ///
    /// The adapter reports the drop at the release either way; `true` tells
    /// the caller to hold the drop while the system places the window. The
    /// default `false`: no system tiler follows a drop.
    fn native_drag_tiling(&self) -> bool {
        false
    }

    /// A descriptor that becomes readable when this session has events to
    /// drain, so the caller can sleep on it instead of polling.
    ///
    /// The caller only watches a duplicate of it; draining is still
    /// [`Self::events`] or [`Self::tick`]. The default `None` keeps the
    /// caller's fixed poll, so a backend without a descriptor loses nothing.
    #[cfg(any(unix, windows))]
    fn wake_fd(&self) -> Option<WakeDescriptor<'_>> {
        None
    }

    /// The earliest instant at which this session has work that no new
    /// readiness of `wake_fd` announces: a debounce that ends, an
    /// answer that becomes due, or events already read off the descriptor
    /// (an instant not after now).
    ///
    /// A deadline that the latest drain already saw pass changes nothing.
    /// The default `None` means no
    /// such work.
    fn next_deadline(&self) -> Option<Instant> {
        None
    }

    /// Operations this session satisfies through its own contract — the
    /// inventory and the event stream — instead of through a separate handle.
    ///
    /// The default covers the operations every session has: listing the
    /// windows, reading their frames and announcing their changes. An adapter
    /// that also pushes output changes into the event stream declares
    /// `OutputObserve` here.
    fn session_operations(&self) -> OperationSet {
        OperationSet::from_slice(&[
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowGeometryRead,
            BackendOperation::WindowObserve,
        ])
    }

    /// The window facts this session ever reports `Known`; it reports every other fact
    /// `Unknown(Unsupported)`. A wrapper forwards the wrapped session's; the default makes
    /// no promise.
    fn observable_facts(&self) -> WindowFactSet {
        self.wrapped()
            .map_or_else(WindowFactSet::all, SessionDriver::observable_facts)
    }

    /// Whether the presses on a menu that the system draws for Tessera arrive over this
    /// connection. The caller then reads the connection also after it gave up on the windows
    /// ([`BackendSession::deliver_surface_presses`]).
    fn carries_surface_presses(&self) -> bool {
        self.wrapped()
            .is_some_and(SessionDriver::carries_surface_presses)
    }

    /// The session this one decorates, when it is a wrapper.
    ///
    /// Every facet accessor below answers this session's own facet, or else
    /// the wrapped one's, so a wrapper that implements only `wrapped` hands
    /// out every facet of the driver it wraps, including facets added later.
    /// A wrapper that overrides an accessor takes that facet over.
    ///
    /// The session it returns must be another one: a wrapper that returns
    /// itself forwards to itself forever.
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        None
    }

    /// The platform mechanism that resolves a window's application and executable names.
    ///
    /// Wrappers forward this provider unless they implement their own.
    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        self.wrapped()
            .and_then(SessionDriver::application_name_provider)
    }

    for_each_facet!(driver_accessors);
}

#[cfg(test)]
mod tests {
    use super::WokenShortcut;

    #[test]
    fn a_late_event_is_dropped_once_and_only_for_the_triggered_shortcut() {
        let mut woken = WokenShortcut::default();
        assert!(woken.begin_wake(false, false, "Alt+Shift+I".to_owned()));
        assert!(!woken.is_late(7), "nothing is registered yet");
        woken.registered([(7, "Alt+Shift+I"), (8, "Alt+Shift+T")]);
        assert!(!woken.is_late(8), "another shortcut acts");
        assert!(woken.is_late(7));
        assert!(!woken.is_late(7), "the next press is the user's");
    }

    #[test]
    fn a_refused_event_leaves_the_next_press_to_the_user() {
        let mut woken = WokenShortcut::default();
        assert!(woken.begin_wake(false, false, "Alt+Shift+I".to_owned()));
        woken.refused();
        woken.registered([(7, "Alt+Shift+I")]);
        assert!(!woken.is_late(7));
    }

    #[test]
    fn wake_requires_no_session_and_no_shutdown() {
        let mut woken = WokenShortcut::default();
        assert!(!woken.begin_wake(true, false, "Alt+Shift+I".to_owned()));
        assert!(!woken.begin_wake(false, true, "Alt+Shift+I".to_owned()));
        assert!(!woken.begin_wake(true, true, "Alt+Shift+I".to_owned()));
        woken.registered([(7, "Alt+Shift+I")]);
        assert!(!woken.is_late(7));
    }
}
