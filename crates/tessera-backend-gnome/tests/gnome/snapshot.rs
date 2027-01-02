// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot paging, wire-frame validity and the geometry reread.

use std::os::unix::net::UnixStream;
use std::thread;
use tessera_backend::IpcFault;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::facets::{GeometryOutcome, GeometryStatus, WindowMetadata};
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::BackendFactory;
use tessera_backend_bridge::WindowStateDto;
use tessera_backend_bridge::{MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE};
use tessera_backend_bridge::{WireParent, WireParentId, WireRect, WireScale};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::{ParentRelation, WindowMembership};

use crate::support::MockPeerVerifier;
use crate::support::scripted_peer::ScriptedPeer;
use crate::{contract_output, window_dto};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::rect as r;
use tessera_backend_gnome::doubles::peer::{ack_handshake, receive, send};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeEvent, GnomeOutputDto, GnomeResponse, GnomeSnapshotPage, GnomeWindowDto,
    OperationReply,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};

/// 5. Inventory pagination enforces 256 window limit and reassembles pages
#[test]
fn inventory_pagination_enforces_256_window_limit_and_reassembles_pages() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        // 1. Handshake
        let epoch = ack_handshake(&mut server_sock, None);

        // 2. Request Page 0
        let req_bytes = read_frame(&mut server_sock).expect("read page 0 request");
        let cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap();
        match cmd {
            GnomeCommand::RequestSnapshotPage { page_index: 0, .. } => {
                // Send 250 windows in page 0 (<= 256)
                let mut windows = Vec::new();
                for i in 0..250 {
                    windows.push(GnomeWindowDto {
                        id: i,
                        frame: WireRect::new(0, 0, 100, 100),
                        client_rect: None,
                        workspace: Some(1),
                        state: WindowStateDto::default(),
                        title: Some(format!("Window {i}")),
                        app_id: Some("test.app".into()),
                        parent: WireParent::None,
                        output: None,
                        pid: None,
                        min_size: None,
                        max_size: None,
                    });
                }
                let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                    epoch,
                    page_index: 0,
                    total_pages: 2,
                    windows,
                    outputs: vec![GnomeOutputDto {
                        connector: "DP-1".into(),
                        geometry: WireRect::new(0, 0, 1920, 1080),
                        work_area: WireRect::new(0, 0, 1920, 1080),
                        scale: WireScale(1.0),
                        primary: true,
                        spans_workspaces: false,
                        size_mm: None,
                    }],
                    active_workspace: 1,
                    workspaces_count: 2,
                    workspace_keys: vec!["a".into(), "b".into()],
                    focused_window: Some(0),
                });
                write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
            }
            other => panic!("expected page 0, got {other:?}"),
        }

        // 3. Request Page 1
        let req_bytes = read_frame(&mut server_sock).expect("read page 1 request");
        let cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap();
        match cmd {
            GnomeCommand::RequestSnapshotPage { page_index: 1, .. } => {
                // Send 50 windows in page 1
                let mut windows = Vec::new();
                for i in 250..300 {
                    windows.push(GnomeWindowDto {
                        id: i,
                        frame: WireRect::new(0, 0, 100, 100),
                        client_rect: None,
                        workspace: Some(1),
                        state: WindowStateDto::default(),
                        title: Some(format!("Window {i}")),
                        app_id: Some("test.app".into()),
                        parent: WireParent::None,
                        output: None,
                        pid: None,
                        min_size: None,
                        max_size: None,
                    });
                }
                let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                    epoch,
                    page_index: 1,
                    total_pages: 2,
                    windows,
                    outputs: vec![],
                    active_workspace: 1,
                    workspaces_count: 2,
                    workspace_keys: Vec::new(),
                    focused_window: Some(0),
                });
                write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
            }
            other => panic!("expected page 1, got {other:?}"),
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    client.connect(transport, &verifier, 1000).expect("connect");
    let snapshot = client.fetch_snapshot().expect("fetch paginated snapshot");

    assert_eq!(snapshot.windows.len(), 300);
    assert_eq!(snapshot.outputs.len(), 1);
    assert_eq!(snapshot.active_window, Some(WindowId::new(0)));
    assert_eq!(snapshot.workspaces.len(), 2);
    assert_eq!(snapshot.workspace_keys, ["a", "b"]);
    // The adapter words no workspace itself: the UI localizes the fallback.
    assert!(snapshot.workspace_names.is_empty());

    server_thread.join().unwrap();
}

