// SPDX-License-Identifier: GPL-3.0-or-later
//! Session driver and BackendFactory adapter implementation for KWin Wayland.

use std::collections::HashSet;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{
    BindingCollision, ConflictDetection, HotkeyRegisterOutcome, HotkeyUnregisterOutcome,
    KeyBinding, OutputId, OutputInfo, PickerFacet, WindowMetadata,
};
use tessera_backend::operation::{Clock, OperationResult, SystemClock};
use tessera_backend::registry::{
    BackendError, BackendEvent, BackendTick, ObservationFailure, ObservationStage,
};
use tessera_backend_bridge::IpcFault;
use tessera_backend_bridge::{
    BridgeEventRouter, BridgeSessionCore, BridgeSessionDriver, CompositorPlatform, gate,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

use crate::adapter::script_absent;
use crate::client::KWinIpcClient;
use crate::client::bridge::KwinBridgeClient;
use crate::error::KWinIpcError;
use crate::hotkeys::plan_registration;

mod platform;

/// The desktops one snapshot reported, tagged with the script session it came from.
pub(crate) struct DesktopsSeen {
    pub(crate) epoch: u64,
    pub(crate) workspaces: Vec<WorkspaceId>,
    pub(crate) active: WorkspaceId,
}

/// What KWin adds to the shared bridge driver: the script link, the desktops its snapshot named,
/// the drags it saw and the shortcuts it grabbed.
pub struct KwinPlatform {
    client: Arc<KWinIpcClient>,
    /// What the last snapshot read here said about the desktops; the facet answers from it.
    desktops: Arc<Mutex<Option<DesktopsSeen>>>,
    /// Set while the script is gone (silent past the liveness window): the session is suspended,
    /// not failed, until the script's own `Hello` timer reconnects it.
    suspended: AtomicBool,
    /// The windows the user is moving with the pointer, from the script's drag start to its end.
    held: Arc<Mutex<tessera_backend::HeldDrags>>,
    /// The shortcuts the script grabbed, by the id it was given, and the id the next
    /// registration starts at: an id names one grab ever, so a trigger the script queued before
    /// a new registration never names an action of it.
    hotkeys: Arc<BridgeEventRouter>,
}

/// The session driver backed by the KWin IPC client.
pub type KWinSessionDriver = BridgeSessionDriver<KwinPlatform>;

impl From<Arc<KWinIpcClient>> for KwinPlatform {
    fn from(client: Arc<KWinIpcClient>) -> Self {
        Self::new(client)
    }
}

impl KwinPlatform {
    pub fn new(client: Arc<KWinIpcClient>) -> Self {
        Self {
            client,
            desktops: Arc::new(Mutex::new(None)),
            suspended: AtomicBool::new(false),
            held: Arc::default(),
            hotkeys: Arc::default(),
        }
    }

    /// The process that owns `window` in the latest complete snapshot; `None` when KWin named none.
    pub fn window_pid(&self, window: WindowId) -> Option<u32> {
        self.client.window_pid(window)
    }

    fn suspend_tick(
        &self,
        core: &BridgeSessionCore<KwinBridgeClient>,
        mut events: Vec<BackendEvent>,
    ) -> BackendTick {
        let first_loss = !self.suspended.swap(true, Ordering::AcqRel);
        if first_loss {
            // The drag-finished that would release a held window cannot come now.
            self.held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
            tessera_backend::trace::log_lost_integration(
                crate::adapter::KWIN_WAYLAND_SLUG,
                &format_args!("the KWin script is gone; waiting for its Hello"),
            );
        }
        // The event drain usually announced this loss already; the core announces it once.
        events.extend(core.announce_link_loss(session_epoch(self.client.epoch())));
        core.snapshot_cache().clear();
        BackendTick {
            events,
            snapshot: None,
            failures: vec![ObservationFailure {
                stage: ObservationStage::Integration,
                detail: script_absent().to_string(),
            }],
        }
    }

    /// The desktops of the latest snapshot this driver read in the script's current session.
    fn desktops(&self) -> Result<(Vec<WorkspaceId>, WorkspaceId), BackendError> {
        let unavailable = |detail: &str| BackendError::CapabilityUnavailable {
            operation: BackendOperation::WorkspaceEnumerate,
            detail: detail.to_owned(),
        };
        if !self.declares(BackendOperation::WorkspaceEnumerate) {
            return Err(unavailable("the script is not connected"));
        }
        match &*self.desktops.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(seen) if seen.epoch == self.client.epoch() => {
                Ok((seen.workspaces.clone(), seen.active))
            }
            _ => Err(unavailable("the script has not reported its desktops yet")),
        }
    }

    pub fn declares(&self, op: BackendOperation) -> bool {
        self.client.announced_operations().contains(op)
    }
}

/// The script's epoch as the app's; the script says `0` until its first `Hello`.
pub(crate) fn session_epoch(wire: u64) -> SessionEpoch {
    SessionEpoch::from_raw(wire).unwrap_or(SessionEpoch::initial())
}

/// KWin's work area already excludes panel struts, but KWin lets a frame placed over one
/// stand, so Tessera keeps windows out of them.
pub const KWIN_WORK_AREA_SOURCE: tessera_backend::facets::WorkAreaSource =
    tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations;
