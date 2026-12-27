// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake window manager backend.

use std::collections::{BTreeMap, HashSet};
#[cfg(unix)]
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::time::Instant;

use tessera_app::wiring::Clock;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, Facet, FocusOutcome, GeometryOutcome,
    GeometryRequest, GeometryStatus, GeometrySubmit, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    OperationId, OperationResult, OperationSet, OutputEnumeration, OutputGeometry, OutputId,
    OutputInfo, PointerPosition, ScreenSpace, SessionDriver, Snapshot, WarpOutcome,
    WindowFocusRead, WindowFocusRequest, WindowId, WindowMaximize, WindowMinimize, WindowSticky,
    WindowStickyOutcome, WindowWorkspaceMove, WindowWorkspaceMoveOutcome, WorkAreaSource,
    WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect};

mod hotkeys;

use super::{READ_ONLY_OPERATIONS, Shared, answered_frame, snapshot};

pub struct Driver(pub Arc<Shared>);

impl Driver {
    /// `handle`, unless the opening probe withheld one of `facet`'s operations from the full
    /// fake declaration.
    fn declared<'a, T: ?Sized>(&self, facet: Facet, handle: Option<&'a T>) -> Option<&'a T> {
        let declared = *self.0.declared.lock().unwrap();
        handle.filter(|_| {
            declared.is_none_or(|set| {
                facet.operations().iter().all(|op| {
                    set.contains(*op) || !super::factory::FULL_X11_OPERATIONS.contains(*op)
                })
            })
        })
    }
}

impl SessionDriver for Driver {
    fn reports_mouse_resize(&self) -> bool {
        true
    }

    fn carries_surface_presses(&self) -> bool {
        self.0.surface_press.get().is_some()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        if *self.0.faults.no_inventory.lock().unwrap() {
            return Err(BackendError::NoInventory);
        }
        if *self.0.faults.fail_snapshot.lock().unwrap() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowEnumerate,
                "mock inventory lost",
            ));
        }
        self.0.land_late_frames();
        Ok(self
            .0
            .inventory
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(snapshot))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.0.read_socket();
        let events = std::mem::take(&mut *self.0.buffered.lock().unwrap());
        if events
            .iter()
            .any(|event| matches!(event, BackendEvent::OutputsChanged))
        {
            self.0.own_work_areas.lock().unwrap().clear();
        }
        Ok(events)
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        if self.0.surface_press.get().is_some() {
            self.0.log.lock().unwrap().push("fresh read".into());
        }
        self.tick()
    }

    fn trace_clock(&self) -> Arc<dyn tessera_backend::operation::Clock> {
        match self.0.clock.lock().unwrap().clone() {
            Some(clock) => Arc::new(clock),
            None => Arc::new(tessera_backend::operation::SystemClock),
        }
    }

    fn builtin_output(&self) -> Option<OutputId> {
        *self.0.builtin_output.lock().unwrap()
    }

    fn output_handle(&self, output: OutputId) -> Option<tessera_backend::OutputHandle> {
        self.0.handles.lock().unwrap().get(&output).cloned()
    }

    fn restore_workspace_ids(
        &self,
        known: &BTreeMap<String, WorkspaceId>,
        next: WorkspaceId,
    ) -> bool {
        *self.0.restored_workspaces.lock().unwrap() = Some((known.clone(), next));
        *self.0.names_workspaces.lock().unwrap()
    }

    fn screen_space(&self) -> ScreenSpace {
        *self.0.screen_space.lock().unwrap()
    }
    fn held_windows(&self) -> HashSet<WindowId> {
        self.0.held.lock().unwrap().clone()
    }
    fn lists_every_window(&self) -> bool {
        *self.0.lists_every_window.lock().unwrap()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.0.socket.get().map(AsFd::as_fd)
    }

    fn next_deadline(&self) -> Option<Instant> {
        let buffered = (!self.0.buffered.lock().unwrap().is_empty()).then(Instant::now);
        [*self.0.next_deadline.lock().unwrap(), buffered]
            .into_iter()
            .flatten()
            .min()
    }

    fn session_operations(&self) -> OperationSet {
        READ_ONLY_OPERATIONS
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.declared(
            Facet::GeometryRequest,
            (!*self.0.faults.hide_geometry_request.lock().unwrap())
                .then_some(self as &dyn GeometryRequest),
        )
    }
    fn geometry_submit(&self) -> Option<&dyn GeometrySubmit> {
        self.declared(
            Facet::GeometrySubmit,
            (!*self.0.faults.hide_geometry_submit.lock().unwrap())
                .then_some(self as &dyn GeometrySubmit),
        )
    }
    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        self.declared(
            Facet::WindowMinimize,
            (!*self.0.faults.hide_minimize.lock().unwrap()).then_some(self as &dyn WindowMinimize),
        )
    }
    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        self.declared(Facet::WindowMaximize, Some(self))
    }

    fn window_metadata(
        &self,
        window: WindowId,
        _own_pid: Option<u32>,
    ) -> Result<Option<tessera_backend::facets::WindowMetadata>, BackendError> {
        Ok(self.0.metadata.lock().unwrap().get(&window).cloned())
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.declared(Facet::WindowFocusRead, Some(self))
    }
    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        self.declared(
            Facet::WindowFocusRequest,
            (!*self.0.faults.hide_focus_request.lock().unwrap())
                .then_some(self as &dyn WindowFocusRequest),
        )
    }
    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        self.declared(Facet::WorkspaceEnumeration, Some(self))
    }
    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        self.declared(
            Facet::WorkspaceActivation,
            (!*self.0.faults.hide_workspace_activation.lock().unwrap())
                .then_some(self as &dyn WorkspaceActivation),
        )
    }
    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        self.declared(Facet::WindowWorkspaceMove, Some(self))
    }
    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        self.declared(
            Facet::WindowSticky,
            (!*self.0.faults.hide_sticky.lock().unwrap()).then_some(self as &dyn WindowSticky),
        )
    }
    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        self.declared(
            Facet::PointerPosition,
            self.0
                .pointer
                .lock()
                .unwrap()
                .is_some()
                .then_some(self as &dyn PointerPosition),
        )
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.declared(Facet::OutputEnumeration, Some(self))
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.declared(Facet::OutputGeometry, Some(self))
    }
    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        self.declared(
            Facet::HotkeyRegister,
            (!*self.0.faults.hide_hotkeys.lock().unwrap())
                .then_some(self as &dyn GlobalHotkeyRegister),
        )
    }
    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        self.declared(
            Facet::HotkeyUnregister,
            (!*self.0.faults.hide_hotkeys.lock().unwrap())
                .then_some(self as &dyn GlobalHotkeyUnregister),
        )
    }
}

