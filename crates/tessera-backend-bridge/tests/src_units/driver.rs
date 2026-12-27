// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::VecDeque;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::sync::Mutex;
use std::time::Instant;
use std::{collections::HashSet, sync::Arc};
use tessera_backend::IpcFault;
use tessera_backend::Unanswered;
use tessera_backend::operation::Clock;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendTick, OperationId, OperationResult,
    SessionDriver, Snapshot, WindowMetadata,
};
use tessera_backend::{DecorationFacet, WindowFocusRequest, WindowMinimize};
use tessera_backend_bridge::{
    BridgeCommand, BridgeMutationTransport, BridgeSessionCore, BridgeSessionDriver, BridgeSignal,
    CompositorBridgeClient, CompositorPlatform, OperationReply,
};
use tessera_core::{geometry::Rect, layout::WindowId};

use tessera_backend::facets::{
    ConflictDetection, DecorationRefusal, Decorations, HotkeyRegisterOutcome,
    HotkeyUnregisterOutcome, KeyBinding, OutputId, OutputInfo,
};
use tessera_backend::operation::DiagnosticCode;
use tessera_backend::{InspectionRequest, OperationSet, UnsupportedReason};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::{Point, RationalScale, Rotation};
use tessera_core::{SessionEpoch, WindowRuleSet, WorkspaceId};

use tessera_backend_bridge::Page;

/// What the fake peer answers and signals, and what it was sent.
#[derive(Default)]
pub(crate) struct Peer {
    pub(crate) clock: FakeClock,
    delay: std::time::Duration,
    pub epoch: u64,
    pub sent: Vec<(BridgeCommand, u64, OperationId)>,
    /// Replies in order; once none is left the peer answers `Unsupported`.
    pub replies: VecDeque<Result<OperationReply, Unanswered>>,
    pub signals: VecDeque<BridgeSignal>,
    pub events: Vec<BackendEvent>,
    pub already_ingested_events: Vec<BackendEvent>,
    pub disconnected: bool,
    /// The code every denial reason stands for.
    pub denial: Option<DiagnosticCode>,
    pub snapshot: Option<Snapshot>,
    pub metadata: Option<WindowMetadata>,
    pub watches_ended: usize,
}

pub(crate) type Shared = Arc<Mutex<Peer>>;

pub(crate) struct FakeClient {
    peer: Shared,
    frames: std::collections::HashMap<WindowId, Rect>,
}

impl CompositorBridgeClient for FakeClient {
    type PagePayload = ();
    type Error = IpcFault;

    fn epoch(&self) -> u64 {
        self.peer.lock().unwrap().epoch
    }

    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut events = vec![BackendEvent::OutputsChanged];
        events.extend(std::mem::take(&mut self.peer.lock().unwrap().events));
        for event in &events {
            if let BackendEvent::WindowFrameChanged { window, frame } = event {
                self.frames.insert(*window, *frame);
            }
        }
        events.extend(std::mem::take(
            &mut self.peer.lock().unwrap().already_ingested_events,
        ));
        Ok(events)
    }

    fn link_up(&self) -> bool {
        !self.peer.lock().unwrap().disconnected
    }

    fn fetch_snapshot_page(&mut self, epoch: u64, page_index: usize) -> Result<Page<()>, IpcFault> {
        Ok(Page {
            epoch,
            page_index,
            total_pages: 1,
            window_count: 0,
            payload: (),
        })
    }

    fn assemble_snapshot(&self, _: SessionEpoch, _: Vec<()>) -> Result<Snapshot, IpcFault> {
        self.peer
            .lock()
            .unwrap()
            .snapshot
            .clone()
            .ok_or(IpcFault::Disconnected)
    }

    fn inspect_windows(
        &self,
        _: InspectionRequest,
        _: &WindowRuleSet,
    ) -> Result<Vec<tessera_backend::WindowDebugInfo>, BackendError> {
        Ok(Vec::new())
    }

    fn inspect_environment(&self) -> Result<tessera_backend::EnvironmentDebugInfo, BackendError> {
        Err(BackendError::malformed("environment", "none".to_owned()))
    }
}