/// 6. Page > 256 windows is rejected
#[test]
fn page_exceeding_256_windows_is_rejected() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);

        let req_bytes = read_frame(&mut server_sock).expect("read page 0 request");
        let _cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap();
        // Server sends 257 windows in one page!
        let mut windows = Vec::new();
        for i in 0..257 {
            windows.push(GnomeWindowDto {
                id: i,
                frame: WireRect::new(0, 0, 100, 100),
                client_rect: None,
                workspace: Some(1),
                state: WindowStateDto::default(),
                title: None,
                app_id: None,
                parent: WireParent::None,
                output: None,
                pid: None,
                min_size: None,
                max_size: None,
            });
        }
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows,
            outputs: vec![],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    client.connect(transport, &verifier, 1000).expect("connect");
    let err = client.fetch_snapshot().unwrap_err();
    match err {
        GnomeIpcError::Fault(IpcFault::PageTooLarge { count, limit }) => {
            assert_eq!(count, 257);
            assert_eq!(limit, MAX_WINDOWS_PER_PAGE);
        }
        other => panic!("expected PageTooLarge, got {other:?}"),
    }

    server_thread.join().unwrap();
}

/// A peer picks `total_pages`; announcing more than the bound fails the walk after page 0
/// instead of requesting a thousand pages one by one.
#[test]
fn a_snapshot_announcing_too_many_pages_is_rejected_after_the_first_page() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);

        read_frame(&mut server_sock).expect("read page 0 request");
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: MAX_SNAPSHOT_PAGES + 1,
            windows: vec![],
            outputs: vec![],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
        // A reader that kept walking would ask for page 1 here; the bound makes it hang up.
        assert!(
            read_frame(&mut server_sock).is_err(),
            "no second page may be requested"
        );
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    assert_eq!(
        client.fetch_snapshot().unwrap_err(),
        GnomeIpcError::Fault(IpcFault::TooManyPages {
            count: MAX_SNAPSHOT_PAGES + 1,
            limit: MAX_SNAPSHOT_PAGES
        })
    );
    drop(client);
    server_thread.join().unwrap();
}

/// A peer that serves one snapshot page of `windows` (when there are any) after the handshake,
/// then (optionally) answers one move with `observed_frame`. Returns the client side, connected.
fn scripted_peer(
    windows: Vec<GnomeWindowDto>,
    answer_move: Option<Option<WireRect>>,
) -> (GnomeIpcClient, thread::JoinHandle<()>) {
    ScriptedPeer::echoing().connect(move |peer, epoch| {
        if !windows.is_empty() {
            read_frame(peer).expect("read page request");
            send(
                peer,
                &GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                    epoch,
                    page_index: 0,
                    total_pages: 1,
                    windows,
                    outputs: vec![contract_output()],
                    active_workspace: 1,
                    workspaces_count: 1,
                    workspace_keys: Vec::new(),
                    focused_window: None,
                }),
            );
        }
        if let Some(observed_frame) = answer_move {
            let GnomeCommand::MoveResizeWindow { operation_id, .. } = receive(peer) else {
                panic!("move expected");
            };
            send(
                peer,
                &GnomeResponse::OperationOutcome(OperationReply::Applied {
                    operation_id,
                    observed_frame,
                    signal_monotonic_us: None,
                }),
            );
        }
    })
}

#[test]
fn gnome_page_with_the_wrong_page_index_is_rejected() {
    let (mut client, server_sock) = {
        let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
        let mut client = GnomeIpcClient::new();
        let server = thread::spawn(move || {
            let epoch = ack_handshake(&mut server_sock, None);
            read_frame(&mut server_sock).expect("read page request");
            let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                epoch,
                page_index: 1, // asked for page 0
                total_pages: 2,
                windows: vec![],
                outputs: vec![],
                active_workspace: 1,
                workspaces_count: 1,
                workspace_keys: Vec::new(),
                focused_window: None,
            });
            write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
        });
        let verifier = MockPeerVerifier { reported_uid: 1000 };
        client
            .connect(UnixTransport::new(client_sock), &verifier, 1000)
            .expect("connect");
        (client, server)
    };
    assert!(matches!(
        client.fetch_snapshot().unwrap_err(),
        GnomeIpcError::Fault(IpcFault::Serialization(m)) if m.contains("expected page 0, got page 1")
    ));
    server_sock.join().unwrap();
}

