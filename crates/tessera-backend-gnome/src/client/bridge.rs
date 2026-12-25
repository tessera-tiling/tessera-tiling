// SPDX-License-Identifier: GPL-3.0-or-later
//! `GnomeBridgeClient`: the extension IPC client as the bridge's compositor client and window operations.

use crate::client::{GnomeIpcClient, GnomeTraceClock, denial_code};
use crate::error::GnomeBridgeError;
use crate::hotkeys::HotkeyBook;
use crate::inspection::{inspect_environment_with, inspect_windows_with};
use crate::protocol::{GnomeEvent, GnomeSnapshotPage, OperationReply};
use crate::session::{lock_client, session_epoch};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tessera_backend::HeldDrags;
use tessera_backend::Unanswered;
use tessera_backend::facets::Snapshot;
use tessera_backend::operation::{Clock, DiagnosticCode, OperationId};
use tessera_backend::registry::{BackendError, BackendEvent};
use tessera_backend::{
    EnvironmentDebugInfo, InspectionRequest, SessionInvalidation, WindowDebugInfo,
};
use tessera_backend_bridge::Page;
use tessera_backend_bridge::{
    BridgeCommand, BridgeMutationTransport, BridgeSignal, CompositorBridgeClient,
};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
use tessera_core::{WindowRuleSet, WorkspaceId};

/// [`CompositorBridgeClient`] implementation backed by the shared GNOME IPC client.
pub struct GnomeBridgeClient {
    pub(crate) client: Arc<Mutex<GnomeIpcClient>>,
    pub(crate) held: Arc<Mutex<HeldDrags>>,
    pub(crate) outputs_fresh: Arc<AtomicBool>,
    pub(crate) hotkeys: Arc<HotkeyBook>,
}

impl GnomeBridgeClient {
    fn translate_events(
        &self,
        raw_events: Vec<tessera_backend::Slot<GnomeEvent>>,
        client: &GnomeIpcClient,
    ) -> Vec<BackendEvent> {
        let mut out = Vec::with_capacity(raw_events.len());
        let mut held = self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for slot in raw_events {
            let Some(ev) = tessera_backend_bridge::bridge_event(
                slot,
                session_epoch(client.epoch()),
                &mut held,
                &mut out,
            ) else {
                self.outputs_fresh.store(false, Ordering::Release);
                continue;
            };
            match ev {
                GnomeEvent::WindowAppeared { window_id, .. } => {
                    out.push(BackendEvent::WindowAppeared(WindowId::new(window_id)));
                }
                GnomeEvent::WindowDisappeared { window_id, .. } => {
                    held.forget(WindowId::new(window_id));
                    out.push(BackendEvent::WindowDisappeared(WindowId::new(window_id)));
                }
                GnomeEvent::WindowFrameChanged {
                    window_id, frame, ..
                } => {
                    if let Some(r) = frame.to_rect() {
                        out.push(held.moved(WindowId::new(window_id), r));
                    }
                }
                GnomeEvent::WindowStateChanged {
                    window_id, state, ..
                } => {
                    out.push(BackendEvent::WindowStateChanged {
                        window: WindowId::new(window_id),
                        state: state.into(),
                    });
                }
                GnomeEvent::ActiveWindowChanged { window_id, .. } => {
                    out.push(BackendEvent::ActiveWindowChanged(
                        window_id.map(WindowId::new),
                    ));
                }
                GnomeEvent::WorkspaceChanged { workspace_id, .. } => {
                    out.push(BackendEvent::WorkspaceChanged(WorkspaceId::new(
                        workspace_id,
                    )));
                }
                GnomeEvent::WorkspacesChanged {
                    active_workspace, ..
                } => {
                    out.push(BackendEvent::WorkspaceChanged(WorkspaceId::new(
                        active_workspace,
                    )));
                }
                GnomeEvent::HotkeyTriggered { hotkey_id, .. } => {
                    // An id this driver never grabbed (a stale grab of a past registration) triggers nothing.
                    if let Some(action) = self.hotkeys.action(hotkey_id) {
                        out.push(BackendEvent::ShortcutTriggered(action));
                    }
                }
                GnomeEvent::IndicatorActivated {
                    publish_seq, id, ..
                } => {
                    // The sink only queues the action; nothing here waits on the app.
                    if let Some(sink) = client.indicator_sink() {
                        sink(publish_seq, id);
                    }
                }
                GnomeEvent::WindowResizeStarted {
                    window_id, frame, ..
                } => out.extend(held.resize_began(WindowId::new(window_id), frame.to_rect())),
                GnomeEvent::WindowResizeFinished {
                    window_id, frame, ..
                } => out.extend(held.resize_ended(WindowId::new(window_id), frame.to_rect())),
                GnomeEvent::WindowDragBegan {
                    window_id, frame, ..
                } => out.extend(held.began(WindowId::new(window_id), frame.to_rect())),
                GnomeEvent::WindowDragEnded {
                    window_id, x, y, ..
                } => out.extend(held.ended(WindowId::new(window_id), Some((x, y)))),
                GnomeEvent::OutputsChanged { .. } => {
                    self.outputs_fresh.store(false, Ordering::Release);
                    out.push(BackendEvent::OutputsChanged);
                }
                GnomeEvent::SessionInvalidated { epoch, .. } => {
                    held.clear();
                    self.outputs_fresh.store(false, Ordering::Release);
                    out.push(BackendEvent::SessionInvalidated {
                        epoch: session_epoch(epoch),
                        reason: SessionInvalidation::IntegrationLost,
                    });
                }
            }
        }
        out
    }
}

