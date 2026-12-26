// SPDX-License-Identifier: GPL-3.0-or-later
//! The driver's snapshot cache and output listing.

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, mpsc};

use tessera_backend::facets::OutputId;
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::{BackendEvent, SessionDriver};
use tessera_core::layout::WindowId;

use crate::support::scripted_peer::ScriptedPeer;
use crate::{contract_output, window_dto};
use tessera_backend_gnome::doubles::dto::rect as r;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeEvent, GnomeOutputDto, GnomeResponse, GnomeSnapshotPage, GnomeWindowDto,
    Observation, OperationReply,
};
use tessera_backend_gnome::session::GnomeSessionDriver;
use tessera_backend_gnome::transport::{read_frame, write_frame};

#[test]
fn output_geometry_reads_cached_outputs_from_snapshot_before_fetching() {
    let (hold, held) = mpsc::channel::<()>();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let req = read_frame(peer).expect("the page request");
        let GnomeCommand::RequestSnapshotPage { epoch, .. } = GnomeCommand::from_frame(&req)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a page request expected");
        };
        let page = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![window_dto(7)],
            outputs: vec![GnomeOutputDto {
                spans_workspaces: true,
                ..contract_output()
            }],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(peer, &serde_json::to_vec(&page).unwrap()).unwrap();
        let _ = held.recv();
    });

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    let snap = driver.snapshot().expect("snapshot succeeds");
    assert_eq!(snap.windows.len(), 1);

    let output_id = OutputId::from_stable_key("DP-1");
    let outputs = driver
        .output_enumeration()
        .expect("facet")
        .outputs()
        .expect("outputs");
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].output, output_id);

    let geom = driver.output_geometry().expect("facet");
    let work_area = geom.work_area(output_id).expect("work area");
    assert_eq!(work_area, r(0, 0, 1920, 1080));

    let scale = geom.scale(output_id).expect("scale");
    assert_eq!(scale.numerator(), 1);
    assert!(geom.spans_workspaces(output_id));
    assert!(!geom.spans_workspaces(OutputId::from_stable_key("DP-2")));

    drop(hold);
    server.join().unwrap();
}

/// An extension of an earlier release sends no such fact: its outputs keep their workspaces.
#[test]
fn an_output_without_the_workspace_fact_keeps_its_workspaces() {
    let mut output = serde_json::to_value(contract_output()).unwrap();
    output.as_object_mut().unwrap().remove("spans_workspaces");
    let output: GnomeOutputDto = serde_json::from_value(output).unwrap();
    assert!(!output.spans_workspaces);
}

#[test]
fn drained_output_change_forces_output_queries_to_fetch_a_new_snapshot_page() {
    let (hold, held) = mpsc::channel::<()>();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        for reply_connector in ["DP-1", "HDMI-1"] {
            let req = read_frame(peer).expect("snapshot page request");
            let GnomeCommand::RequestSnapshotPage {
                epoch,
                page_index: 0,
                ..
            } = GnomeCommand::from_frame(&req)
                .map(|(command, _)| command)
                .unwrap()
            else {
                panic!("page 0 request expected");
            };
            let mut output = contract_output();
            output.connector = reply_connector.into();
            let page = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                epoch,
                page_index: 0,
                total_pages: 1,
                windows: vec![],
                outputs: vec![output],
                active_workspace: 1,
                workspaces_count: 1,
                workspace_keys: Vec::new(),
                focused_window: None,
            });
            write_frame(peer, &serde_json::to_vec(&page).unwrap()).unwrap();
        }
        let _ = held.recv();
    });

    let client_shared = Arc::new(Mutex::new(client));
    let driver = GnomeSessionDriver::new(Arc::clone(&client_shared));
    // Prime the output cache: `outputs_fresh` starts false, so without this the first
    // query would refetch and the `OutputsChanged` invalidation would prove nothing.
    driver
        .snapshot()
        .expect("a snapshot primes the output cache");
    let stale_output = OutputId::from_stable_key("DP-1");
    let fresh_output = OutputId::from_stable_key("HDMI-1");
    assert_eq!(
        driver.output_geometry().unwrap().work_area(stale_output),
        Ok(r(0, 0, 1920, 1080))
    );
    assert!(matches!(
        driver.events(),
        Ok(events) if events.is_empty()
    ));
    client_shared.lock().unwrap().wake();
    let epoch = client_shared.lock().unwrap().epoch();
    client_shared
        .lock()
        .unwrap()
        .ingest_event(GnomeEvent::OutputsChanged { seq: 1, epoch })
        .unwrap();
    assert_eq!(
        driver.events().unwrap(),
        vec![tessera_backend::registry::BackendEvent::OutputsChanged]
    );
    assert_eq!(
        driver.output_geometry().unwrap().work_area(fresh_output),
        Ok(r(0, 0, 1920, 1080))
    );

    drop(hold);
    server.join().unwrap();
}