impl BridgeMutationTransport for FakeClient {
    fn send_command(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, IpcFault> {
        let mut peer = self.peer.lock().unwrap();
        peer.clock.advance(peer.delay);
        peer.sent.push((command, epoch, operation_id));
        let reply = peer
            .replies
            .pop_front()
            .unwrap_or(Ok(OperationReply::Unsupported {
                operation_id: operation_id.0,
                reason: "unsupported".to_owned(),
            }));
        if let (
            BridgeCommand::SetGeometry { window, .. },
            Ok(OperationReply::Applied {
                observed_frame: Some(frame),
                ..
            }),
        ) = (command, &reply)
            && let Some(frame) = frame.to_rect()
        {
            self.frames.insert(window, frame);
        }
        Ok(reply)
    }

    fn next_signal(&mut self, _until: Instant) -> Option<BridgeSignal> {
        self.peer.lock().unwrap().signals.pop_front()
    }

    fn end_watch(&mut self) {
        self.peer.lock().unwrap().watches_ended += 1;
    }

    fn denial_code(&self, _reason: &str) -> DiagnosticCode {
        self.peer
            .lock()
            .unwrap()
            .denial
            .unwrap_or(DiagnosticCode::RequestFailed)
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(self.peer.lock().unwrap().clock.clone())
    }

    fn previous_frame(&self, window: WindowId) -> Option<Rect> {
        self.frames.get(&window).copied()
    }

    fn record_frame(&mut self, window: WindowId, frame: Rect) {
        self.frames.insert(window, frame);
    }
}

pub(crate) struct FakePlatform {
    announced: OperationSet,
    peer: Shared,
    clock: FakeClock,
}

fn unsupported<T>() -> Result<T, BackendError> {
    Err(tessera_backend::unsupported_operation(
        BackendOperation::OutputGeometryRead,
        UnsupportedReason::NotImplemented,
    ))
}

impl CompositorPlatform for FakePlatform {
    type Client = FakeClient;

    fn bridge_client(&self) -> FakeClient {
        FakeClient {
            peer: Arc::clone(&self.peer),
            frames: std::collections::HashMap::new(),
        }
    }

    fn declares(&self, operation: BackendOperation) -> bool {
        self.announced.contains(operation)
    }

    fn clock(&self) -> &dyn Clock {
        &self.clock
    }

    fn work_area_source(&self) -> tessera_backend::facets::WorkAreaSource {
        tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        HashSet::new()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    fn tick(&self, core: &BridgeSessionCore<FakeClient>) -> Result<BackendTick, BackendError> {
        core.tick()
    }

    fn window_metadata(&self, _: WindowId) -> Option<WindowMetadata> {
        self.peer.lock().unwrap().metadata.clone()
    }

    fn outputs(&self, _: &BridgeSessionCore<FakeClient>) -> Result<Vec<OutputInfo>, BackendError> {
        unsupported()
    }

    fn work_area(&self, _: OutputId) -> Result<Rect, BackendError> {
        unsupported()
    }

    fn scale(&self, _: OutputId) -> Result<RationalScale, BackendError> {
        unsupported()
    }

    fn rotation(&self, _: OutputId) -> Result<Rotation, BackendError> {
        unsupported()
    }

    fn pointer(&self) -> Result<Point, BackendError> {
        unsupported()
    }

    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        unsupported()
    }

    fn active_workspace(&self) -> Result<WorkspaceId, BackendError> {
        unsupported()
    }

    fn conflict_detection(&self) -> ConflictDetection {
        ConflictDetection::None
    }

    fn register_hotkeys(
        &self,
        _: &BridgeSessionCore<FakeClient>,
        _: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        unsupported()
    }

