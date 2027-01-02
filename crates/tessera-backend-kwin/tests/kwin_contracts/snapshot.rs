// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot paging, invalidation and cache contracts.

use crate::fake_script::{Daemon, QUICK, answer, page, rect, serve_on_bus, window};
use crate::{admitting_adapter, appeared, connector, outcome, resync};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tessera_backend::IpcFault;
use tessera_backend::SessionInvalidation;
use tessera_backend::facets::WindowMetadata;
use tessera_backend::operation::OperationId;
use tessera_backend::registry::BackendFactory;
use tessera_backend::registry::{BackendEvent, DropTarget};
use tessera_backend_bridge::WireRect;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_bridge::{MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE};
use tessera_backend_kwin::Timeouts;
use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::protocol::{
    KWinCommand, KWinEvent, KWinPush, KWinReply, KWinResponse, KWinWindowDto, OperationReply,
    WirePoint,
};
use tessera_core::WorkspaceId;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
use tessera_core::observed::{ParentRelation, WindowMembership};
use tessera_core::rules::WindowType;

fn request_page(epoch: u64, page_index: usize) -> KWinCommand {
    KWinCommand::RequestSnapshotPage {
        epoch,
        page_index,
        include_workspace_keys: true,
    }
}

fn invalidated(seq: u64, epoch: u64) -> KWinEvent {
    KWinEvent::SessionInvalidated {
        seq,
        epoch,
        reason: "script reloaded".to_owned(),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn snapshot_excludes_non_app_windows_and_their_focus() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let script_thread = answer(&script, epoch, 1, move |_| {
        let mut non_app = window(2);
        non_app.window_type = tessera_backend_bridge::WireWindowType::System;
        let mut response = page(epoch, 0, 1, vec![window(1), non_app]);
        response.focused_window = Some(2);
        KWinResponse::SnapshotPage(response)
    });
    let snapshot = daemon.client.fetch_snapshot().expect("snapshot arrives");
    script_thread.join().expect("script ends");
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.windows[0].window, WindowId::new(1));
    assert_eq!(snapshot.active_window, None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_is_reassembled_from_pages_in_order() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();

    // An answer nobody asked for is taken and dropped, never handed to the next command.
    let unasked = KWinPush::Response {
        epoch,
        response: outcome(OperationReply::Applied {
            operation_id: 1,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
    };
    assert_eq!(script.push(&unasked), KWinReply::Accepted);

    let total = MAX_WINDOWS_PER_PAGE as u64 + 44;
    let script_thread = answer(&script, epoch, 2, move |command| match command {
        KWinCommand::RequestSnapshotPage { page_index: 0, .. } => {
            let windows = (0..MAX_WINDOWS_PER_PAGE as u64).map(|n| window(1000 + n));
            KWinResponse::SnapshotPage(page(epoch, 0, 2, windows.collect()))
        }
        KWinCommand::RequestSnapshotPage { page_index: 1, .. } => {
            let windows = (MAX_WINDOWS_PER_PAGE as u64..total).map(|n| window(1000 + n));
            KWinResponse::SnapshotPage(page(epoch, 1, 2, windows.collect()))
        }
        other => panic!("unexpected {other:?}"),
    });
    let snapshot = daemon.client.fetch_snapshot().expect("both pages arrive");
    assert_eq!(
        script_thread.join().expect("the script thread ends"),
        [request_page(epoch, 0), request_page(epoch, 1)]
    );

    let ids: Vec<u64> = snapshot.windows.iter().map(|w| w.window.raw()).collect();
    assert_eq!(ids, (1000..1000 + total).collect::<Vec<_>>());
    assert_eq!(snapshot.windows[0].frame, rect(10, 20, 640, 480));
    assert_eq!(snapshot.windows[0].membership, WorkspaceId::new(0).into()); // desktop 1
    assert_eq!(snapshot.active_window, Some(WindowId::new(1001)));
    assert_eq!(snapshot.workspace, WorkspaceId::new(0));
    assert_eq!(snapshot.workspaces.len(), 3);
    // The adapter words no workspace itself: the UI localizes the fallback.
    assert!(snapshot.workspace_names.is_empty());
    assert_eq!(snapshot.outputs.len(), 1);
    assert_eq!(snapshot.outputs[0].connector.as_deref(), Some("DP-1"));
    assert_eq!(snapshot.screen, rect(0, 0, 1920, 1080));
    assert_eq!(snapshot.windows[0].output, Some(connector("DP-1")));
    let facet = daemon
        .client
        .output_geometry_record(connector("DP-1"))
        .expect("facet record");
    assert_eq!(facet.work_area, Some(rect(0, 32, 1920, 1048)));
    assert_eq!(
        facet.scale,
        Some(tessera_core::geometry::RationalScale::ONE)
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_keeps_the_owning_process_of_each_window_that_names_one() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let script_thread = answer(&script, epoch, 1, move |_| {
        let owned = KWinWindowDto {
            pid: Some(4242),
            ..window(7)
        };
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![owned, window(8)]))
    });
    daemon.client.fetch_snapshot().expect("the page arrives");
    script_thread.join().expect("the script thread ends");
    assert_eq!(daemon.client.window_pid(WindowId::new(7)), Some(4242));
    assert_eq!(daemon.client.window_pid(WindowId::new(8)), None);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_with_the_wrong_page_index_is_rejected() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let wrong = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 1, 2, vec![]))
    });
    assert!(matches!(
        daemon.client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Fault(IpcFault::Serialization(m)) if m.contains("expected page 0, got page 1")
    ));
    wrong.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_over_the_window_limit_is_rejected_and_gates_mutations_until_a_clean_resnapshot() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let target = rect(0, 0, 800, 600);

    // The Hello raised the gate; a clean resnapshot lowers it, so the gate seen after the
    // oversized page can only come from that page.
    let first = answer(&script, epoch, 2, move |command| match command {
        KWinCommand::RequestSnapshotPage { .. } => {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
        }
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    daemon.client.fetch_snapshot().expect("a clean resnapshot");
    submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId::FIRST,
        WindowId::new(7),
        target,
    )
    .expect("the gate is down after a clean resnapshot");
    first.join().expect("the script thread ends");

    let oversized = answer(&script, epoch, 1, move |_| {
        let windows = (0..=MAX_WINDOWS_PER_PAGE as u64).map(window);
        KWinResponse::SnapshotPage(page(epoch, 0, 1, windows.collect()))
    });
    assert_eq!(
        daemon.client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Fault(IpcFault::PageTooLarge {
            count: MAX_WINDOWS_PER_PAGE + 1,
            limit: MAX_WINDOWS_PER_PAGE
        })
    );
    oversized.join().expect("the script thread ends");
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            target
        )
        .unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );

    let clean = answer(&script, epoch, 2, move |command| match command {
        KWinCommand::RequestSnapshotPage { .. } => {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
        }
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    daemon.client.fetch_snapshot().expect("a clean resnapshot");
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId::FIRST,
        WindowId::new(7),
        target,
    )
    .expect("no longer gated");
    assert!(result.is_applied());
    clean.join().expect("the script thread ends");
}