#[test]
fn driver_tick_uses_snapshot_cache_and_mutation_clears_it() {
    let (hold, held) = mpsc::channel::<()>();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let req = read_frame(peer).expect("first page request");
        let GnomeCommand::RequestSnapshotPage { epoch, .. } = GnomeCommand::from_frame(&req)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a page request expected");
        };
        let page = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![window_dto(42)],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(peer, &serde_json::to_vec(&page).unwrap()).unwrap();

        let focus_req = read_frame(peer).expect("focus command");
        let GnomeCommand::FocusWindow { .. } = GnomeCommand::from_frame(&focus_req)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("focus command expected");
        };
        let focus_resp = GnomeResponse::OperationOutcome(OperationReply::AppliedState {
            operation_id: 1,
            observed: Observation::Focus {
                window_id: Some(42),
            },
            unchanged: false,
        });
        write_frame(peer, &serde_json::to_vec(&focus_resp).unwrap()).unwrap();

        let req2 = read_frame(peer).expect("second page request after cache clear");
        let GnomeCommand::RequestSnapshotPage { epoch: epoch2, .. } =
            GnomeCommand::from_frame(&req2)
                .map(|(command, _)| command)
                .unwrap()
        else {
            panic!("second page request expected");
        };
        let page2 = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch: epoch2,
            page_index: 0,
            total_pages: 1,
            windows: vec![window_dto(42), window_dto(99)],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: Some(42),
        });
        write_frame(peer, &serde_json::to_vec(&page2).unwrap()).unwrap();

        let _ = held.recv();
    });

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    let tick1 = driver.tick().expect("tick 1 succeeds");
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let res = driver
        .window_focus_request()
        .expect("focus facet")
        .focus(WindowId::new(42))
        .expect("focus succeeds");
    assert!(matches!(res, OperationResult::Applied { .. }));

    let tick2 = driver.tick().expect("tick 2 succeeds");
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);

    drop(hold);
    server.join().unwrap();
}

fn cache_probe_page(epoch: u64, windows: Vec<GnomeWindowDto>) -> Vec<u8> {
    serde_json::to_vec(&GnomeResponse::SnapshotPage(GnomeSnapshotPage {
        epoch,
        page_index: 0,
        total_pages: 1,
        windows,
        outputs: vec![contract_output()],
        active_workspace: 1,
        workspaces_count: 1,
        workspace_keys: Vec::new(),
        focused_window: None,
    }))
    .unwrap()
}

/// Answers page requests until the driver drops the connection, counting them. The events built
/// by `first_events` are written ahead of the first page, the only moment the client queues events.
fn count_page_requests(
    peer: &mut UnixStream,
    first_events: impl FnOnce(u64) -> Vec<GnomeEvent>,
    pages: &[Vec<GnomeWindowDto>],
    requests: &std::sync::atomic::AtomicUsize,
) {
    let mut pages = pages.iter();
    let mut first_events = Some(first_events);
    while let Ok(frame) = read_frame(peer) {
        let GnomeCommand::RequestSnapshotPage { epoch, .. } = GnomeCommand::from_frame(&frame)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a page request expected");
        };
        requests.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some(build) = first_events.take() {
            for event in build(epoch) {
                write_frame(peer, &serde_json::to_vec(&event).unwrap()).unwrap();
            }
        }
        let windows = pages
            .next()
            .expect("a scripted page for this request")
            .clone();
        write_frame(peer, &cache_probe_page(epoch, windows)).unwrap();
    }
}