#[test]
fn gnome_applied_without_observed_frame_is_pending_confirmation() {
    let (mut client, server) = scripted_peer(vec![], Some(None));
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome");
    assert!(
        matches!(result, OperationResult::PendingConfirmation { .. }),
        "a reply with no frame is pending, neither applied nor failed: {result:?}"
    );
    server.join().unwrap();
}

#[test]
fn gnome_applied_with_the_exact_observed_frame_is_applied() {
    let (mut client, server) = scripted_peer(vec![], Some(Some(WireRect::new(0, 0, 100, 100))));
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome");
    let OperationResult::Applied { observed, .. } = result else {
        panic!("expected Applied, got {result:?}");
    };
    assert_eq!(observed.status, GeometryStatus::Applied);
    assert_eq!(observed.effective, r(0, 0, 100, 100));
    server.join().unwrap();
}

/// The reread frame, not the peer's word, decides `Applied`.
#[test]
fn gnome_applied_with_a_different_observed_frame_is_not_confirmed() {
    let (mut client, server) = scripted_peer(vec![], Some(Some(WireRect::new(5, 6, 90, 80))));
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome");
    assert_eq!(
        untimed(result),
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                WindowId::new(10),
                r(0, 0, 100, 100),
                r(5, 6, 90, 80),
                GeometryStatus::Clamped,
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
    server.join().unwrap();
}

/// The Shell had not committed the frame at the read: the daemon waits for the frame signal and dates it.
#[test]
fn gnome_frame_committed_after_the_read_is_applied_once_its_signal_arrives() {
    let (mut client, server) = ScriptedPeer::echoing().connect(|peer, epoch| {
        let GnomeCommand::MoveResizeWindow { operation_id, .. } = receive(peer) else {
            panic!("move expected");
        };
        send(
            peer,
            &GnomeResponse::OperationOutcome(OperationReply::Applied {
                operation_id,
                observed_frame: Some(WireRect::new(5, 6, 90, 80)),
                signal_monotonic_us: None,
            }),
        );
        let event = GnomeEvent::WindowFrameChanged {
            seq: 1,
            epoch,
            window_id: 10,
            frame: WireRect::new(0, 0, 100, 100),
        };
        write_frame(peer, &serde_json::to_vec(&event).unwrap()).unwrap();
    });
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome");
    let OperationResult::Applied { observed, .. } = result else {
        panic!("expected Applied, got {result:?}");
    };
    assert_eq!(observed.effective, r(0, 0, 100, 100));
    let (signalled, read) = (observed.signalled_at.unwrap(), observed.read_at.unwrap());
    assert!(
        signalled < read,
        "signal dated on receipt, before the re-read: {signalled:?} {read:?}"
    );
    server.join().unwrap();
}

#[test]
fn gnome_window_with_invalid_wire_frame_is_skipped_from_the_inventory() {
    let _log = invalid_frame_log();
    let mut bad = window_dto(11);
    bad.frame = WireRect::new(0, 0, 0, 0);
    let (mut client, server) = scripted_peer(vec![window_dto(10), bad], None);
    let snapshot = client.fetch_snapshot().expect("snapshot");
    let ids: Vec<_> = snapshot.windows.iter().map(|w| w.window).collect();
    assert_eq!(ids, vec![WindowId::new(10)]);
    server.join().unwrap();
}

/// Held by every test that makes the inventory skip a window with an invalid frame. tracing caches
/// per callsite whether a subscriber wants it, and while a single scoped subscriber exists a
/// callsite first reached on another thread caches "nobody does": a test running alongside the
/// capturing one would then silence the `debug!` the capture asserts on.
fn invalid_frame_log() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The events a test subscriber saw: `LEVEL message=... field=...`, one entry per event.
#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl tracing::Subscriber for Captured {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                self.0.push_str(&format!(" {}={value:?}", field.name()));
            }
        }
        let mut text = Text(event.metadata().level().to_string());
        event.record(&mut text);
        self.0.lock().unwrap().push(text.0);
    }
}