/// The script's `app_id` and `title` reach the app as the window's classification (X11 and Windows
/// answer `window_metadata` too), and only for windows of the latest snapshot.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn window_metadata_is_the_latest_snapshots_app_id_and_title() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the inspection session");
    let unnamed = KWinWindowDto {
        title: None,
        app_id: None,
        pid: Some(4243),
        ..window(8)
    };

    let first = answer(&script, epoch, 1, {
        let unnamed = unnamed.clone();
        move |_| {
            KWinResponse::SnapshotPage(page(
                epoch,
                0,
                1,
                vec![
                    KWinWindowDto {
                        pid: Some(4242),
                        ..window(7)
                    },
                    unnamed.clone(),
                ],
            ))
        }
    });
    driver.snapshot().expect("a snapshot");
    first.join().expect("the script thread ends");
    let named = WindowMetadata {
        title: "window 7".to_owned(),
        instance: "org.example.app".to_owned(),
        class: "org.example.app".to_owned(),
        pid: Some(4242),
        // The script reports window 7 without a parent (`WireParent::None`): known, not unknown.
        parent: ParentRelation::KnownNone,
        window_types: vec![WindowType::Normal],
        ..WindowMetadata::default()
    };
    assert_eq!(
        driver.window_metadata(WindowId::new(7), None),
        Ok(Some(named))
    );
    assert!(
        driver
            .window_metadata(WindowId::new(7), Some(4242))
            .unwrap()
            .unwrap()
            .own_process
            .is_known_true()
    );
    assert!(
        !driver
            .window_metadata(WindowId::new(8), Some(4242))
            .unwrap()
            .unwrap()
            .own_process
            .is_known_true()
    );
    assert_eq!(
        driver.window_metadata(WindowId::new(8), None),
        Ok(Some(WindowMetadata {
            pid: Some(4243),
            parent: ParentRelation::KnownNone,
            window_types: vec![WindowType::Normal],
            ..WindowMetadata::default()
        }))
    );
    assert_eq!(driver.window_metadata(WindowId::new(9), None), Ok(None));

    let second = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(9)]))
    });
    driver.snapshot().expect("a snapshot");
    second.join().expect("the script thread ends");
    assert_eq!(driver.window_metadata(WindowId::new(7), None), Ok(None));
    assert!(matches!(
        driver.window_metadata(WindowId::new(9), None),
        Ok(Some(_))
    ));
}