/// A tick whose only event is the transient `ShortcutTriggered` serves the cached
/// snapshot; the peer sees one page request for two ticks.
#[test]
fn driver_tick_with_only_a_shortcut_event_reuses_the_cached_snapshot() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tessera_backend::facets::{
        GlobalHotkeyRegister, KeyBinding, KeyChord, Modifiers, ShortcutAction,
    };

    let requests = Arc::new(AtomicUsize::new(0));
    let served = Arc::clone(&requests);
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let frame = read_frame(peer).expect("register command");
        let GnomeCommand::RegisterHotkeys {
            epoch,
            operation_id,
            hotkeys,
        } = GnomeCommand::from_frame(&frame)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a hotkey registration expected");
        };
        let hotkey_id = hotkeys[0].id;
        let registered = GnomeResponse::HotkeysRegistered(
            tessera_backend_gnome::hotkeys::GnomeHotkeysRegistered {
                epoch,
                operation_id,
                registered: vec![hotkey_id],
                collisions: Vec::new(),
            },
        );
        write_frame(peer, &serde_json::to_vec(&registered).unwrap()).unwrap();
        count_page_requests(
            peer,
            |epoch| {
                vec![GnomeEvent::HotkeyTriggered {
                    seq: 1,
                    epoch,
                    hotkey_id,
                }]
            },
            &[vec![window_dto(42)]],
            &served,
        );
    });

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    let binding = KeyBinding {
        chord: KeyChord {
            key: "j".to_owned(),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::FocusMain,
    };
    let registered = driver.register(&[binding]).expect("registration answered");
    assert!(
        matches!(registered, OperationResult::Applied { .. }),
        "{registered:?}"
    );

    let tick1 = driver.tick().expect("tick 1 reads the snapshot");
    assert!(tick1.events.is_empty());
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let tick2 = driver.tick().expect("tick 2 serves the cache");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain)]
    );
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 1);

    drop(driver);
    server.join().unwrap();
    assert_eq!(requests.load(Ordering::SeqCst), 1);
}

/// A due conciliator deadline asks for a fresh tick: the shortcut-only batch then reads the
/// inventory again, so the peer sees two page requests.
#[test]
fn a_due_conciliator_deadline_bypasses_the_cached_snapshot() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tessera_backend::facets::{
        GlobalHotkeyRegister, KeyBinding, KeyChord, Modifiers, ShortcutAction,
    };

    let requests = Arc::new(AtomicUsize::new(0));
    let served = Arc::clone(&requests);
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let frame = read_frame(peer).expect("register command");
        let GnomeCommand::RegisterHotkeys {
            epoch,
            operation_id,
            hotkeys,
        } = GnomeCommand::from_frame(&frame)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a hotkey registration expected");
        };
        let hotkey_id = hotkeys[0].id;
        let registered = GnomeResponse::HotkeysRegistered(
            tessera_backend_gnome::hotkeys::GnomeHotkeysRegistered {
                epoch,
                operation_id,
                registered: vec![hotkey_id],
                collisions: Vec::new(),
            },
        );
        write_frame(peer, &serde_json::to_vec(&registered).unwrap()).unwrap();
        count_page_requests(
            peer,
            |epoch| {
                vec![GnomeEvent::HotkeyTriggered {
                    seq: 1,
                    epoch,
                    hotkey_id,
                }]
            },
            &[vec![window_dto(42)], vec![window_dto(42), window_dto(99)]],
            &served,
        );
    });

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    let binding = KeyBinding {
        chord: KeyChord {
            key: "j".to_owned(),
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::FocusMain,
    };
    let registered = driver.register(&[binding]).expect("registration answered");
    assert!(
        matches!(registered, OperationResult::Applied { .. }),
        "{registered:?}"
    );

    let tick1 = driver.tick().expect("tick 1 reads the snapshot");
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let tick2 = driver.tick_fresh().expect("tick 2 reads again");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain)]
    );
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);

    drop(driver);
    server.join().unwrap();
    assert_eq!(requests.load(Ordering::SeqCst), 2);
}

/// Converse: an inventory-changing event rereads the snapshot, so the peer sees two page
/// requests for two ticks.
#[test]
fn driver_tick_with_an_inventory_event_rereads_the_snapshot() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let requests = Arc::new(AtomicUsize::new(0));
    let served = Arc::clone(&requests);
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        count_page_requests(
            peer,
            |epoch| {
                vec![GnomeEvent::WindowAppeared {
                    seq: 1,
                    epoch,
                    window_id: 99,
                }]
            },
            &[vec![window_dto(42)], vec![window_dto(42), window_dto(99)]],
            &served,
        );
    });

    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    let tick1 = driver.tick().expect("tick 1 reads the snapshot");
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let tick2 = driver.tick().expect("tick 2 rereads");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::WindowAppeared(WindowId::new(99))]
    );
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);

    drop(driver);
    server.join().unwrap();
    assert_eq!(requests.load(Ordering::SeqCst), 2);
}

/// A move the Shell reports as begun holds the window until it reports the end, and the end is a
/// drop at the pointer.
#[test]
fn gnome_holds_a_window_under_pointer_drag() {
    drag(false);
}

#[test]
fn sequence_gap_releases_the_held_window() {
    drag(true);
}

