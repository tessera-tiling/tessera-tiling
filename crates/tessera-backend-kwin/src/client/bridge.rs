// SPDX-License-Identifier: GPL-3.0-or-later
//! `KwinBridgeClient`: the KWin IPC client as the bridge's compositor client and mutation transport.

use crate::client::KWinIpcClient;
use crate::client::submit::denial_code;
use crate::contracts::KwinSettlePolicy;
use crate::error::KWinIpcError;
use crate::protocol::{
    KWinCommand, KWinEvent, KWinSnapshotPage, OperationReply, WindowStateAction, WireRect,
    observation_from_wire, workspace_from_wire, workspace_to_wire,
};
use crate::service::Watched;
use crate::session::{DesktopsSeen, session_epoch};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use tessera_backend::HeldDrags;
use tessera_backend::IpcFault;
use tessera_backend::Unanswered;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{Decorations, Snapshot};
use tessera_backend::operation::{Clock, DiagnosticCode, OperationId, SettlePolicy};
use tessera_backend::registry::{BackendError, BackendEvent};
use tessera_backend::timing::BackendTimings;
use tessera_backend::timing::walk_overran;
use tessera_backend::{
    EnvironmentDebugInfo, InspectionRequest, SessionInvalidation, WindowDebugInfo,
};
use tessera_backend_bridge::{
    BridgeCommand, BridgeMutationTransport, BridgeSignal, CompositorBridgeClient,
};
use tessera_backend_bridge::{BridgeEventRouter, Page};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
use tessera_core::rules::WindowRuleSet;

pub struct KwinBridgeClient {
    pub(crate) ipc: Arc<KWinIpcClient>,
    pub(crate) desktops: Arc<Mutex<Option<DesktopsSeen>>>,
    pub(crate) held: Arc<Mutex<HeldDrags>>,
    /// The session whose drags `held` names; the script counts its window ids anew in each.
    pub(crate) held_epoch: u64,
    pub(crate) hotkeys: Arc<BridgeEventRouter>,
    pub(crate) inspect_pages: Option<Vec<KWinSnapshotPage>>,
    pub(crate) snapshot_walk_started: Option<(u64, Instant)>,
}

impl CompositorBridgeClient for KwinBridgeClient {
    type PagePayload = KWinSnapshotPage;
    type Error = KWinIpcError;

    fn epoch(&self) -> u64 {
        self.ipc.epoch()
    }

    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError> {
        // Read before the drain: every event drained now is of this session or a later one.
        let current = self.ipc.epoch();
        let slots = self.ipc.drain_slots();
        let mut out = Vec::with_capacity(slots.len());
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut self.held_epoch, current) != current {
            held.clear();
        }
        let epoch = session_epoch(self.ipc.epoch());

        for slot in slots {
            let Some(ev) = tessera_backend_bridge::bridge_event(slot, epoch, &mut held, &mut out)
            else {
                continue;
            };
            match ev {
                KWinEvent::WindowAppeared { window_type, .. }
                | KWinEvent::WindowDisappeared { window_type, .. }
                | KWinEvent::WindowFrameChanged { window_type, .. }
                | KWinEvent::WindowStateChanged { window_type, .. }
                | KWinEvent::PointerEntered { window_type, .. }
                | KWinEvent::WindowResizeStarted { window_type, .. }
                | KWinEvent::WindowResizeFinished { window_type, .. }
                | KWinEvent::WindowDragStarted { window_type, .. }
                | KWinEvent::WindowDragFinished { window_type, .. }
                    if !crate::protocol::is_managed_window(window_type) => {}
                KWinEvent::WindowAppeared { window_id, .. } => {
                    out.push(BackendEvent::WindowAppeared(WindowId::new(window_id)));
                }
                KWinEvent::WindowDisappeared { window_id, .. } => {
                    held.forget(WindowId::new(window_id));
                    out.push(BackendEvent::WindowDisappeared(WindowId::new(window_id)));
                }
                KWinEvent::WindowFrameChanged {
                    window_id, frame, ..
                } => {
                    if let Some(r) = frame.and_then(|frame| frame.to_rect()) {
                        out.push(held.moved(WindowId::new(window_id), r));
                    }
                }
                KWinEvent::WindowStateChanged {
                    window_id, state, ..
                } => {
                    out.push(BackendEvent::WindowStateChanged {
                        window: WindowId::new(window_id),
                        state: state.into(),
                    });
                }
                KWinEvent::ActiveWindowChanged {
                    window_id,
                    window_type,
                    ..
                } => {
                    out.push(BackendEvent::ActiveWindowChanged(
                        window_id
                            .filter(|_| crate::protocol::is_managed_window(window_type))
                            .map(WindowId::new),
                    ));
                }
                KWinEvent::WorkspaceChanged { workspace_id, .. } => {
                    // Desktop 0 does not exist; a snapshot is the truth of the workspace anyway.
                    if let Some(workspace) = workspace_from_wire(workspace_id) {
                        if let Some(seen) = self
                            .desktops
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .as_mut()
                        {
                            seen.active = workspace;
                        }
                        out.push(BackendEvent::WorkspaceChanged(workspace));
                    }
                }
                KWinEvent::OutputsChanged { .. } => {
                    out.push(BackendEvent::OutputsChanged);
                }
                KWinEvent::PointerEntered { window_id, .. } => {
                    out.push(BackendEvent::PointerEntered(WindowId::new(window_id)));
                }
                KWinEvent::WindowResizeStarted {
                    window_id, frame, ..
                } => out.extend(held.resize_began(
                    WindowId::new(window_id),
                    frame.and_then(|frame| frame.to_rect()),
                )),
                KWinEvent::WindowResizeFinished {
                    window_id, frame, ..
                } => out.extend(held.resize_ended(
                    WindowId::new(window_id),
                    frame.and_then(|frame| frame.to_rect()),
                )),
                KWinEvent::WindowDragStarted {
                    window_id, frame, ..
                } => out.extend(held.began(
                    WindowId::new(window_id),
                    frame.and_then(|frame| frame.to_rect()),
                )),
                KWinEvent::WindowDragFinished { window_id, at, .. } => {
                    out.extend(held.ended(WindowId::new(window_id), at.map(|p| (p.x, p.y))))
                }
                KWinEvent::HotkeyTriggered { hotkey_id, .. }
                    if self.ipc.shared.state().woken.is_late(hotkey_id) => {}
                KWinEvent::HotkeyTriggered { hotkey_id, .. } => {
                    out.extend(self.hotkeys.route_hotkey(hotkey_id));
                }
                // Read by the command it answers while that command settles; nothing for
                // the app.
                KWinEvent::OperationObserved { .. } => {}
                KWinEvent::SessionInvalidated { epoch, .. } => {
                    held.clear();
                    out.push(BackendEvent::SessionInvalidated {
                        epoch: session_epoch(epoch),
                        reason: SessionInvalidation::IntegrationLost,
                    });
                }
            }
        }

