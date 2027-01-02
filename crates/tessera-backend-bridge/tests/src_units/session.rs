// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::VecDeque;
use std::sync::Mutex;
use tessera_backend::IpcFault;
use tessera_backend::{
    BackendError, BackendEvent, EnvironmentDebugInfo, InspectionFacet, InspectionRequest,
    InspectionScope, OperationId, OperationResult, Snapshot, TitleVisibility, WindowDebugInfo,
};
use tessera_backend_bridge::{BridgeSessionCore, CompositorBridgeClient, Page};
use tessera_core::WindowRuleSet;

use tessera_backend::WindowState;
use tessera_backend::{MonitorDebugInfo, OutputId, SessionInvalidation, WindowId, WindowInfo};
use tessera_backend_bridge::MAX_WINDOWS_PER_PAGE;
use tessera_core::geometry::Rect;
use tessera_core::observed::{Observed, Unobserved, WindowMembership};
use tessera_core::{SessionEpoch, WorkspaceId};

struct FakeBridgeClient {
    epoch: u64,
    events: VecDeque<Vec<BackendEvent>>,
    pages: Vec<Page<Vec<WindowInfo>>>,
    snapshot_reads: usize,
    mutations: Vec<(u64, OperationId)>,
    inspect_windows: Vec<WindowDebugInfo>,
    last_inspect_request: Mutex<Option<InspectionRequest>>,
    link_up: bool,
}

impl FakeBridgeClient {
    fn new(epoch: u64) -> Self {
        Self {
            epoch,
            events: VecDeque::new(),
            pages: Vec::new(),
            snapshot_reads: 0,
            mutations: Vec::new(),
            inspect_windows: Vec::new(),
            last_inspect_request: Mutex::new(None),
            link_up: true,
        }
    }
}

fn sample_window(id: u64) -> WindowInfo {
    let rect = Rect::new(0, 0, 800, 600).unwrap();
    WindowInfo {
        window: WindowId::new(id),
        frame: rect,
        client: rect,
        extents: None,
        state: tessera_backend_test_support::ordinary(),
        membership: WindowMembership::One(WorkspaceId::new(0)),
        output: Some(OutputId::new(1)),
    }
}

impl CompositorBridgeClient for FakeBridgeClient {
    type PagePayload = Vec<WindowInfo>;
    type Error = IpcFault;

    fn epoch(&self) -> u64 {
        self.epoch
    }

    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(self.events.pop_front().unwrap_or_default())
    }

    fn link_up(&self) -> bool {
        self.link_up
    }

    fn fetch_snapshot_page(
        &mut self,
        _epoch: u64,
        page_index: usize,
    ) -> Result<Page<Self::PagePayload>, Self::Error> {
        if page_index == 0 {
            self.snapshot_reads += 1;
        }
        self.pages
            .get(page_index)
            .cloned()
            .ok_or(IpcFault::Disconnected)
    }

    fn assemble_snapshot(
        &self,
        _epoch: SessionEpoch,
        pages: Vec<Self::PagePayload>,
    ) -> Result<Snapshot, Self::Error> {
        let screen = Rect::new(0, 0, 1920, 1080).unwrap();
        Ok(Snapshot {
            screen,
            active_window: None,
            windows: pages.into_iter().flatten().collect(),
            workspace: WorkspaceId::new(0),
            workspaces: vec![WorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec!["1".to_owned()],
            workspace_keys: Vec::new(),
            outputs: Vec::new(),
        })
    }

    fn inspect_windows(
        &self,
        request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        *self
            .last_inspect_request
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(request);
        Ok(self.inspect_windows.clone())
    }

    fn inspect_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Ok(EnvironmentDebugInfo {
            window_manager: Some("fake-wayland".to_owned()),
            current_desktop: Some(0),
            desktop_count: 1,
            desktop_names: vec!["1".to_owned()],
            active_window: None,
            details: Vec::new(),
            monitors: vec![MonitorDebugInfo {
                name: "DP-1".to_owned(),
                primary: true,
                frame: Rect::new(0, 0, 1920, 1080).unwrap(),
            }],
        })
    }
}

impl tessera_backend_bridge::BridgeMutationTransport for FakeBridgeClient {
    fn send_command(
        &mut self,
        _: u64,
        _: OperationId,
        _: tessera_backend_bridge::BridgeCommand,
    ) -> Result<Result<tessera_backend_bridge::OperationReply, tessera_backend::Unanswered>, IpcFault>
    {
        Ok(Err(tessera_backend::Unanswered::Unavailable))
    }

    fn next_signal(
        &mut self,
        _: std::time::Instant,
    ) -> Option<tessera_backend_bridge::BridgeSignal> {
        None
    }
    fn denial_code(&self, _: &str) -> tessera_backend::operation::DiagnosticCode {
        tessera_backend::operation::DiagnosticCode::RequestFailed
    }
    fn clock(&self) -> std::sync::Arc<dyn tessera_backend::operation::Clock> {
        std::sync::Arc::new(tessera_backend::operation::SystemClock)
    }
    fn previous_frame(&self, _: WindowId) -> Option<Rect> {
        None
    }
    fn record_frame(&mut self, _: WindowId, _: Rect) {}
}