/// A window whose frame cannot build a `Rect` is skipped at `debug`, the level the X11 inventory
/// uses for a malformed window: a snapshot per tick must not flood the warn log.
#[test]
fn gnome_window_with_invalid_wire_frame_is_logged_at_debug() {
    let _log = invalid_frame_log();
    let mut bad = window_dto(11);
    bad.frame = WireRect::new(0, 0, 0, 0);
    let (mut client, server) = scripted_peer(vec![window_dto(10), bad], None);
    let captured = Captured::default();
    let guard = tracing::subscriber::set_default(captured.clone());
    // The callsite may already have been registered, as disabled, by a test without a subscriber.
    tracing::callsite::rebuild_interest_cache();
    client.fetch_snapshot().expect("snapshot");
    drop(guard);
    server.join().unwrap();
    let skipped: Vec<String> = captured
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.contains("invalid frame"))
        .cloned()
        .collect();
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(skipped[0].starts_with("DEBUG"), "{skipped:?}");
}

/// The extension's `app_id` and `title` reach the app as the window's classification (X11 and
/// Windows answer `window_metadata` too); a window the inventory skipped has none.
#[test]
fn gnome_window_metadata_is_the_snapshots_app_id_and_title() {
    let _log = invalid_frame_log();
    let mut bad = window_dto(11);
    bad.frame = WireRect::new(0, 0, 0, 0);
    let mut unnamed = window_dto(12);
    unnamed.title = None;
    unnamed.app_id = None;
    let (client, server) = scripted_peer(vec![window_dto(10), unnamed, bad], None);
    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("connected");

    driver.snapshot().expect("a snapshot");
    let named = WindowMetadata {
        title: "Window 10".to_owned(),
        instance: "test.app".to_owned(),
        class: "test.app".to_owned(),
        parent: ParentRelation::KnownNone,
        ..WindowMetadata::default()
    };
    assert_eq!(
        driver.window_metadata(WindowId::new(10), None),
        Ok(Some(named))
    );
    assert_eq!(
        driver.window_metadata(WindowId::new(12), None),
        Ok(Some(WindowMetadata {
            parent: ParentRelation::KnownNone,
            ..WindowMetadata::default()
        }))
    );
    assert_eq!(driver.window_metadata(WindowId::new(11), None), Ok(None));
    server.join().unwrap();
}

/// The client stamps `read_at` on a reread outcome; clear the stamps so tests compare the rest.
fn untimed(mut result: OperationResult<GeometryOutcome>) -> OperationResult<GeometryOutcome> {
    if let OperationResult::Partial {
        observed: Some(o), ..
    } = &mut result
    {
        assert!(o.read_at.is_some(), "reread outcome carries read_at");
        o.read_at = None;
        o.signalled_at = None;
    }
    result
}

fn rejected(window: u64, requested: Rect, effective: Rect) -> OperationResult<GeometryOutcome> {
    OperationResult::Partial {
        observed: Some(GeometryOutcome::new(
            WindowId::new(window),
            requested,
            effective,
            GeometryStatus::Rejected,
        )),
        detail: DiagnosticCode::IncompleteObservation,
    }
}

/// A reread equal to the snapshot frame means the move changed nothing.
#[test]
fn gnome_reread_equal_to_the_snapshot_frame_is_rejected() {
    let (mut client, server) = scripted_peer(
        vec![window_dto(10)],
        Some(Some(WireRect::new(0, 0, 100, 100))),
    );
    client.fetch_snapshot().expect("snapshot");
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(200, 200, 100, 100),
        )
    })
    .expect("outcome");
    assert_eq!(
        untimed(result),
        rejected(10, r(200, 200, 100, 100), r(0, 0, 100, 100))
    );
    server.join().unwrap();
}