        if std::mem::take(&mut self.ipc.shared.state().layout_changed) {
            out.push(BackendEvent::KeyboardLayoutChanged);
        }
        out.extend(self.ipc.drain_pick_events());
        Ok(out)
    }

    /// A script silent past the liveness window is gone; a client that inspects the daemon's
    /// inventory has no script link of its own.
    fn link_up(&self) -> bool {
        self.ipc.is_inspecting() || self.ipc.is_connected()
    }

    fn fetch_snapshot_page(
        &mut self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<Self::PagePayload>, Self::Error> {
        if self.ipc.is_inspecting() {
            if page_index == 0 {
                self.inspect_pages = Some(self.ipc.inspect_remote_pages()?);
            }
            let pages = self
                .inspect_pages
                .as_ref()
                .ok_or(KWinIpcError::Fault(IpcFault::Disconnected))?;
            let total_pages = pages.len();
            let page = pages
                .get(page_index)
                .cloned()
                .ok_or(KWinIpcError::Fault(IpcFault::Disconnected))?;
            return Ok(Page {
                epoch,
                page_index,
                total_pages,
                window_count: page.windows.len(),
                payload: page,
            });
        }

        let walk_epoch = if page_index == 0 {
            let walk_epoch = self.ipc.begin_snapshot_walk()?;
            self.snapshot_walk_started = Some((walk_epoch, Instant::now()));
            walk_epoch
        } else {
            self.snapshot_walk_started
                .map_or(epoch, |(walk_epoch, _)| walk_epoch)
        };

        if let Some((_, started)) = self.snapshot_walk_started
            && walk_overran(started.elapsed(), self.ipc.snapshot_walk_budget())
        {
            self.ipc.mark_resnapshot_required();
            return Err(KWinIpcError::Timeout);
        }

        let page = self.ipc.fetch_snapshot_page(walk_epoch, page_index);
        if page.is_err() {
            self.ipc.mark_resnapshot_required();
        }
        page
    }

    fn snapshot_fault(error: Self::Error) -> BackendError {
        crate::error::snapshot_error(error)
    }

    fn assemble_snapshot(
        &self,
        epoch: SessionEpoch,
        pages: Vec<Self::PagePayload>,
    ) -> Result<Snapshot, Self::Error> {
        let inspecting = self.ipc.is_inspecting();
        let snapshot = self
            .ipc
            .assemble_snapshot_pages(epoch.raw().get(), pages, !inspecting)
            .inspect_err(|_| {
                if !inspecting {
                    self.ipc.mark_resnapshot_required();
                }
            })?;
        *self.desktops.lock().unwrap_or_else(PoisonError::into_inner) = Some(DesktopsSeen {
            epoch: epoch.raw().get(),
            workspaces: snapshot.workspaces.clone(),
            active: snapshot.workspace,
        });
        Ok(snapshot)
    }

    fn inspect_windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        crate::inspection::inspect_windows(&self.ipc, request, rules)
    }

    fn inspect_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        crate::inspection::inspect_environment(&self.ipc)
    }
}