    fn unregister_hotkeys(
        &self,
        _: &BridgeSessionCore<FakeClient>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        unsupported()
    }
}

/// A driver over a fake peer that announced `announced`.
pub(crate) fn open(announced: &[BackendOperation]) -> (BridgeSessionDriver<FakePlatform>, Shared) {
    let peer = Shared::default();
    peer.lock().unwrap().epoch = 7;
    let platform = FakePlatform {
        announced: OperationSet::from_slice(announced),
        peer: Arc::clone(&peer),
        clock: peer.lock().unwrap().clock.clone(),
    };
    (BridgeSessionDriver::new(platform), peer)
}

#[test]
fn a_facet_is_offered_only_when_the_peer_announced_its_operation() {
    let (bare, _) = open(&[]);
    assert!(bare.window_focus_request().is_none());
    assert!(bare.window_maximize().is_none());
    assert!(bare.decorations().is_none());
    assert!(bare.picker().is_none());

    let (full, _) = open(&[
        BackendOperation::WindowFocusRequest,
        BackendOperation::DecorationRead,
    ]);
    assert!(full.window_focus_request().is_some());
    assert!(full.window_maximize().is_none());
    // Reading and setting the border are one command: one of the two is not enough.
    assert!(full.decorations().is_none());
}

#[test]
fn a_mutation_is_sent_under_the_session_epoch_with_a_fresh_operation_id() {
    let (driver, peer) = open(&[]);
    let window = WindowId::new(1);
    driver.focus(window).unwrap();
    driver.minimize_window(window).unwrap();
    let peer = peer.lock().unwrap();
    let log = &peer.sent;
    assert_eq!(log.len(), 2);
    assert_eq!((log[0].0, log[0].1), (BridgeCommand::Focus { window }, 7));
    assert_eq!(
        (log[1].0, log[1].1),
        (BridgeCommand::Minimize { window }, 7)
    );
    assert_ne!(log[0].2, log[1].2);
}

#[test]
fn events_are_drained_through_the_resync_tracker() {
    let (driver, _) = open(&[]);
    let events = SessionDriver::events(&driver).unwrap();
    assert!(events.contains(&BackendEvent::OutputsChanged));
}

#[test]
fn a_denied_border_change_becomes_the_refusal_the_caller_acts_on() {
    let denied = |reason| {
        let (driver, peer) = open(&[]);
        let mut peer = peer.lock().unwrap();
        peer.denial = Some(reason);
        peer.replies = (0..2)
            .map(|_| {
                Ok(OperationReply::Denied {
                    operation_id: 0,
                    reason: "denied".to_owned(),
                })
            })
            .collect();
        drop(peer);
        driver
    };
    let driver = denied(DiagnosticCode::ClientSideDecoratedRefused);
    let refusal = driver
        .set_decorations(WindowId::new(1), Decorations::Hidden)
        .unwrap_err();
    assert!(matches!(
        refusal,
        BackendError::DecorationsRefused {
            reason: DecorationRefusal::ClientSide,
            ..
        }
    ));

    // A full-screen window keeps its border: the restore is asked again, never refused.
    let driver = denied(DiagnosticCode::WindowFullscreen);
    let restored = driver
        .set_decorations(WindowId::new(1), Decorations::Restored)
        .unwrap();
    assert!(!matches!(restored, OperationResult::Denied { .. }));
    assert!(matches!(
        driver.set_decorations(WindowId::new(1), Decorations::Hidden),
        Err(BackendError::DecorationsRefused {
            reason: DecorationRefusal::Fullscreen,
            ..
        })
    ));
}

#[test]
fn delayed_geometry_reply_keeps_the_pending_wire_operation() {
    let (driver, peer) = open(&[BackendOperation::WindowMove]);
    {
        let mut state = peer.lock().unwrap();
        state.delay = std::time::Duration::from_millis(2500);
        state.replies.push_back(Ok(OperationReply::Applied {
            operation_id: 0,
            observed_frame: None,
            signal_monotonic_us: None,
        }));
    }
    let result = driver
        .geometry_request()
        .unwrap()
        .request(WindowId::new(7), Rect::new(10, 20, 300, 200).unwrap())
        .unwrap();
    let state = peer.lock().unwrap();
    assert_eq!(state.sent.len(), 1);
    assert!(
        matches!(result, OperationResult::PendingConfirmation { operation_id, .. }
        if operation_id == state.sent[0].2),
        "{result:?}"
    );
}