/// The cache follows `WindowFrameChanged`, so a reread equal to the last pushed frame is rejected.
#[test]
fn gnome_reread_equal_to_the_last_pushed_frame_is_rejected() {
    let (mut client, server) = scripted_peer(vec![], Some(Some(WireRect::new(7, 7, 50, 50))));
    let epoch = client.epoch();
    client
        .ingest_event(GnomeEvent::WindowFrameChanged {
            seq: 1,
            epoch,
            window_id: 10,
            frame: WireRect::new(7, 7, 50, 50),
        })
        .expect("event");
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome");
    assert_eq!(
        untimed(result),
        rejected(10, r(0, 0, 100, 100), r(7, 7, 50, 50))
    );
    server.join().unwrap();
}

/// A window that moved since the snapshot is not "unchanged" against the stale snapshot frame.
#[test]
fn gnome_reread_differing_from_the_pushed_frame_is_clamped_not_rejected() {
    let (mut client, server) = scripted_peer(
        vec![window_dto(10)],
        Some(Some(WireRect::new(0, 0, 100, 100))),
    );
    client.fetch_snapshot().expect("snapshot");
    let epoch = client.epoch();
    client
        .ingest_event(GnomeEvent::WindowFrameChanged {
            seq: 1,
            epoch,
            window_id: 10,
            frame: WireRect::new(3, 3, 100, 100),
        })
        .expect("event");
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(200, 200, 100, 100),
        )
    })
    .expect("outcome");
    let OperationResult::Partial {
        observed: Some(o), ..
    } = result
    else {
        panic!("expected Partial, got {result:?}");
    };
    assert_eq!(o.status, GeometryStatus::Clamped);
    server.join().unwrap();
}

/// A sticky window is on every workspace (`All`); any other is on the one Mutter names (`One`).
/// Mutter has no window on several but not all workspaces, so the adapter never reports `Set`.
#[test]
fn a_sticky_window_is_a_member_of_every_workspace() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        read_frame(&mut server_sock).expect("read page 0 request");
        let sticky = GnomeWindowDto {
            state: WindowStateDto {
                sticky: Some(true),
                ..WindowStateDto::default()
            },
            ..window_dto(1)
        };
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![sticky, window_dto(2)],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 2,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let snapshot = client.fetch_snapshot().expect("a snapshot");
    server.join().unwrap();

    let membership = |id| {
        snapshot
            .window(WindowId::new(id))
            .unwrap()
            .membership
            .clone()
    };
    assert_eq!(membership(1), WindowMembership::All);
    assert_eq!(membership(2), WindowMembership::One(WorkspaceId::new(1)));
}

/// Each window's `parent` reaches its metadata as the extension sent it: a child on page 0 names
/// its parent listed on page 1, and a child whose parent no page lists still names it (never
/// "no parent"); a transient without a usable parent id stays one.
#[test]
fn a_child_keeps_its_parent_id_across_pages_and_without_its_parent() {
    let parent_id = |id: u64| WireParent::Id(WireParentId::try_from(id).expect("a positive id"));
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        let pages = [
            vec![
                GnomeWindowDto {
                    parent: parent_id(3),
                    ..window_dto(1)
                },
                GnomeWindowDto {
                    parent: parent_id(99),
                    ..window_dto(2)
                },
            ],
            vec![
                window_dto(3),
                GnomeWindowDto {
                    parent: WireParent::TransientWithoutIdentity,
                    ..window_dto(4)
                },
            ],
        ];
        for (page_index, windows) in pages.into_iter().enumerate() {
            read_frame(&mut server_sock).expect("read page request");
            let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                epoch,
                page_index,
                total_pages: 2,
                windows,
                outputs: if page_index == 0 {
                    vec![contract_output()]
                } else {
                    Vec::new()
                },
                active_workspace: 0,
                workspaces_count: 1,
                workspace_keys: Vec::new(),
                focused_window: None,
            });
            write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    client.fetch_snapshot().expect("a snapshot");
    server.join().unwrap();

    let parent = |id| {
        client
            .window_metadata(WindowId::new(id))
            .expect("listed window metadata")
            .parent
    };
    assert_eq!(
        [parent(1), parent(2), parent(3), parent(4)],
        [
            ParentRelation::Parent(WindowId::new(3)),
            ParentRelation::Parent(WindowId::new(99)),
            ParentRelation::KnownNone,
            ParentRelation::TransientWithoutIdentity,
        ]
    );
}