/// The script numbers desktops from 1; the app's workspaces start at 0. A window on one desktop
/// is `One`, on several is `Set` (sorted), on every desktop is `All`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_snapshot_decodes_one_based_desktops_to_a_zero_based_membership() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    // The script reports an all-desktops window as sticky with no desktop listed.
    let on = |workspaces: &[u32]| {
        let mut dto = KWinWindowDto {
            workspaces: workspaces.to_vec(),
            ..window(7)
        };
        dto.state.sticky = Some(workspaces.is_empty());
        dto
    };
    let thread = answer(&script, epoch, 1, move |_| {
        let mut last = page(epoch, 0, 1, vec![on(&[3]), on(&[2, 1]), on(&[])]);
        last.active_workspace = 3; // the last of three desktops
        KWinResponse::SnapshotPage(last)
    });
    let snapshot = daemon.client.fetch_snapshot().expect("a snapshot");
    thread.join().expect("the script thread ends");
    assert_eq!(snapshot.workspace, WorkspaceId::new(2));
    assert_eq!(
        snapshot.workspaces,
        (0..3).map(WorkspaceId::new).collect::<Vec<_>>()
    );
    assert!(snapshot.workspaces.contains(&snapshot.workspace));
    let of: Vec<_> = snapshot
        .windows
        .iter()
        .map(|w| w.membership.clone())
        .collect();
    assert_eq!(
        of,
        [
            WindowMembership::One(WorkspaceId::new(2)),
            WindowMembership::set([WorkspaceId::new(0), WorkspaceId::new(1)]),
            WindowMembership::All,
        ],
        "a window on two desktops is a set, an all-desktops window is every workspace"
    );
}

/// Desktop 0 does not exist: it is a malformed page, never an alias of the first desktop.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_naming_desktop_zero_is_malformed() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    for (active, window_on) in [(0, &[1][..]), (1, &[0][..])] {
        let thread = answer(&script, epoch, 1, move |_| {
            let mut bad = page(
                epoch,
                0,
                1,
                vec![KWinWindowDto {
                    workspaces: window_on.to_vec(),
                    ..window(7)
                }],
            );
            bad.active_workspace = active;
            KWinResponse::SnapshotPage(bad)
        });
        let error = daemon.client.fetch_snapshot().unwrap_err();
        thread.join().expect("the script thread ends");
        assert!(
            matches!(error, KWinIpcError::Fault(IpcFault::Serialization(_))),
            "{active}/{window_on:?}: {error:?}"
        );
    }
}

/// A new `Hello` can mean a reloaded script whose window ids restarted, or events lost while it
/// had no session: nothing mutates until a snapshot of the new session was read.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_new_hello_demands_a_fresh_snapshot_before_any_mutation() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let target = rect(0, 0, 800, 600);
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let mutate = |epoch| {
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            target,
        )
    };

    // The same script says Hello again: its ids may name other windows.
    let epoch = script.open();
    assert_eq!(daemon.client.epoch(), epoch);
    // As the session driver stamps it: with the current epoch, so only the gate can refuse it.
    assert_eq!(
        mutate(daemon.client.epoch()).unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );

    resync(&daemon.client, &script, epoch);
    let thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    assert!(mutate(epoch).expect("no longer gated").is_applied());
    thread.join().expect("the script thread ends");
}