impl BridgeMutationTransport for KwinBridgeClient {
    fn send_command(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, KWinIpcError> {
        let (command, needs, watched) = kwin_command(epoch, operation_id.0, command);
        if let Some(watched) = watched {
            self.ipc.watch(watched);
        }
        Ok(self
            .ipc
            .dispatch(epoch, needs, operation_id, command)?
            .map(|reply| match reply {
                OperationReply::AppliedState {
                    operation_id,
                    observed,
                    unchanged,
                } => OperationReply::AppliedState {
                    operation_id,
                    observed: observation_from_wire(observed),
                    unchanged,
                },
                other => other,
            }))
    }

    fn next_signal(&mut self, until: Instant) -> Option<BridgeSignal> {
        self.ipc.next_signal(until)
    }

    fn end_watch(&mut self) {
        self.ipc.unwatch();
    }

    fn denial_code(&self, reason: &str) -> DiagnosticCode {
        denial_code(reason)
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.ipc.shared.clock)
    }

    fn timings(&self) -> BackendTimings {
        KwinSettlePolicy.timings()
    }

    fn previous_frame(&self, window: WindowId) -> Option<Rect> {
        self.ipc.shared.state().gate.frame(window.raw())
    }

    fn record_frame(&mut self, window: WindowId, frame: Rect) {
        self.ipc.shared.state().gate.set_frame(window.raw(), frame);
    }
}

/// The script command for `command`, the operations it needs announced, and the signals it
/// settles on.
fn kwin_command(
    epoch: u64,
    operation_id: u64,
    command: BridgeCommand,
) -> (KWinCommand, &'static [BackendOperation], Option<Watched>) {
    let state = |window: WindowId, action| KWinCommand::SetWindowState {
        epoch,
        operation_id,
        window_id: window.raw(),
        action,
    };
    let (command, needs): (_, &'static [BackendOperation]) = match command {
        BridgeCommand::SetGeometry { window, target } => {
            let command = KWinCommand::MoveResizeWindow {
                epoch,
                operation_id,
                window_id: window.raw(),
                frame: WireRect::from_rect(target),
            };
            let needs = &[BackendOperation::WindowMove, BackendOperation::WindowResize];
            #[cfg(feature = "test-doubles")]
            let watched = Some(Watched::Frame {
                window_id: window.raw(),
            });
            #[cfg(not(feature = "test-doubles"))]
            let watched = None;
            return (command, needs, watched);
        }
        BridgeCommand::Focus { window } => (
            KWinCommand::FocusWindow {
                epoch,
                operation_id,
                window_id: window.raw(),
            },
            &[BackendOperation::WindowFocusRequest],
        ),
        BridgeCommand::ActivateWorkspace { workspace } => (
            KWinCommand::ActivateWorkspace {
                epoch,
                operation_id,
                workspace_id: workspace_to_wire(workspace),
            },
            &[BackendOperation::WorkspaceActivate],
        ),
        BridgeCommand::MoveToWorkspace { window, workspace } => (
            KWinCommand::MoveWindowToWorkspace {
                epoch,
                operation_id,
                window_id: window.raw(),
                workspace_id: workspace_to_wire(workspace),
            },
            &[BackendOperation::WindowWorkspaceMove],
        ),
        BridgeCommand::SetSticky { window, sticky } => (
            state(
                window,
                if sticky {
                    WindowStateAction::PinSticky
                } else {
                    WindowStateAction::UnpinSticky
                },
            ),
            &[BackendOperation::WindowSticky],
        ),
        BridgeCommand::SetMaximized { window, maximized } => {
            if maximized {
                (
                    state(window, WindowStateAction::Maximize),
                    &[BackendOperation::WindowMaximize],
                )
            } else {
                (
                    state(window, WindowStateAction::Unmaximize),
                    &[BackendOperation::WindowUnmaximize],
                )
            }
        }
        BridgeCommand::SetFullscreen { window, fullscreen } => (
            state(
                window,
                if fullscreen {
                    WindowStateAction::EnterFullscreen
                } else {
                    WindowStateAction::ExitFullscreen
                },
            ),
            &[BackendOperation::WindowFullscreen],
        ),
        BridgeCommand::Minimize { window } => (
            state(window, WindowStateAction::Minimize),
            &[BackendOperation::WindowMinimize],
        ),
        BridgeCommand::SetDecorations {
            window,
            decorations,
        } => (
            KWinCommand::SetWindowDecoration {
                epoch,
                operation_id,
                window_id: window.raw(),
                hidden: decorations == Decorations::Hidden,
            },
            &[
                BackendOperation::DecorationRead,
                BackendOperation::DecorationSet,
            ],
        ),
    };
    (command, needs, Some(Watched::Operation { operation_id }))
}
