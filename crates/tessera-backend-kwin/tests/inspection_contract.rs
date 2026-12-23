// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The KWin driver answers the inspection facet from the script's snapshot, so the Preferences
//! Areas page lists the windows `list_windows` lists. Runs only inside the private bus of
//! the `dbus` live session.

use std::sync::Arc;

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::BackendFactory;
use tessera_backend::{BackendError, UnavailableReason};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_kwin::protocol::KWinResponse;
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};
use tessera_core::rules::WindowRuleSet;

use crate::fake_script;
use crate::origin;

use fake_script::{BUS, Script, answer, on_bus, page, serve_on_bus, window};
use origin::AdmitOwnerOrigin;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_connected_script_serves_the_inspection_facet_from_the_snapshot() {
    let adapter = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    assert!(
        adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowInspect)
    );
    let driver = adapter.open_inspection().expect("the inspection session");
    let facet = driver
        .inspection()
        .expect("a connected script is inspectable");

    let reply = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    let windows = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("the windows");
    reply.join().expect("the script thread ends");
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, 7);
    assert_eq!(windows[0].title, "window 7");
    assert_eq!(windows[0].app_name, "org.example.app");
}

fn inspecting_adapter() -> KWinWaylandAdapter {
    let client = KWinIpcClient::inspecting_session().expect("a connection to the session bus");
    KWinWaylandAdapter::with_client(Arc::new(client))
}

fn assert_script_absent<T: std::fmt::Debug>(result: Result<T, BackendError>) {
    match result {
        Err(BackendError::UnavailableBackend {
            reason:
                UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript,
                },
            ..
        }) => {}
        other => panic!(
            "expected UnavailableBackend(IntegrationAbsent of the compositor script), got {other:?}"
        ),
    }
}

/// Two ordinary windows of different applications are both listed, each under its own
/// application id, managed and tiled by the default rules (no floating cause but the
/// size, and both are large). The Areas page counts them "organized" from this.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_eligible_windows_with_distinct_app_ids_are_listed_managed_and_not_floating() {
    let adapter = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the inspection session");
    let facet = driver
        .inspection()
        .expect("a connected script is inspectable");
    let reply = answer(&script, epoch, 1, move |_| {
        let mut beta = window(9);
        beta.app_id = Some("org.example.beta".to_owned());
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7), beta]))
    });
    let windows = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("the windows");
    reply.join().expect("the script thread ends");
    let mut seen: Vec<_> = windows
        .iter()
        .map(|w| (w.app_name.as_str(), w.is_managed, w.placement))
        .collect();
    seen.sort_unstable_by_key(|(name, ..)| *name);
    assert_eq!(
        seen,
        [
            (
                "org.example.app",
                true,
                tessera_core::rules::WindowPlacementClass::Tiled
            ),
            (
                "org.example.beta",
                true,
                tessera_core::rules::WindowPlacementClass::Tiled
            )
        ]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_second_process_lists_the_windows_the_running_daemon_holds() {
    let daemon = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| daemon.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let daemon_driver = daemon.open_inspection().expect("the daemon session");
    let rules = WindowRuleSet::default();
    let reply = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7), window(9)]))
    });
    let held = daemon_driver
        .inspection()
        .expect("the daemon is inspectable")
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("the daemon's windows");
    reply.join().expect("the script thread ends");
    assert_eq!(held.len(), 2);

    let (connected, announced) = (daemon.probe().is_available(), daemon.probe().operations());
    let inspector = inspecting_adapter();
    let driver = inspector.open_inspection().expect("the inspection session");
    let facet = driver
        .inspection()
        .expect("an inspector always has a facet");
    // No script thread answers: the daemon serves what it holds and never asks the script.
    let listed = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("the windows");
    assert_eq!(listed, held);
    let environment = facet.environment().expect("the environment");
    assert_eq!(environment.window_manager.as_deref(), Some("KWin"));

    // Read-only: the daemon's session is exactly as it was.
    assert_eq!(daemon.probe().is_available(), connected);
    assert_eq!(daemon.probe().operations(), announced);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_a_daemon_the_inspector_reports_the_script_absent() {
    if !on_bus() {
        return;
    }
    // No daemon: no other test of this binary serves the name while this one holds the turn.
    let _turn = BUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let inspector = inspecting_adapter();
    let driver = inspector.open_inspection().expect("the inspection session");
    let facet = driver
        .inspection()
        .expect("an inspector always has a facet");
    assert_script_absent(facet.windows(
        InspectionRequest {
            scope: InspectionScope::ManagedOnly,
            titles: TitleVisibility::Visible,
        },
        &WindowRuleSet::default(),
    ));
    assert_script_absent(facet.environment());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_daemon_that_has_read_no_snapshot_has_nothing_to_list() {
    let daemon = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| daemon.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();
    let inspector = inspecting_adapter();
    let driver = inspector.open_inspection().expect("the inspection session");
    let facet = driver
        .inspection()
        .expect("an inspector always has a facet");
    assert_script_absent(facet.windows(
        InspectionRequest {
            scope: InspectionScope::ManagedOnly,
            titles: TitleVisibility::Visible,
        },
        &WindowRuleSet::default(),
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_second_process_reports_the_operations_the_daemons_script_announced() {
    let daemon = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| daemon.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    // A script that announces the inventory and one command, and nothing else.
    script.hello_announcing(&["request_snapshot_page", "focus_window"]);
    let announced = daemon.probe().operations();
    assert!(!announced.contains(BackendOperation::WindowMove));

    // The inspecting process has no script session: its own probe refuses.
    let inspector = inspecting_adapter();
    let reported = inspector.probe_inspection();
    assert!(reported.is_available(), "the daemon's script is connected");
    let operations = reported.operations();
    assert!(operations.contains(BackendOperation::WindowEnumerate));
    assert!(operations.contains(BackendOperation::WindowInspect));
    assert!(operations.contains(BackendOperation::WindowFocusRequest));
    assert!(!operations.contains(BackendOperation::WindowMove));
    for operation in BackendOperation::ALL {
        if operation != BackendOperation::WindowInspect && operation != BackendOperation::WindowPick
        {
            assert_eq!(
                operations.contains(operation),
                announced.contains(operation),
                "{operation} reads as the daemon's probe reports it"
            );
        }
    }

    // Read-only: the daemon's session is exactly as it was.
    assert_eq!(daemon.probe().operations(), announced);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn without_a_daemon_the_inspection_probe_is_the_plain_probe() {
    if !on_bus() {
        return;
    }
    let _turn = BUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let reported = inspecting_adapter().probe_inspection();
    assert!(!reported.is_available(), "no daemon, so no script");
    assert_eq!(
        reported.reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript,
        })
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_daemon_with_no_script_session_reports_the_script_absent() {
    let daemon = KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )));
    let Some(_bus) = serve_on_bus(|builder| daemon.serve(builder)) else {
        return;
    };
    let reported = inspecting_adapter().probe_inspection();
    assert!(!reported.is_available());
}