#[test]
fn epoch_maps_zero_to_initial_and_preserves_nonzero() {
    let zero = BridgeSessionCore::new(FakeBridgeClient::new(0));
    assert_eq!(zero.epoch(), SessionEpoch::initial());

    let nonzero = BridgeSessionCore::new(FakeBridgeClient::new(7));
    assert_eq!(nonzero.epoch(), SessionEpoch::from_raw(7).unwrap());
}

#[test]
fn read_snapshot_assembles_multiple_pages_and_rejects_oversized_page() {
    let mut client = FakeBridgeClient::new(3);
    client.pages = vec![
        Page {
            epoch: 3,
            page_index: 0,
            total_pages: 2,
            window_count: 1,
            payload: vec![sample_window(1)],
        },
        Page {
            epoch: 3,
            page_index: 1,
            total_pages: 2,
            window_count: 1,
            payload: vec![sample_window(2)],
        },
    ];
    let core = BridgeSessionCore::new(client);
    let snapshot = core.read_snapshot().expect("two-page snapshot");
    assert_eq!(snapshot.windows.len(), 2);

    core.with_client(|c| {
        c.pages = vec![Page {
            epoch: 3,
            page_index: 0,
            total_pages: 1,
            window_count: MAX_WINDOWS_PER_PAGE + 1,
            payload: Vec::new(),
        }];
    });
    let err = core.read_snapshot().expect_err("oversized page rejected");
    assert_eq!(
        err,
        BackendError::from(IpcFault::PageTooLarge {
            count: MAX_WINDOWS_PER_PAGE + 1,
            limit: MAX_WINDOWS_PER_PAGE,
        })
    );
}

#[test]
fn tick_reuses_snapshot_cache_and_resync_gates_mutations() {
    let mut client = FakeBridgeClient::new(1);
    client.pages = vec![Page {
        epoch: 1,
        page_index: 0,
        total_pages: 1,
        window_count: 1,
        payload: vec![sample_window(10)],
    }];
    client.events.push_back(Vec::new());
    client
        .events
        .push_back(vec![BackendEvent::PointerEntered(WindowId::new(10))]);
    client
        .events
        .push_back(vec![BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::from_raw(1).unwrap(),
            reason: SessionInvalidation::IntegrationLost,
        }]);
    client.events.push_back(Vec::new());

    let core = BridgeSessionCore::new(client);

    // First tick reads snapshot.
    let tick1 = core.tick().expect("tick 1");
    assert!(tick1.snapshot.is_some());
    assert_eq!(core.with_client(|c| c.snapshot_reads), 1);

    // Second tick has only transient event -> reuses cache.
    let tick2 = core.tick().expect("tick 2");
    assert!(tick2.snapshot.is_some());
    assert_eq!(core.with_client(|c| c.snapshot_reads), 1);

    // Mutation succeeds and invalidates cache.
    let op = core
        .submit_mutation(|c, epoch, id| {
            c.mutations.push((epoch, id));
            Ok(OperationResult::Applied {
                observed: (),
                at: std::time::Instant::now(),
            })
        })
        .expect("mutation allowed");
    assert!(matches!(op, OperationResult::Applied { .. }));

    // Third tick delivers SessionInvalidated -> invalidates cache and reads fresh snapshot,
    // marking resync due.
    let _tick3 = core.tick().expect("tick 3");
    assert_eq!(core.with_client(|c| c.snapshot_reads), 2);

    // Fourth tick emits SnapshotReady at the head of drained events.
    let tick4 = core.tick().expect("tick 4");
    assert!(matches!(
        tick4.events.first(),
        Some(BackendEvent::SnapshotReady { .. })
    ));
}

#[test]
fn inspection_facet_delegates_windows_apps_and_environment() {
    let mut client = FakeBridgeClient::new(1);
    client.inspect_windows = vec![WindowDebugInfo {
        id: 42,
        title: "Editor".to_owned(),
        app_name: "org.example.Editor".to_owned(),
        application_instance: "editor".to_owned(),
        frame: Rect::new(0, 0, 800, 600).unwrap(),
        frame_extents: None,
        is_managed: true,
        unmanaged_reason: None,
        placement: tessera_core::rules::WindowPlacementClass::Tiled,
        fullscreen: tessera_core::observed::Observed::Unknown(
            tessera_core::observed::Unobserved::Unread,
        ),
        pid: Some(123),
    }];
    let core = BridgeSessionCore::new(client);
    let rules = WindowRuleSet::default();

    let windows = core
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("windows");
    assert_eq!(windows.len(), 1);

    let apps = core.apps(InspectionScope::All, &rules).expect("apps");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].window_count, 1);
    let recorded = core.with_client(|c| {
        *c.last_inspect_request
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    });
    assert_eq!(
        recorded,
        Some(InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Redacted,
        })
    );

    let env = core.environment().expect("environment");
    assert_eq!(env.window_manager.as_deref(), Some("fake-wayland"));
}

