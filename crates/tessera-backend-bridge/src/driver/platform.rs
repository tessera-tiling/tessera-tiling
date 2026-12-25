// SPDX-License-Identifier: GPL-3.0-or-later
//! What a compositor supplies to the shared driver: its platform and its bridge client.

use std::collections::HashSet;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::time::Instant;

use tessera_backend::BackendOperation;
use tessera_backend::facets::{
    ConflictDetection, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, OutputId,
    OutputInfo, PickerFacet, WindowMetadata,
};
use tessera_backend::operation::{Clock, OperationResult, SystemClock};
use tessera_backend::registry::{BackendError, BackendTick};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};
use tessera_core::layout::WindowId;

use crate::session::BridgeSessionCore;

/// What one compositor adds to the shared driver.
pub trait CompositorPlatform: Send + Sync + Sized + 'static {
    /// The bridge client the driver's core locks for every exchange.
    /// Its mutating requests go through the shared transport, which judges the read-back.
    type Client: crate::BridgeMutationTransport;

    /// Builds the bridge client over this platform's shared state.
    fn bridge_client(&self) -> Self::Client;

    /// Whether the peer announced `operation`.
    fn declares(&self, operation: BackendOperation) -> bool;

    /// The clock that dates operations and geometry confirmation.
    fn clock(&self) -> &dyn Clock;

    /// Declared work-area source for this compositor: whether the platform itself
    /// keeps frames out of the reservations that `work_area` leaves out.
    fn work_area_source(&self) -> tessera_backend::facets::WorkAreaSource;

    /// Clock domain of this backend's geometry timestamps.
    fn trace_clock(&self) -> Arc<dyn Clock> {
        Arc::new(SystemClock)
    }

    /// Whether the connected peer announces pointer resize events.
    fn reports_mouse_resize(&self) -> bool {
        false
    }

    /// Whether the peer draws a menu for Tessera whose presses arrive over the connection.
    fn carries_surface_presses(&self) -> bool {
        false
    }

    /// The windows a pointer drag holds right now.
    fn held_windows(&self) -> HashSet<WindowId>;

    /// The descriptor that becomes readable when the peer has events to drain.
    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>>;

    /// The earliest instant at which the session has work no readiness announces.
    fn next_deadline(&self) -> Option<Instant> {
        None
    }

    /// One polling transaction. A platform that recovers a lost peer wraps
    /// [`BridgeSessionCore::tick`] with its own suspension and redial.
    fn tick(&self, core: &BridgeSessionCore<Self::Client>) -> Result<BackendTick, BackendError>;

    /// The classification metadata the latest snapshot carried for `window`.
    fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata>;

    /// Whether the inspection facet is offered.
    fn offers_inspection(&self) -> bool {
        self.declares(BackendOperation::WindowInspect)
    }

    /// The outputs of the session.
    fn outputs(
        &self,
        core: &BridgeSessionCore<Self::Client>,
    ) -> Result<Vec<OutputInfo>, BackendError>;

    /// Usable tiling area of `output`.
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError>;

    /// Scale of `output`.
    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError>;

    /// Whether `output` shows the same windows on every workspace.
    fn spans_workspaces(&self, _output: OutputId) -> bool {
        false
    }

    /// Rotation of `output`.
    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError>;

    /// The pointer position.
    fn pointer(&self) -> Result<Point, BackendError>;

    /// Every workspace of the session.
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError>;

    /// The active workspace.
    fn active_workspace(&self) -> Result<WorkspaceId, BackendError>;

    /// How well the compositor detects shortcut collisions.
    fn conflict_detection(&self) -> ConflictDetection;

    /// Grabs `bindings`.
    fn register_hotkeys(
        &self,
        core: &BridgeSessionCore<Self::Client>,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError>;

    /// Releases every grab.
    fn unregister_hotkeys(
        &self,
        core: &BridgeSessionCore<Self::Client>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError>;

    /// The window picker, when the compositor serves one.
    fn picker(&self) -> Option<&dyn PickerFacet> {
        None
    }
}