/// The script saying its world is gone is no weaker than a lost event: nothing mutates by an id
/// it named before until a snapshot was read after the invalidation.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wire_invalidation_gates_mutations_until_a_snapshot_is_read() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let mutate = || {
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600),
        )
    };

    assert_eq!(
        script.push(&KWinPush::Event(invalidated(1, epoch))),
        KWinReply::Accepted
    );
    assert_eq!(
        mutate().unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );

    resync(&daemon.client, &script, epoch);
    let thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    assert!(mutate().expect("no longer gated").is_applied());
    thread.join().expect("the script thread ends");
}

/// An invalidation suspends the app until the driver says the inventory is whole again: one
/// `SnapshotReady`, after a snapshot that was read completely, never before.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wire_invalidation_is_settled_by_the_next_complete_snapshot() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the inspection session");
    assert_eq!(
        script.push(&KWinPush::Event(invalidated(1, epoch))),
        KWinReply::Accepted
    );
    let events = driver.events().expect("events drain");
    assert!(
        matches!(
            events.as_slice(),
            [BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::IntegrationLost,
                ..
            }]
        ),
        "{events:?}"
    );
    assert!(driver.events().expect("events drain").is_empty());

    // A snapshot that fails validates nothing: the page is over the window limit.
    let oversized = answer(&script, epoch, 1, move |_| {
        let windows = (0..=MAX_WINDOWS_PER_PAGE as u64).map(window);
        KWinResponse::SnapshotPage(page(epoch, 0, 1, windows.collect()))
    });
    assert!(driver.snapshot().is_err());
    oversized.join().expect("the script thread ends");
    assert!(driver.events().expect("events drain").is_empty());

    // A complete one does, once.
    let clean = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    driver.snapshot().expect("a complete snapshot");
    clean.join().expect("the script thread ends");
    let ready = BackendEvent::SnapshotReady {
        epoch: SessionEpoch::from_raw(epoch).expect("a script epoch"),
        sequence: 1,
    };
    assert_eq!(driver.events().expect("events drain"), [ready]);
    assert!(driver.events().expect("events drain").is_empty());
}

/// A reconnecting script (a new `Hello`) raises the gate but queues no invalidation, so the app
/// is never suspended: the next tick, events then snapshot, lifts the gate by itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_new_hello_is_settled_by_the_next_tick_without_an_invalidation() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();
    let driver = adapter.open_inspection().expect("the inspection session");
    let epoch = script.open();

    let snapshot = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    let tick = driver.tick().expect("the tick");
    snapshot.join().expect("the script thread ends");
    assert!(tick.events.is_empty(), "{:?}", tick.events);
    assert!(tick.snapshot.is_some());

    let target = rect(0, 0, 800, 600);
    assert_pending_resize(driver.as_ref(), &script, epoch, 7, target);
    assert_settled_resize(driver.as_ref(), &script, epoch, 1, 7, target);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_announcing_too_many_pages_is_rejected_after_the_first_page() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let announcing = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, MAX_SNAPSHOT_PAGES + 1, vec![window(7)]))
    });
    assert_eq!(
        daemon.client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Fault(IpcFault::TooManyPages {
            count: MAX_SNAPSHOT_PAGES + 1,
            limit: MAX_SNAPSHOT_PAGES
        })
    );
    announcing.join().expect("the script thread ends");
}

