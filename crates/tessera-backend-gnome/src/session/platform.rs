// SPDX-License-Identifier: GPL-3.0-or-later
//! The `CompositorPlatform` GNOME realizes for the bridge session driver.

use super::*;
use crate::client::bridge::GnomeBridgeClient;
use crate::error::read_error;

impl CompositorPlatform for GnomePlatform {
    type Client = GnomeBridgeClient;

    fn bridge_client(&self) -> GnomeBridgeClient {
        GnomeBridgeClient {
            client: Arc::clone(&self.client),
            held: Arc::clone(&self.held),
            outputs_fresh: Arc::clone(&self.outputs_fresh),
            hotkeys: Arc::clone(&self.hotkeys),
        }
    }

    fn declares(&self, operation: BackendOperation) -> bool {
        lock_client(&self.client)
            .announced_operations()
            .contains(operation)
    }

    fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    fn work_area_source(&self) -> tessera_backend::facets::WorkAreaSource {
        tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations
    }

    fn trace_clock(&self) -> Arc<dyn Clock> {
        Arc::new(crate::client::GnomeTraceClock)
    }

    fn reports_mouse_resize(&self) -> bool {
        lock_client(&self.client).reports_mouse_resize()
    }

    fn carries_surface_presses(&self) -> bool {
        lock_client(&self.client).indicator_was_announced()
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.held().windows()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.wake_pipe.wake_fd()
    }

    /// While suspended, the instant the dialer may try again, so the tick runs at the backoff
    /// and not at the caller's heartbeat; a connected session has no such work.
    fn next_deadline(&self) -> Option<Instant> {
        if self.suspended.load(Ordering::Acquire) {
            self.redial.as_ref()?.not_before()
        } else {
            None
        }
    }

    /// Without a redialer this is the plain cached tick. With one, a lost extension suspends the
    /// session instead of failing it: the first tick that sees the connection gone tells the app
    /// the session is gone (it stops dispatching) before it dials, whatever the dial then finds;
    /// every tick while the dial fails says so as an `Integration` observation failure (never an
    /// inventory failure, which ends the daemon after a streak) and observes no window; each
    /// tick also tries one paced dial. Once a dial succeeds the snapshot is read again as in any
    /// session and the app is released by `SnapshotReady`. The first failed dial of an outage
    /// and the return of the extension are logged once each.
    fn tick(
        &self,
        core: &BridgeSessionCore<GnomeBridgeClient>,
    ) -> Result<BackendTick, BackendError> {
        let Some(redial) = &self.redial else {
            return core.tick();
        };
        let mut events = core.drain_events()?;
        // The reader thread can notice the peer's EOF only after `events` ran: the snapshot read
        // then finds the connection gone. That is the same loss, so it is handled in this tick
        // (once) instead of surfacing as a snapshot failure of an inventory the app would count.
        let mut lost_during_read = false;
        loop {
            match self.relink(redial, core, &mut events) {
                Link::Down(failure) => {
                    return Ok(BackendTick {
                        events,
                        snapshot: None,
                        no_inventory: false,
                        failures: vec![failure],
                    });
                }
                Link::Reconnected | Link::Live => {}
            }
            let mut pending = Some(events);
            let tick = core.snapshot_cache().tick_with(
                || Ok(pending.take().unwrap_or_default()),
                || {
                    self.outputs_fresh.store(false, Ordering::Release);
                    core.read_snapshot()
                },
            )?;
            if tick.snapshot.is_none()
                && !lost_during_read
                && !lock_client(&self.client).is_connected()
            {
                lost_during_read = true;
                events = tick.events;
                continue;
            }
            return Ok(tick);
        }
    }

    fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata> {
        lock_client(&self.client).window_metadata(window)
    }

    fn outputs(
        &self,
        _core: &BridgeSessionCore<GnomeBridgeClient>,
    ) -> Result<Vec<OutputInfo>, BackendError> {
        let client = self.fresh_outputs()?;
        let mut out: Vec<_> = client
            .cached_outputs()
            .values()
            .map(|r| r.info.clone())
            .collect();
        tessera_backend::sort_outputs_by_id(&mut out);
        Ok(out)
    }

    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        let client = self.fresh_outputs()?;
        client
            .cached_outputs()
            .get(&output)
            .map(|r| r.work_area)
            .ok_or_else(|| unknown_output(output))
    }

    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        let client = self.fresh_outputs()?;
        client
            .cached_outputs()
            .get(&output)
            .map(|r| r.scale)
            .ok_or_else(|| unknown_output(output))
    }

    fn spans_workspaces(&self, output: OutputId) -> bool {
        self.fresh_outputs().is_ok_and(|client| {
            client
                .cached_outputs()
                .get(&output)
                .is_some_and(|record| record.spans_workspaces)
        })
    }

    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError> {
        let client = self.fresh_outputs()?;
        if !client.cached_outputs().contains_key(&output) {
            return Err(unknown_output(output));
        }
        // `GnomeOutputDto` carries no transform: the rotation is unknown, never an invented
        // `Normal`, until the extension sends it.
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }

    /// The pointer is the Shell's own answer at the moment of the read; nothing is cached.
    fn pointer(&self) -> Result<Point, BackendError> {
        lock_client(&self.client)
            .fetch_pointer()
            .map_err(|error| read_error("pointer", error))
    }

    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        let read = lock_client(&self.client)
            .fetch_workspaces()
            .map_err(|error| read_error("workspaces", error))?;
        Ok(read.workspaces.into_iter().map(|entry| entry.id).collect())
    }

    fn active_workspace(&self) -> Result<WorkspaceId, BackendError> {
        lock_client(&self.client)
            .fetch_workspaces()
            .map(|read| read.active)
            .map_err(|error| read_error("workspaces", error))
    }

    fn conflict_detection(&self) -> ConflictDetection {
        ConflictDetection::RegistrationOnly
    }

    fn register_hotkeys(
        &self,
        core: &BridgeSessionCore<GnomeBridgeClient>,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        self.grab(core, bindings)
    }

    fn unregister_hotkeys(
        &self,
        core: &BridgeSessionCore<GnomeBridgeClient>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        self.release(core)
    }
}
