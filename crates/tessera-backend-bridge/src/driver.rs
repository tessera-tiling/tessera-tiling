// SPDX-License-Identifier: GPL-3.0-or-later
//! The session driver both compositor bridges share.
//!
//! [`BridgeSessionDriver`] implements [`SessionDriver`] and every facet once. A compositor
//! supplies only what differs through [`CompositorPlatform`] (how its client connects, which
//! operations it announces, how it recovers a lost peer, its outputs, hotkeys and pointer); its
//! client carries the mutating requests through [`crate::BridgeMutationTransport`].

use std::collections::HashSet;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::time::Instant;

use tessera_backend::driver::{Mechanism, RequestDecision};
#[cfg(target_os = "linux")]
use tessera_backend::facets::ApplicationName;
use tessera_backend::facets::{
    DecorationFacet, GeometryOutcome, GeometryRequest, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, OutputEnumeration, OutputGeometry, PickerFacet, ScreenSpace, Snapshot,
    WindowFocusRead, WindowFocusRequest, WindowFullscreen, WindowMaximize, WindowMetadata,
    WindowMinimize, WindowSticky, WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_backend::operation::{Clock, OperationId, OperationResult};
use tessera_backend::registry::{BackendError, BackendEvent, BackendTick, SessionDriver};
use tessera_backend::{
    BackendOperation, InspectionFacet, OperationSet, PointerPosition, WindowSizeLimitsRead,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::gate;
use crate::session::{BridgeSessionCore, CompositorBridgeClient};

mod facets;
mod platform;

pub use platform::CompositorPlatform;

/// The session driver of a compositor-extension bridge.
pub struct BridgeSessionDriver<P: CompositorPlatform> {
    core: BridgeSessionCore<P::Client>,
    platform: P,
}

impl<P: CompositorPlatform> BridgeSessionDriver<P> {
    /// Opens a driver over `platform`.
    #[must_use]
    pub fn new(platform: impl Into<P>) -> Self {
        let platform = platform.into();
        Self {
            core: BridgeSessionCore::new(platform.bridge_client()),
            platform,
        }
    }

    /// The compositor-specific half.
    #[must_use]
    pub const fn platform(&self) -> &P {
        &self.platform
    }

    /// The shared session core.
    #[must_use]
    pub const fn core(&self) -> &BridgeSessionCore<P::Client> {
        &self.core
    }

    /// One mutating request: the cache is dropped around it, and the epoch and operation id are
    /// taken once under the client lock.
    fn mutate<T>(
        &self,
        send: impl FnOnce(
            &mut P::Client,
            u64,
            OperationId,
        )
            -> Result<OperationResult<T>, <P::Client as CompositorBridgeClient>::Error>,
    ) -> Result<OperationResult<T>, BackendError> {
        self.core.submit_mutation(send)
    }

    fn declares(&self, operation: BackendOperation) -> bool {
        self.platform.declares(operation)
    }
}

/// Drives one geometry request through the shared mutation.
struct GeometryMutation<'a, P: CompositorPlatform> {
    driver: &'a BridgeSessionDriver<P>,
    window: WindowId,
    target: Rect,
}

impl<P: CompositorPlatform> Mechanism for GeometryMutation<'_, P> {
    type Sent = OperationResult<GeometryOutcome>;
    type Observed = ();
    type Outcome = GeometryOutcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        let (window, target) = (self.window, self.target);
        let result = self.driver.mutate(|client, epoch, op| {
            crate::transport::submit_geometry(client, epoch, op, window, target)
        })?;
        Ok(RequestDecision::Continue(result))
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        Ok(Some(()))
    }
}

impl<P: CompositorPlatform> SessionDriver for BridgeSessionDriver<P> {
    fn trace_clock(&self) -> Arc<dyn Clock> {
        self.platform.trace_clock()
    }

    #[cfg(target_os = "linux")]
    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        Some(self)
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.platform.held_windows()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.platform.wake_fd()
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.platform.next_deadline()
    }

    /// What the snapshot and the event stream serve: the inventory, and the output watch
    /// (`OutputsChanged`). Only what the peer announced.
    fn session_operations(&self) -> OperationSet {
        [
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowGeometryRead,
            BackendOperation::WindowObserve,
            BackendOperation::OutputObserve,
        ]
        .into_iter()
        .filter(|&operation| self.declares(operation))
        .fold(OperationSet::empty(), OperationSet::with)
    }

    /// The bridge wire carries every window fact the contract names.
    fn observable_facts(&self) -> tessera_backend::WindowFactSet {
        tessera_backend::WindowFactSet::all()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.core.read_snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.core.drain_events()
    }

    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.core.snapshot_cache().clear();
        self.tick()
    }

    fn tick(&self) -> Result<BackendTick, BackendError> {
        self.platform.tick(&self.core)
    }

    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        Ok(self.platform.window_metadata(window).map(|metadata| {
            metadata.with_own_process(own_pid, tessera_core::own_processes::proc_executable)
        }))
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        gate(self.declares(BackendOperation::WindowMove), self)
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        gate(self.declares(BackendOperation::WindowFocusRead), self)
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        gate(self.declares(BackendOperation::WindowFocusRequest), self)
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        gate(self.declares(BackendOperation::WorkspaceActivate), self)
    }

    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        gate(self.declares(BackendOperation::WindowWorkspaceMove), self)
    }

    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        gate(self.declares(BackendOperation::WindowSticky), self)
    }

    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        gate(self.declares(BackendOperation::WindowMaximize), self)
    }

    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        gate(self.declares(BackendOperation::WindowMinimize), self)
    }

    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        gate(self.declares(BackendOperation::WindowFullscreen), self)
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        gate(self.declares(BackendOperation::OutputEnumerate), self)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        gate(self.declares(BackendOperation::OutputGeometryRead), self)
    }

    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        // Enumerating and observing are one read of the peer: both must be announced.
        gate(
            self.declares(BackendOperation::WorkspaceEnumerate)
                && self.declares(BackendOperation::WorkspaceObserve),
            self,
        )
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        gate(self.platform.offers_inspection(), self)
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        gate(self.declares(BackendOperation::GlobalHotkeyRegister), self)
    }

    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        gate(
            self.declares(BackendOperation::GlobalHotkeyUnregister),
            self,
        )
    }

    fn window_size_limits(&self) -> Option<&dyn WindowSizeLimitsRead> {
        gate(self.declares(BackendOperation::WindowSizeLimitsRead), self)
    }

    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        gate(self.declares(BackendOperation::PointerRead), self)
    }

    fn decorations(&self) -> Option<&dyn DecorationFacet> {
        // One command reads and sets the border: both operations are announced together.
        gate(
            self.declares(BackendOperation::DecorationRead)
                && self.declares(BackendOperation::DecorationSet),
            self,
        )
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        self.platform.picker()
    }
}