/// An answer that crosses the walk budget ends paging without expiring the session.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_walk_past_its_time_budget_is_abandoned_without_asking_for_more_pages() {
    let budget = Timeouts {
        snapshot_walk: Duration::from_millis(200),
        ..QUICK
    };
    let overdue = budget.snapshot_walk + Duration::from_millis(1);
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(budget, clock.clone()) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let slow = answer(&script, epoch, 1, move |_| {
        clock.advance(overdue);
        KWinResponse::SnapshotPage(page(epoch, 0, 3, vec![window(7)]))
    });
    assert_eq!(
        daemon.client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Timeout
    );
    assert!(
        daemon.client.is_connected(),
        "the walk expired, not the command"
    );
    assert_eq!(
        slow.join().expect("the script thread ends"),
        vec![request_page(epoch, 0)],
        "no page after the budget ran out"
    );

    // The abandoned walk leaves the session usable: the next snapshot is read in full.
    let next = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    daemon
        .client
        .fetch_snapshot()
        .expect("a prompt walk fits the budget");
    next.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn driver_tick_uses_snapshot_cache_and_mutation_clears_it() {
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(QUICK, clock) else {
        return;
    };
    let adapter = tessera_backend_kwin::KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let answer_first = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
    });
    let tick1 = driver.tick().expect("tick 1 succeeds");
    answer_first.join().expect("script thread ends");
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let target = rect(0, 0, 800, 600);
    assert_pending_resize(driver.as_ref(), &script, epoch, 42, target);

    // A pointer event would reuse a cached snapshot. No frame signal has arrived to clear it.
    assert_eq!(
        script.push(&KWinPush::Event(KWinEvent::PointerEntered {
            seq: 1,
            epoch,
            window_id: 42,
            window_type: tessera_backend_bridge::WireWindowType::Normal,
        })),
        KWinReply::Accepted
    );

    let answer_second = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42), window(99)]))
    });
    let tick2 = driver.tick().expect("tick 2 succeeds");
    assert_eq!(
        tick2.events,
        [BackendEvent::PointerEntered(WindowId::new(42))]
    );
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);
    answer_second.join().expect("script thread ends");
    assert_settled_resize(driver.as_ref(), &script, epoch, 2, 42, target);
}

fn assert_pending_resize(
    driver: &dyn tessera_backend::SessionDriver,
    script: &crate::fake_script::Script,
    epoch: u64,
    window_id: u64,
    target: tessera_core::geometry::Rect,
) {
    let answering = answer(script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow { operation_id, .. } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    let result = driver
        .geometry_request()
        .expect("the geometry facet")
        .request(WindowId::new(window_id), target)
        .expect("the request is not gated");
    assert!(
        matches!(
            result,
            tessera_backend::operation::OperationResult::PendingConfirmation { .. }
        ),
        "expected a pending resize, got {result:?}"
    );
    answering.join().expect("the script thread ends");
}

fn assert_settled_resize(
    driver: &dyn tessera_backend::SessionDriver,
    script: &crate::fake_script::Script,
    epoch: u64,
    seq: u64,
    window_id: u64,
    target: tessera_core::geometry::Rect,
) {
    use tessera_backend::facets::{GeometryOutcome, GeometryStatus};

    let frame = Some(WireRect::from_rect(target));
    assert_eq!(
        script.push(&KWinPush::Event(KWinEvent::WindowFrameChanged {
            seq,
            epoch,
            window_id,
            window_type: tessera_backend_bridge::WireWindowType::Normal,
            frame,
        })),
        KWinReply::Accepted
    );
    let snapshot = answer(script, epoch, 1, move |_| {
        let mut resized = window(window_id);
        resized.frame = frame;
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![resized]))
    });
    let tick = driver.tick().expect("the settle tick");
    assert!(tick.failures.is_empty(), "{:?}", tick.failures);
    let reconciled: Vec<_> = tick
        .events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) => Some(outcome.with_times(None, None)),
            _ => None,
        })
        .collect();
    assert_eq!(
        reconciled,
        [GeometryOutcome::new(
            WindowId::new(window_id),
            target,
            target,
            GeometryStatus::Applied
        )]
    );
    snapshot.join().expect("the script thread ends");
}