impl CompositorBridgeClient for GnomeBridgeClient {
    type PagePayload = GnomeSnapshotPage;
    type Error = GnomeBridgeError;

    fn epoch(&self) -> u64 {
        lock_client(&self.client).epoch()
    }

    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut client = lock_client(&self.client);
        let raw_events = client.drain_slots();
        Ok(self.translate_events(raw_events, &client))
    }

    /// The socket state `pump_link` leaves: a terminal read error disconnects.
    fn link_up(&self) -> bool {
        lock_client(&self.client).is_connected()
    }

    fn fetch_snapshot_page(
        &mut self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<Self::PagePayload>, Self::Error> {
        self.outputs_fresh.store(false, Ordering::Release);
        lock_client(&self.client)
            .fetch_snapshot_page(epoch, page_index)
            .map_err(GnomeBridgeError::Snapshot)
    }

    fn assemble_snapshot(
        &self,
        _epoch: SessionEpoch,
        pages: Vec<Self::PagePayload>,
    ) -> Result<Snapshot, Self::Error> {
        let mut client = lock_client(&self.client);
        let snapshot = client
            .assemble_snapshot(pages)
            .map_err(GnomeBridgeError::Snapshot)?;
        self.outputs_fresh.store(true, Ordering::Release);
        Ok(snapshot)
    }

    fn inspect_windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        inspect_windows_with(&self.client, request, rules)
    }

    fn inspect_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        inspect_environment_with(&self.client)
    }
}

impl BridgeMutationTransport for GnomeBridgeClient {
    fn send_command(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, GnomeBridgeError> {
        lock_client(&self.client)
            .send_command(epoch, operation_id, command)
            .map_err(GnomeBridgeError::Mutation)
    }

    fn next_signal(&mut self, until: Instant) -> Option<BridgeSignal> {
        lock_client(&self.client).next_bridge_signal(until)
    }

    fn denial_code(&self, reason: &str) -> DiagnosticCode {
        denial_code(reason)
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(GnomeTraceClock)
    }

    fn previous_frame(&self, window: WindowId) -> Option<Rect> {
        lock_client(&self.client).gate.frame(window.raw())
    }

    fn record_frame(&mut self, window: WindowId, frame: Rect) {
        lock_client(&self.client)
            .gate
            .set_frame(window.raw(), frame);
    }
}