fn drag(gap: bool) {
    use std::collections::HashSet;
    use tessera_backend::DropTarget;
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let events = [
            |epoch| GnomeEvent::WindowDragBegan {
                seq: 1,
                epoch,
                window_id: 7,
                frame: tessera_backend_bridge::WireRect::new(10, 20, 300, 200),
            },
            |epoch| GnomeEvent::WindowFrameChanged {
                seq: 2,
                epoch,
                window_id: 7,
                frame: tessera_backend_bridge::WireRect::new(30, 40, 300, 200),
            },
            |epoch| GnomeEvent::WindowDragEnded {
                seq: 3,
                epoch,
                window_id: 7,
                x: 50,
                y: 60,
            },
        ];
        for build in events {
            let frame = read_frame(peer).expect("page request");
            let GnomeCommand::RequestSnapshotPage { epoch, .. } = GnomeCommand::from_frame(&frame)
                .map(|(command, _)| command)
                .unwrap()
            else {
                panic!("a page request expected");
            };
            let mut event = build(epoch);
            if gap && let GnomeEvent::WindowDragEnded { seq, .. } = &mut event {
                *seq += 1;
            }
            write_frame(peer, &serde_json::to_vec(&event).unwrap()).unwrap();
            write_frame(peer, &cache_probe_page(epoch, vec![window_dto(7)])).unwrap();
        }
        // Stay connected until the driver hangs up: a dropped link is an event of its own.
        let _ = read_frame(peer);
    });
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(!driver.reports_mouse_resize());
    let id = WindowId::new(7);

    driver.snapshot().expect("first page");
    let began = driver.events().expect("events");
    assert!(matches!(
        began.as_slice(),
        [BackendEvent::WindowDragged { window, .. }] if *window == id
    ));
    assert_eq!(driver.held_windows(), HashSet::from([id]));

    driver.snapshot().expect("second page");
    let step = driver.events().expect("events");
    assert!(
        matches!(step.as_slice(), [BackendEvent::WindowDragged { window, .. }] if *window == id),
        "a step of a held window is no change to arrange: {step:?}"
    );

    driver.snapshot().expect("third page");
    let ended = driver.events().expect("events");
    if gap {
        assert!(matches!(
            ended.as_slice(),
            [BackendEvent::SessionInvalidated {
                reason: tessera_backend::SessionInvalidation::EventLoss,
                ..
            }]
        ));
    } else {
        assert_eq!(
            ended,
            vec![BackendEvent::WindowDropped {
                window: id,
                target: DropTarget::Position { x: 50, y: 60 },
            }]
        );
    }
    assert!(driver.held_windows().is_empty());

    drop(driver);
    server.join().unwrap();
}

#[test]
fn mouse_resize_tracks_frames_and_releases_on_event_loss() {
    let (client, server) = ScriptedPeer::answering(|ack| {
        let event = tessera_backend_bridge::POINTER_RESIZE_EVENT;
        assert!(!ack.supported_operations.iter().any(|name| name == event));
        ack.supported_operations.push(event.into());
    })
    .connect(|peer, epoch| {
        for (seq, event, width) in [
            (1, "window_resize_started", 300),
            (2, "window_frame_changed", 350),
            (3, "window_resize_finished", 400),
            (4, "window_resize_started", 400),
            (6, "window_resize_finished", 450),
        ] {
            read_frame(peer).unwrap();
            let wire = serde_json::json!({"event":event, "payload":{
                "seq":seq,"epoch":epoch,"window_id":7,
                "frame":{"x":10,"y":20,"width":width,"height":200}
            }});
            write_frame(peer, &serde_json::to_vec(&wire).unwrap()).unwrap();
            write_frame(peer, &cache_probe_page(epoch, vec![window_dto(7)])).unwrap();
        }
        let _ = read_frame(peer);
    });
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(driver.reports_mouse_resize());
    let window = WindowId::new(7);
    for (width, held) in [(300, true), (350, true), (400, false), (400, true)] {
        driver.snapshot().unwrap();
        assert_eq!(
            driver.events().unwrap(),
            vec![BackendEvent::WindowResizedByMouse {
                window,
                frame: r(10, 20, width, 200)
            }]
        );
        assert_eq!(driver.held_windows().contains(&window), held);
    }
    driver.snapshot().unwrap();
    assert!(matches!(
        driver.events().unwrap().as_slice(),
        [BackendEvent::SessionInvalidated { .. }]
    ));
    assert!(driver.held_windows().is_empty());
    drop(driver);
    server.join().unwrap();
}