/// A batch holding only the script's `pointer_entered` leaves the inventory valid, so
/// the second tick serves the first tick's snapshot. The script answers exactly one snapshot
/// request: a second read would find nobody answering and the tick would report a failure.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn driver_tick_with_only_a_pointer_event_reuses_the_cached_snapshot() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let answer_first = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
    });
    let tick1 = driver.tick().expect("tick 1 succeeds");
    let commands = answer_first.join().expect("script thread ends");
    assert_eq!(commands.len(), 1, "tick 1 reads the snapshot once");
    assert_eq!(tick1.snapshot.as_ref().unwrap().windows.len(), 1);

    let taken = script.push(&KWinPush::Event(KWinEvent::PointerEntered {
        seq: 1,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
    }));
    assert_eq!(taken, KWinReply::Accepted);
    let tick2 = driver.tick().expect("tick 2 succeeds");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::PointerEntered(WindowId::new(42))]
    );
    assert!(tick2.failures.is_empty(), "{:?}", tick2.failures);
    assert_eq!(
        tick2.snapshot, tick1.snapshot,
        "the cached snapshot is reused"
    );
}

/// A due conciliator deadline asks for a fresh tick: a pointer-only batch then reads the
/// inventory again instead of serving the remembered one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_due_conciliator_deadline_bypasses_the_cached_snapshot() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let answer_first = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
    });
    driver.tick().expect("tick 1 succeeds");
    answer_first.join().expect("script thread ends");

    let taken = script.push(&KWinPush::Event(KWinEvent::PointerEntered {
        seq: 1,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
    }));
    assert_eq!(taken, KWinReply::Accepted);
    let answer_second = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42), window(99)]))
    });
    let tick2 = driver.tick_fresh().expect("tick 2 succeeds");
    answer_second.join().expect("script thread ends");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::PointerEntered(WindowId::new(42))]
    );
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);
}

/// The counterpart: an inventory event in the batch makes the next tick read again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn driver_tick_with_an_inventory_event_rereads_the_snapshot() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");

    let answer_first = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
    });
    driver.tick().expect("tick 1 succeeds");
    answer_first.join().expect("script thread ends");

    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, epoch, 99))),
        KWinReply::Accepted
    );
    let answer_second = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42), window(99)]))
    });
    let tick2 = driver.tick().expect("tick 2 succeeds");
    answer_second.join().expect("script thread ends");
    assert_eq!(tick2.snapshot.as_ref().unwrap().windows.len(), 2);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_snapshot_of_exactly_the_page_limit_is_read_whole() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let walk = answer(
        &script,
        epoch,
        MAX_SNAPSHOT_PAGES,
        move |command| match command {
            KWinCommand::RequestSnapshotPage { page_index, .. } => {
                KWinResponse::SnapshotPage(page(
                    epoch,
                    *page_index,
                    MAX_SNAPSHOT_PAGES,
                    vec![window(5000 + *page_index as u64)],
                ))
            }
            other => panic!("unexpected {other:?}"),
        },
    );
    let snapshot = daemon
        .client
        .fetch_snapshot()
        .expect("a walk of exactly the limit is allowed");
    assert_eq!(
        walk.join().expect("the script thread ends").len(),
        MAX_SNAPSHOT_PAGES
    );
    assert_eq!(snapshot.windows.len(), MAX_SNAPSHOT_PAGES);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_on_an_unlisted_output_has_none_and_zero_workspaces_still_means_one() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let walk = answer(&script, epoch, 1, move |_| {
        let mut stray = window(7);
        stray.output = Some(99); // the only output the page lists is 1
        let mut first = page(epoch, 0, 1, vec![stray]);
        first.workspaces_count = 0;
        KWinResponse::SnapshotPage(first)
    });
    let snapshot = daemon.client.fetch_snapshot().expect("a valid page");
    walk.join().expect("the script thread ends");
    assert_eq!(snapshot.windows[0].output, None);
    assert_eq!(snapshot.workspaces, [WorkspaceId::new(0)]);
}

/// A script that starts again during a drag never reports its end, and gives the ids of its
/// windows to others.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_script_that_starts_again_releases_the_window_a_drag_was_holding() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let driver = adapter.open_inspection().expect("inspection driver");
    let tick = |epoch: u64| {
        let reading = answer(&script, epoch, 1, move |_| {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
        });
        driver.tick().expect("a connected tick");
        reading.join().expect("script thread ends");
    };
    let epoch = script.open();
    let started = KWinEvent::WindowDragStarted {
        seq: 1,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(10, 20, 300, 200)),
    };
    assert_eq!(script.push(&KWinPush::Event(started)), KWinReply::Accepted);
    tick(epoch);
    assert_eq!(driver.held_windows(), HashSet::from([WindowId::new(42)]));

    let again = script.open();
    assert_ne!(again, epoch);
    tick(again);
    assert!(driver.held_windows().is_empty());
}