fn integration_lost() -> BackendEvent {
    BackendEvent::SessionInvalidated {
        epoch: SessionEpoch::from_raw(1).unwrap(),
        reason: SessionInvalidation::IntegrationLost,
    }
}

#[test]
fn the_event_drain_announces_a_lost_link_once_per_loss() {
    let core = BridgeSessionCore::new(FakeBridgeClient::new(1));
    assert_eq!(core.drain_events().expect("link up"), Vec::new());

    core.with_client(|client| client.link_up = false);
    assert_eq!(
        core.drain_events().expect("first drain of the loss"),
        vec![integration_lost()]
    );
    assert_eq!(
        core.drain_events().expect("second drain of the loss"),
        Vec::new()
    );
    assert_eq!(
        core.announce_link_loss(SessionEpoch::from_raw(1).unwrap()),
        Vec::new(),
        "a redialing tick does not announce the loss the drain announced"
    );

    core.with_client(|client| client.link_up = true);
    assert_eq!(core.drain_events().expect("link back"), Vec::new());
    core.with_client(|client| client.link_up = false);
    assert_eq!(
        core.drain_events().expect("the next loss"),
        vec![integration_lost()]
    );
}

#[test]
fn a_new_peer_epoch_is_announced_as_a_restart_before_its_events() {
    let core = BridgeSessionCore::new(FakeBridgeClient::new(1));
    assert_eq!(core.drain_events().expect("first epoch"), Vec::new());

    let appeared = BackendEvent::WindowAppeared(WindowId::new(7));
    core.with_client(|client| {
        client.epoch = 2;
        client.events.push_back(vec![appeared]);
    });
    assert_eq!(
        core.drain_events().expect("the restarted session"),
        vec![
            BackendEvent::SessionInvalidated {
                epoch: SessionEpoch::from_raw(2).unwrap(),
                reason: SessionInvalidation::SessionRestarted,
            },
            appeared,
        ]
    );
    assert_eq!(core.drain_events().expect("same epoch"), Vec::new());
}

#[test]
fn the_epoch_after_an_announced_loss_is_not_a_restart() {
    let core = BridgeSessionCore::new(FakeBridgeClient::new(1));
    assert_eq!(core.drain_events().expect("first epoch"), Vec::new());
    core.with_client(|client| client.link_up = false);
    assert_eq!(
        core.drain_events().expect("the loss"),
        vec![integration_lost()]
    );

    core.with_client(|client| {
        client.link_up = true;
        client.epoch = 2;
    });
    assert_eq!(core.drain_events().expect("the reconnect"), Vec::new());
}

#[test]
fn a_loss_the_tick_announced_is_not_announced_again_by_the_drain() {
    let core = BridgeSessionCore::new(FakeBridgeClient::new(1));
    core.with_client(|client| client.link_up = false);
    assert_eq!(
        core.announce_link_loss(SessionEpoch::from_raw(1).unwrap()),
        vec![integration_lost()]
    );
    assert_eq!(core.drain_events().expect("drain"), Vec::new());

    core.link_restored();
    assert_eq!(
        core.drain_events().expect("a loss after a redial"),
        vec![integration_lost()]
    );
}

#[test]
fn a_state_event_is_judged_off_space_on_the_last_snapshot_and_the_active_workspace() {
    let mut client = FakeBridgeClient::new(1);
    let mut elsewhere = sample_window(2);
    elsewhere.membership = WindowMembership::One(WorkspaceId::new(1));
    client.pages = vec![Page {
        epoch: 1,
        page_index: 0,
        total_pages: 1,
        window_count: 2,
        payload: vec![sample_window(1), elsewhere],
    }];
    let core = BridgeSessionCore::new(client);
    core.read_snapshot().expect("snapshot");

    let unjudged = WindowState {
        off_space: Observed::Unknown(Unobserved::Unread),
        ..tessera_backend_test_support::ordinary()
    };
    let changed = |id| BackendEvent::WindowStateChanged {
        window: WindowId::new(id),
        state: unjudged,
    };
    core.with_client(|client| {
        client.events.push_back(vec![
            changed(1),
            changed(2),
            BackendEvent::WorkspaceChanged(WorkspaceId::new(1)),
            changed(1),
            changed(2),
            changed(9),
        ]);
    });
    let judged: Vec<Observed<bool>> = core
        .drain_events()
        .expect("events")
        .into_iter()
        .filter_map(|event| match event {
            BackendEvent::WindowStateChanged { state, .. } => Some(state.off_space),
            _ => None,
        })
        .collect();
    assert_eq!(
        judged,
        vec![
            Observed::Known(false),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(false),
            // A window the snapshot did not list keeps what its event said.
            Observed::Unknown(Unobserved::Unread),
        ]
    );
}
