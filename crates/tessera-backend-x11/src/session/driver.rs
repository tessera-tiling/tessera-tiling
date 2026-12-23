// SPDX-License-Identifier: GPL-3.0-or-later
//! The session driver: the tick, the inventory and the facets it serves.

use super::*;

/// The facets the xfwm4 session hands out: every one. Output changes arrive through its event
/// stream (`session_operations`). The declared operations derive from this list, so a
/// declaration cannot claim a facet the session lacks.
const XFWM4_FACETS: [tessera_backend::Facet; 22] = {
    use tessera_backend::Facet;
    [
        Facet::GeometryRequest,
        Facet::GeometrySubmit,
        Facet::WindowMinimize,
        Facet::WindowFullscreen,
        Facet::WindowMaximize,
        Facet::WindowFocusRead,
        Facet::WindowFocusRequest,
        Facet::WorkspaceEnumeration,
        Facet::WorkspaceActivation,
        Facet::WindowWorkspaceMove,
        Facet::WindowSticky,
        Facet::OutputEnumeration,
        Facet::OutputGeometry,
        Facet::HotkeyRegister,
        Facet::HotkeyUnregister,
        Facet::Inspection,
        Facet::Decorations,
        Facet::Picker,
        Facet::WindowAbove,
        Facet::WindowBackground,
        Facet::PointerPosition,
        Facet::WindowSizeLimits,
    ]
};

/// The operations an xfwm4 session serves, derived from its facets and its event stream.
pub(crate) const fn xfwm4_operations() -> OperationSet {
    OperationSet::serving(&XFWM4_FACETS).with(BackendOperation::OutputObserve)
}

impl SessionDriver for Xfwm4Session {
    fn reports_mouse_resize(&self) -> bool {
        true
    }

    fn application_name_provider(&self) -> Option<&dyn tessera_backend::facets::ApplicationName> {
        Some(self)
    }
    fn session_operations(&self) -> OperationSet {
        let operations = OperationSet::serving(&[]);
        if self.outputs_enabled {
            operations.with(BackendOperation::OutputObserve)
        } else {
            operations
        }
    }

    /// EWMH and ICCCM properties carry every window fact the contract names.
    fn observable_facts(&self) -> tessera_backend::WindowFactSet {
        tessera_backend::WindowFactSet::all()
    }

    fn tick(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.apply_pending_shortcuts_if_ready()?;
        {
            let mut inner = self.inner.borrow_mut();
            inner.tick_snapshot = None;
            inner.root_reads = RootReads::default();
        }
        let (events, failures) = match self.events() {
            Ok(events) => (
                events,
                std::mem::take(&mut self.inner.borrow_mut().observation_failures),
            ),
            Err(error) => {
                let mut inner = self.inner.borrow_mut();
                let mut failures = std::mem::take(&mut inner.observation_failures);
                failures.push(failed_at(ObservationStage::EventDrain)(error));
                (inner.take_deliverable_events(), failures)
            }
        };
        // Release the cache borrow before reading a fresh inventory: snapshot
        // updates the same session state (including the built-in output).
        let cached_snapshot = self.inner.borrow_mut().tick_snapshot.take();
        let snapshot = match cached_snapshot {
            Some(snapshot) => Ok(snapshot),
            None => self.read_snapshot(),
        };
        let tick = self
            .inner
            .borrow_mut()
            .complete_tick(events, failures, snapshot);
        self.shortcut_worker.settle_after_read();
        tick
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        // The last snapshot already read the properties the metadata is made
        // of, so the answer comes from there and costs no round trip.
        if let Some(metadata) = self.inner.borrow().metadata.get(&window) {
            return Ok(Some(mark_own_process(metadata.clone(), own_pid)));
        }
        let raw = raw_window(window)?;
        ewmh::read_window_metadata(&self.connection, raw, &self.atoms)
            .map(|metadata| Some(mark_own_process(metadata, own_pid)))
    }

    /// The output that drives the display built into the machine.
    ///
    /// The embedded panel is recognized by its RandR connector, never by the
    /// enumeration index, so the identity survives a re-ordering of the
    /// outputs. The answer comes from the last output snapshot, so asking for
    /// it costs no extra RandR round trip.
    fn builtin_output(&self) -> Option<OutputId> {
        if !self.outputs_enabled {
            return None;
        }
        self.inner.borrow().builtin_output
    }