impl GeometrySubmit for Driver {
    /// Only a held window takes the asynchronous path, and it is swallowed,
    /// as xfwm4 does under a drag. Every other request falls back to the
    /// synchronous [`Self::request`].
    fn submit(&self, window: WindowId, _target: Rect) -> Result<(), BackendError> {
        if self.0.held.lock().unwrap().contains(&window) {
            self.0.record(format!("swallowed:{}", window.raw()));
            return Ok(());
        }
        Err(tessera_backend::unsupported_operation(
            BackendOperation::WindowMove,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
}

impl GeometryRequest for Driver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        if *self.0.faults.fail_geometry_connection.lock().unwrap() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowMove,
                "mock connection lost",
            ));
        }
        if *self.0.faults.deny_geometry_window.lock().unwrap() == Some(window) {
            self.0.record(format!("geometry-denied:{}", window.raw()));
            return Ok(OperationResult::Denied {
                reason: tessera_backend::DiagnosticCode::RequestFailed,
            });
        }
        if *self.0.faults.fail_geometry_window.lock().unwrap() == Some(window) {
            return Err(BackendError::WindowGone { window });
        }
        // The reply wait reads the socket, and with it every event that
        // reached it meanwhile.
        let arrived = std::mem::take(&mut *self.0.arrive_during_request.lock().unwrap());
        self.0.events.lock().unwrap().extend(arrived);
        self.0.read_socket();
        self.0.record(format!(
            "geometry:{}:{},{},{}x{}",
            window.raw(),
            target.x(),
            target.y(),
            target.width(),
            target.height()
        ));
        if let Some(delay) = self
            .0
            .pending_confirmation
            .lock()
            .unwrap()
            .get(&window)
            .copied()
        {
            let now = self
                .0
                .clock
                .lock()
                .unwrap()
                .as_ref()
                .map(Clock::now)
                .unwrap_or_else(Instant::now);
            return Ok(OperationResult::PendingConfirmation {
                operation_id: OperationId::FIRST,
                deadline: now + delay,
            });
        }
        let status = self
            .0
            .geometry_answers
            .lock()
            .unwrap()
            .get(&window)
            .copied()
            .unwrap_or(GeometryStatus::Applied);
        let current = self
            .snapshot()
            .ok()
            .and_then(|inventory| inventory.window(window).map(|info| info.frame));
        let ceiling = self.0.max_widths.lock().unwrap().get(&window).copied();
        let min_width = self.0.min_widths.lock().unwrap().get(&window).copied();
        let min_height = self.0.min_heights.lock().unwrap().get(&window).copied();
        let width = target.width().max(min_width.unwrap_or(0));
        let width = ceiling.map_or(width, |max| width.min(max));
        let height = target.height().max(min_height.unwrap_or(0));
        let (status, effective) = if width != target.width() || height != target.height() {
            (
                GeometryStatus::Clamped,
                Rect::new(target.x(), target.y(), width, height).unwrap(),
            )
        } else if min_width.is_some() || min_height.is_some() {
            (GeometryStatus::Applied, target)
        } else {
            (status, answered_frame(status, target, current))
        };
        if *self.0.apply_frames.lock().unwrap() {
            let delay = self.0.apply_delay.lock().unwrap().get(&window).copied();
            let now = self.0.clock.lock().unwrap().as_ref().map(Clock::now);
            if let (Some(delay), Some(now)) = (delay, now) {
                // A slow client: answered now, applied later, every request
                // in its own turn (the late frames land in the order given).
                self.0
                    .late_frames
                    .lock()
                    .unwrap()
                    .push((now + delay, window, effective));
            } else {
                Shared::apply_frame(&mut self.0.inventory.lock().unwrap(), window, effective);
            }
        }
        let observed = GeometryOutcome::new(window, target, effective, status);
        Ok(match status {
            GeometryStatus::Applied => OperationResult::Applied {
                observed,
                at: Instant::now(),
            },
            GeometryStatus::Clamped | GeometryStatus::Rejected | GeometryStatus::Suppressed => {
                OperationResult::Partial {
                    observed: Some(observed),
                    detail: tessera_backend::DiagnosticCode::IncompleteObservation,
                }
            }
        })
    }
}

