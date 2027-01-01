// SPDX-License-Identifier: GPL-3.0-or-later
//! The `CompositorPlatform` KWin realizes for the bridge session driver, and its picker.

use super::*;
use crate::client::bridge::KwinBridgeClient;
use crate::error::{hotkey_error, protocol_error};
use std::time::Instant;
use tessera_backend::facets::HotkeyReleaseEvidence;
use tessera_backend::link::tick_across_loss;

impl CompositorPlatform for KwinPlatform {
    type Client = KwinBridgeClient;

    fn bridge_client(&self) -> KwinBridgeClient {
        KwinBridgeClient {
            ipc: Arc::clone(&self.client),
            desktops: Arc::clone(&self.desktops),
            held: Arc::clone(&self.held),
            held_epoch: self.client.epoch(),
            hotkeys: Arc::clone(&self.hotkeys),
            inspect_pages: None,
            snapshot_walk_started: None,
        }
    }

    fn declares(&self, operation: BackendOperation) -> bool {
        Self::declares(self, operation)
    }

    fn clock(&self) -> &dyn Clock {
        &SystemClock
    }

    fn work_area_source(&self) -> tessera_backend::facets::WorkAreaSource {
        tessera_backend::TESSERA_COMPUTED_WORK_AREA_SOURCE
    }

    fn reports_mouse_resize(&self) -> bool {
        self.client.reports_mouse_resize()
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .windows()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.client.wake_fd()
    }

    /// While the bus connection of the endpoint is lost, the instant of the next attempt to serve
    /// it, so the tick runs then and not at the caller's heartbeat.
    fn next_deadline(&self) -> Option<Instant> {
        self.client.serve_again_at()
    }

    /// A script that went silent suspends the session instead of failing it: the first tick that
    /// sees it gone tells the app (it stops dispatching), and every tick until the script's own
    /// `Hello` timer reconnects reports an `Integration` observation failure (never a `Snapshot`
    /// one, which ends the daemon after a streak) with no window. The snapshot is read again on
    /// reconnect and the app is released by `SnapshotReady`. A lost bus connection is the same
    /// loss, and each tick also tries once to serve the endpoint again.
    fn tick(
        &self,
        core: &BridgeSessionCore<KwinBridgeClient>,
    ) -> Result<BackendTick, BackendError> {
        if self.client.is_inspecting() {
            return core.tick();
        }
        let mut unserved = self.client.keep_served();
        let mut down = false;
        let tick = tick_across_loss(
            core.snapshot_cache(),
            core.drain_events()?,
            |events| {
                down = !self.client.is_connected();
                if down {
                    Err(self.suspend(core, events, unserved.take()))
                } else {
                    Ok(())
                }
            },
            || core.read_snapshot(),
            || self.client.is_connected(),
        )?;
        if !down
            && (tick.snapshot.is_some() || self.client.is_connected())
            && self.suspended.swap(false, Ordering::AcqRel)
        {
            tessera_backend::trace::log_integration_restored(
                crate::adapter::KWIN_WAYLAND_SLUG,
                &format_args!("the KWin script is back; its snapshot was read again"),
            );
        }
        Ok(tick)
    }

    fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata> {
        self.client.window_metadata(window)
    }

    fn offers_inspection(&self) -> bool {
        // A client that reads the running daemon's inventory has no script announcement of its
        // own; its snapshot reports why there is no inventory.
        self.client.is_inspecting() || self.declares(BackendOperation::WindowEnumerate)
    }