/// A move the user drives with the pointer is reported as a drag, and the window stays held from
/// its start to its end, so a geometry request never fights the user's hand.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_holds_a_window_under_pointer_drag() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("inspection driver");
    let one_window =
        move |_: &KWinCommand| KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]));
    let target = WindowId::new(42);

    let first = answer(&script, epoch, 1, one_window);
    driver.tick().expect("tick 1 succeeds");
    first.join().expect("script thread ends");
    assert!(driver.held_windows().is_empty());

    let started = KWinEvent::WindowDragStarted {
        seq: 1,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(10, 20, 300, 200)),
    };
    assert_eq!(script.push(&KWinPush::Event(started)), KWinReply::Accepted);
    let second = answer(&script, epoch, 1, one_window);
    let tick2 = driver.tick().expect("tick 2 succeeds");
    second.join().expect("script thread ends");
    assert_eq!(
        tick2.events,
        vec![BackendEvent::WindowDragged {
            window: target,
            frame: rect(10, 20, 300, 200),
        }]
    );
    assert_eq!(driver.held_windows(), HashSet::from([target]));

    let moved = KWinEvent::WindowFrameChanged {
        seq: 2,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(30, 40, 300, 200)),
    };
    assert_eq!(script.push(&KWinPush::Event(moved)), KWinReply::Accepted);
    let step = answer(&script, epoch, 1, one_window);
    let held = driver.tick().expect("the tick of a step succeeds");
    step.join().expect("script thread ends");
    assert_eq!(
        held.events,
        vec![BackendEvent::WindowDragged {
            window: target,
            frame: rect(30, 40, 300, 200),
        }],
        "a step of a held window is no change to arrange"
    );

    let finished = KWinEvent::WindowDragFinished {
        seq: 3,
        epoch,
        window_id: 42,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        at: Some(WirePoint { x: 55, y: 66 }),
    };
    assert_eq!(script.push(&KWinPush::Event(finished)), KWinReply::Accepted);
    let third = answer(&script, epoch, 1, one_window);
    let tick3 = driver.tick().expect("tick 3 succeeds");
    third.join().expect("script thread ends");
    assert_eq!(
        tick3.events,
        vec![BackendEvent::WindowDropped {
            window: target,
            target: DropTarget::Position { x: 55, y: 66 },
        }]
    );
    assert!(driver.held_windows().is_empty());
}

#[test]
#[ignore = "private session bus"]
fn mouse_resize_tracks_frames_and_releases_on_restart() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();
    let driver = adapter.open_inspection().unwrap();
    assert!(!driver.reports_mouse_resize());
    let epoch = script.hello_announcing(&["request_snapshot_page", "window_resize_started"]);
    assert!(driver.reports_mouse_resize());
    let tick = |epoch: u64| {
        let reading = answer(&script, epoch, 1, move |_| {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(42)]))
        });
        let events = driver.tick().unwrap().events;
        reading.join().unwrap();
        events
    };
    tick(epoch);
    let window = WindowId::new(42);
    let push = |seq: u64, event: &str, width: u32| {
        let wire = serde_json::json!({"event": event, "payload": {
            "seq": seq, "epoch": epoch, "window_id":42, "window_type":"normal",
            "frame":{"x":10,"y":20,"width":width,"height":200}
        }});
        let event = serde_json::from_value(wire).unwrap();
        assert_eq!(script.push(&KWinPush::Event(event)), KWinReply::Accepted);
        assert_eq!(
            tick(epoch),
            vec![BackendEvent::WindowResizedByMouse {
                window,
                frame: rect(10, 20, width, 200)
            }]
        );
    };
    push(1, "window_resize_started", 300);
    push(2, "window_frame_changed", 350);
    assert_eq!(driver.held_windows(), HashSet::from([window]));
    push(3, "window_resize_finished", 400);
    assert!(driver.held_windows().is_empty());
    push(4, "window_resize_started", 400);
    tick(script.open());
    assert!(driver.held_windows().is_empty());
    assert!(!driver.reports_mouse_resize());
}