impl WindowMaximize for Driver {
    /// Logged as `unmaximize:<id>`, so a test sees whether, and in which
    /// order against the frame, the session asked for it.
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<tessera_backend::facets::WindowStateOutcome>, BackendError> {
        self.0.record(format!("unmaximize:{}", window.raw()));
        if *self.0.faults.err_unsupported_unmaximize.lock().unwrap() {
            return Err(tessera_backend::unsupported_operation(
                BackendOperation::WindowUnmaximize,
                tessera_backend::UnsupportedReason::NotImplemented,
            ));
        }
        if *self.0.faults.unsupported_unmaximize.lock().unwrap() {
            return Ok(OperationResult::Unsupported {
                reason: tessera_backend::DiagnosticCode::OperationAbsent,
            });
        }
        if *self.0.faults.deny_unmaximize.lock().unwrap() {
            return Ok(OperationResult::Denied {
                reason: tessera_backend::DiagnosticCode::RequestFailed,
            });
        }
        Ok(OperationResult::Applied {
            observed: tessera_backend::facets::WindowStateOutcome {
                window,
                status: tessera_backend::facets::RequestStatus::Executed,
            },
            at: Instant::now(),
        })
    }

    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<tessera_backend::facets::WindowStateOutcome>, BackendError> {
        self.0.record(format!("maximize:{}", window.raw()));
        Ok(OperationResult::Applied {
            observed: tessera_backend::facets::WindowStateOutcome {
                window,
                status: tessera_backend::facets::RequestStatus::Executed,
            },
            at: Instant::now(),
        })
    }
}

impl WindowMinimize for Driver {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<tessera_backend::facets::WindowStateOutcome>, BackendError> {
        if *self.0.faults.unsupported_minimize.lock().unwrap() {
            return Ok(OperationResult::Unsupported {
                reason: tessera_backend::DiagnosticCode::OperationAbsent,
            });
        }
        if *self.0.faults.fail_minimize.lock().unwrap() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowMinimize,
                "mock iconify refused",
            ));
        }
        self.0.record(format!("minimize:{}", window.raw()));
        if *self.0.faults.deny_minimize.lock().unwrap() {
            return Ok(OperationResult::Denied {
                reason: tessera_backend::DiagnosticCode::RequestFailed,
            });
        }
        Ok(OperationResult::Applied {
            observed: tessera_backend::facets::WindowStateOutcome {
                window,
                status: tessera_backend::facets::RequestStatus::Executed,
            },
            at: Instant::now(),
        })
    }
}