    /// A fresh inventory: the root and every client are read again, not taken from the tick.
    /// The events that would forget a kept read may still be in the queue.
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        {
            let mut inner = self.inner.borrow_mut();
            inner.root_reads = RootReads::default();
            inner.read_cache.invalidate_all();
        }
        let snapshot = self.read_snapshot();
        self.shortcut_worker.settle_after_read();
        snapshot
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.apply_pending_shortcuts_if_ready()?;
        // No borrow of `self.inner` lives across the drain: the decoders
        // mutate the same state, so each would be a borrow-panic candidate.
        let mut drain = self.inner.borrow_mut().begin_drain();
        let drained = self.drain_event_queue(&mut drain);
        let result = self.inner.borrow_mut().end_drain(drain, drained);
        self.shortcut_worker.settle_after_read();
        result
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }
    fn geometry_submit(&self) -> Option<&dyn GeometrySubmit> {
        Some(self)
    }
    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        Some(self)
    }
    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        Some(self)
    }
    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        Some(self)
    }
    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        Some(self)
    }
    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        Some(self)
    }
    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        Some(self)
    }
    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        Some(self)
    }
    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        Some(self)
    }
    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        Some(self)
    }
    fn window_above(&self) -> Option<&dyn WindowAbove> {
        Some(self)
    }
    fn window_background(&self) -> Option<&dyn WindowBackground> {
        Some(self)
    }
    fn pointer_position(&self) -> Option<&dyn tessera_backend::PointerPosition> {
        Some(self)
    }
    fn window_size_limits(&self) -> Option<&dyn tessera_backend::WindowSizeLimitsRead> {
        Some(self)
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.outputs_enabled.then_some(self)
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.outputs_enabled.then_some(self)
    }
    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        Some(self)
    }
    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        Some(self)
    }
    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        Some(self)
    }
    fn decorations(&self) -> Option<&dyn tessera_backend::DecorationFacet> {
        Some(self)
    }
    fn picker(&self) -> Option<&dyn PickerFacet> {
        Some(self)
    }

    /// Every frame is in root-window coordinates: `client_frame` translates
    /// each client to the root, and all outputs share that one plane.
    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }

    /// The window of the drag in progress, move or resize alike, from the
    /// first configure under a held button until the release. `submit`
    /// sends nothing for it meanwhile.
    fn held_windows(&self) -> std::collections::HashSet<WindowId> {
        self.inner.borrow().drag.held_window().into_iter().collect()
    }

    /// The session's wait descriptor: readable when either the X server sent
    /// an event/reply or the background shortcut keymap query completed.
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        Some(self.shortcut_worker.wake_fd())
    }

    /// Immediately when a reply wait already read events into x11rb's buffer (the
    /// socket is then not readable); otherwise the nearest
    /// of the lifecycle debounce, the hover delay and the settle deadline of
    /// a request in flight. A drag whose drop is polled (no raw button release)
    /// polls the pointer: its drop is a button release only `QueryPointer` sees.
    fn next_deadline(&self) -> Option<Instant> {
        let now = self.clock.now();
        if self.shortcut_worker.has_ready_query() {
            return Some(now);
        }
        if self.peeked.borrow().is_none() {
            match self.connection.poll_for_event() {
                Ok(None) => {}
                Ok(event) => *self.peeked.borrow_mut() = event,
                // The drain reports the broken connection.
                Err(_) => return Some(now),
            }
        }
        if self.peeked.borrow().is_some() {
            return Some(now);
        }
        self.inner.borrow().timed_deadline(now)
    }
}

/// How long a frame request has to move its window before the settle reports the frame the
/// window was left at: the state-settle budget of a window manager that answers at once.
pub const SETTLE_DEADLINE: Duration = tessera_backend::timing::SETTLE_TIMEOUT;

struct Xfwm4SettlePolicy;

impl tessera_backend::SettlePolicy for Xfwm4SettlePolicy {
    fn settle_budgets(&self) -> tessera_backend::SettleBudgets {
        tessera_backend::SettleBudgets::DEFAULT
    }
}

impl Xfwm4Session {
    /// Runs a non-geometry reread mutation through [`tessera_backend::drive`] using this
    /// session's [`SettlePolicy`] budget.
    pub(crate) fn drive_reread<T, F>(
        &self,
        submit: F,
    ) -> Result<tessera_backend::OperationResult<T>, BackendError>
    where
        F: FnOnce() -> Result<tessera_backend::OperationResult<T>, BackendError>,
    {
        use tessera_backend::SettlePolicy as _;
        let budgets = Xfwm4SettlePolicy.settle_budgets();
        let context = tessera_backend::OperationContext::with_deadline(
            tessera_backend::OperationId::FIRST,
            self.clock.now() + Duration::from_millis(budgets.state_settle_ms),
            self.clock.as_ref(),
        );
        tessera_backend::drive(
            tessera_backend::RereadMutation::new(submit),
            context,
            |result, _| tessera_backend::Judgment::from(result),
        )
    }
}

/// The operation context of a frame request sent at `submitted`.
pub(crate) fn frame_request_context(
    operation_id: OperationId,
    submitted: Instant,
    clock: &dyn Clock,
) -> tessera_backend::OperationContext<'_> {
    tessera_backend::OperationContext::with_deadline(
        operation_id,
        submitted + SETTLE_DEADLINE,
        clock,
    )
}

impl tessera_backend::facets::ApplicationName for Xfwm4Session {
    fn application_name(&self, _pid: Option<u32>, app_id: &str) -> Option<String> {
        tessera_backend::app_display_name(app_id)
    }

    fn executable_name(&self, pid: u32) -> Option<String> {
        let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
        tessera_backend::facets::executable_name(&path.to_string_lossy())
    }
}
fn mark_own_process(metadata: WindowMetadata, own_pid: Option<u32>) -> WindowMetadata {
    metadata.with_own_process(own_pid, tessera_core::own_processes::proc_executable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_metadata_matches_the_application_pid() {
        let metadata = WindowMetadata {
            pid: Some(41),
            ..WindowMetadata::default()
        };

        assert!(
            mark_own_process(metadata.clone(), Some(41))
                .own_process
                .is_known_true()
        );
        let other = WindowMetadata {
            pid: Some(42),
            ..metadata
        };
        assert!(
            !mark_own_process(other, Some(41))
                .own_process
                .is_known_true()
        );
    }
}

#[cfg(test)]
mod declared_operations_tests {
    use super::*;

    #[test]
    fn the_derived_operations_are_the_ones_xfwm4_always_declared() {
        assert_eq!(xfwm4_operations(), OperationSet::all());
    }
}