    /// The outputs are the ones a snapshot reports.
    fn outputs(
        &self,
        core: &BridgeSessionCore<KwinBridgeClient>,
    ) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(core.read_snapshot()?.outputs)
    }

    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        let record = self
            .client
            .output_geometry_record(output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        record.work_area.ok_or_else(|| {
            BackendError::malformed(
                "work_area",
                format!("output {output:?} reports no usable work area"),
            )
        })
    }

    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        let record = self
            .client
            .output_geometry_record(output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        record.scale.ok_or_else(|| {
            BackendError::malformed(
                "scale",
                format!("output {output:?} reports an invalid scale"),
            )
        })
    }

    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError> {
        self.client
            .output_geometry_record(output)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        // The script never reports rotation: unknown output errors, known output is unsupported.
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }

    /// The pointer is the one the first snapshot page carries, read fresh on each call.
    fn pointer(&self) -> Result<Point, BackendError> {
        match self.client.read_pointer() {
            Ok(Some(point)) => Ok(point),
            // KWin gave the script no position: say so, never a point made up.
            Ok(None) => Err(BackendError::CapabilityUnavailable {
                operation: BackendOperation::PointerRead,
                detail: "KWin reported no cursor position".to_owned(),
            }),
            Err(error @ KWinIpcError::Fault(_)) => Err(error.into()),
            Err(other) => Err(protocol_error(other)),
        }
    }

    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        self.desktops().map(|(all, _)| all)
    }

    fn active_workspace(&self) -> Result<WorkspaceId, BackendError> {
        self.desktops().map(|(_, active)| active)
    }

    /// `registerShortcut` answers nothing when another application holds the sequence, so only
    /// what is refused before sending (a repeat, an unnamed key) is a collision.
    fn conflict_detection(&self) -> ConflictDetection {
        ConflictDetection::None
    }

    fn register_hotkeys(
        &self,
        core: &BridgeSessionCore<KwinBridgeClient>,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let base = self.hotkeys.next_hotkey_base();
        let plan = plan_registration(bindings, base, self.client.layout());
        let epoch = self.client.epoch();
        let result = self
            .client
            .submit_register_hotkeys(epoch, core.next_operation(), plan.hotkeys.clone())
            .map_err(hotkey_error)?;
        let registered = match result {
            OperationResult::Applied { observed, .. } => observed,
            OperationResult::Unsupported { reason } => {
                return Ok(OperationResult::Unsupported { reason });
            }
            OperationResult::Denied { reason } => return Ok(OperationResult::Denied { reason }),
            OperationResult::Partial { detail, .. } => {
                return Ok(OperationResult::Partial {
                    observed: None,
                    detail,
                });
            }
            OperationResult::PendingConfirmation { .. } => {
                return Ok(OperationResult::unconfirmed());
            }
        };
        let (grabbed, complete) = HotkeyRegisterOutcome::account_exact_grabs(
            plan.hotkeys.iter().map(|hotkey| hotkey.id),
            &registered,
        );
        self.client.tidy_shortcut_list(plan.stale, plan.unspelled);
        let known = self.hotkeys.record_hotkeys(base, bindings, &grabbed);
        Ok(HotkeyRegisterOutcome::confirmed_reply(
            complete && known,
            plan.refused,
            &SystemClock,
        ))
    }

    fn unregister_hotkeys(
        &self,
        core: &BridgeSessionCore<KwinBridgeClient>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        let epoch = self.client.epoch();
        let released = self
            .client
            .submit_unregister_hotkeys(epoch, core.next_operation())
            .map_err(hotkey_error)?;
        if HotkeyReleaseEvidence::from_reply(&released).clears_routes() {
            self.hotkeys.clear_hotkeys();
        }
        Ok(match released {
            OperationResult::Applied { observed, at } => OperationResult::Applied {
                observed: HotkeyUnregisterOutcome::from_released(observed != 0),
                at,
            },
            OperationResult::Unsupported { reason } => OperationResult::Unsupported { reason },
            OperationResult::Denied { reason } => OperationResult::Denied { reason },
            _ => OperationResult::unconfirmed(),
        })
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        gate(self.client.can_pick(), self)
    }
}

impl PickerFacet for KwinPlatform {
    fn begin_pick(&self) -> Result<(), BackendError> {
        self.client.begin_pick().map_err(|error| {
            BackendError::protocol(
                tessera_backend::BackendOperation::WindowPick,
                error.to_string(),
            )
        })
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        self.client.cancel_pick();
        Ok(())
    }
}