impl WindowFocusRead for Driver {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        Ok(Some(WindowId::new(1)))
    }
}

impl WindowFocusRequest for Driver {
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        if *self.0.faults.fail_focus_protocol.lock().unwrap() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowFocusRequest,
                "mock focus lost",
            ));
        }
        if *self.0.faults.fail_focus.lock().unwrap() {
            return Err(BackendError::WindowGone { window });
        }
        self.0.record(format!("focus:{}", window.raw()));
        Ok(OperationResult::Applied {
            observed: FocusOutcome::Executed { window },
            at: Instant::now(),
        })
    }

    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError> {
        self.0.record(format!("warp:{}", window.raw()));
        Ok(OperationResult::Applied {
            observed: WarpOutcome::Executed { window },
            at: Instant::now(),
        })
    }
}

impl WorkspaceEnumeration for Driver {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        Ok(snapshot().workspaces)
    }

    fn active(&self) -> Result<WorkspaceId, BackendError> {
        Ok(*self.0.active_workspace.lock().unwrap())
    }
}

impl WorkspaceActivation for Driver {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        self.0.record(format!("activate:{}", workspace.raw()));
        *self.0.active_workspace.lock().unwrap() = workspace;
        Ok(OperationResult::Applied {
            observed: WorkspaceActivationOutcome::Executed { workspace },
            at: Instant::now(),
        })
    }
}

impl WindowWorkspaceMove for Driver {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        self.0
            .record(format!("workspace:{}:{}", window.raw(), workspace.raw()));
        Ok(OperationResult::Applied {
            observed: WindowWorkspaceMoveOutcome::Executed { window, workspace },
            at: Instant::now(),
        })
    }
}

impl WindowSticky for Driver {
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError> {
        if *self.0.faults.fail_sticky.lock().unwrap() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowSticky,
                "mock sticky refused",
            ));
        }
        self.0.record(format!("sticky:{}:{}", window.raw(), sticky));
        Ok(OperationResult::Applied {
            observed: WindowStickyOutcome::Executed { window, sticky },
            at: Instant::now(),
        })
    }
}

impl OutputEnumeration for Driver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(self
            .0
            .inventory
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(snapshot)
            .outputs)
    }
}

impl PointerPosition for Driver {
    fn pointer(&self) -> Result<Point, BackendError> {
        if *self.0.faults.fail_pointer_read.lock().unwrap() {
            return Err(BackendError::protocol(
                BackendOperation::PointerRead,
                "mock pointer read refused",
            ));
        }
        (*self.0.pointer.lock().unwrap()).ok_or_else(|| {
            tessera_backend::unsupported_operation(
                BackendOperation::PointerRead,
                tessera_backend::UnsupportedReason::NotImplemented,
            )
        })
    }
}

impl OutputGeometry for Driver {
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        if let Some(area) = self.0.work_areas.lock().unwrap().get(&output) {
            return Ok(*area);
        }
        if let Some(area) = self.0.own_work_areas.lock().unwrap().get(&output) {
            return Ok(*area);
        }
        let frame = OutputEnumeration::outputs(self)?
            .iter()
            .find(|info| info.output == output)
            .and_then(|info| info.frame)
            .ok_or_else(|| tessera_backend::unknown_output(output))?;
        self.0.own_work_areas.lock().unwrap().insert(output, frame);
        Ok(frame)
    }

    fn scale(
        &self,
        output: OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, BackendError> {
        Ok(self
            .0
            .scales
            .lock()
            .unwrap()
            .get(&output)
            .copied()
            .unwrap_or(tessera_core::geometry::RationalScale::ONE))
    }

    /// The fake reports an upright output: the default refuses an unreadable
    /// rotation, and native placements refuse an unknown one.
    fn rotation(
        &self,
        _output: OutputId,
    ) -> Result<tessera_core::geometry::Rotation, BackendError> {
        Ok(tessera_core::geometry::Rotation::Normal)
    }

    fn work_area_source(&self) -> WorkAreaSource {
        *self.0.work_area_source.lock().unwrap()
    }

    fn spans_workspaces(&self, output: OutputId) -> bool {
        self.0.spanning.lock().unwrap().contains(&output)
    }
}
