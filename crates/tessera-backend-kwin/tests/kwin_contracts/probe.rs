// SPDX-License-Identifier: GPL-3.0-or-later
//! Probe and facet gating contracts over the announced script operations.

use crate::admitting_adapter;
use crate::fake_script::{Daemon, QUICK, rect, serve_on_bus};
use std::sync::Arc;
use tessera_backend::IpcFault;
use tessera_backend::capabilities::OperationSet;
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::BackendFactory;
use tessera_backend::registry::{BackendError, UnavailableReason};
use tessera_backend_bridge::{
    submit_activate_workspace, submit_and_observe_geometry, submit_decoration, submit_focus,
    submit_fullscreen, submit_maximize, submit_minimize, submit_move_to_workspace, submit_sticky,
};
use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::protocol::{CommandKind, KWinReply};
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_missing_script_leaves_every_mutating_operation_unsupported() {
    let adapter = KWinWaylandAdapter::new();
    let probe = adapter.probe();
    assert!(!probe.is_available());
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript
        })
    );
    match adapter.open(&probe) {
        Err(BackendError::UnavailableBackend { reason, .. }) => {
            assert_eq!(
                reason,
                UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript
                }
            );
        }
        Err(other) => panic!("expected UnavailableBackend, got {other:?}"),
        Ok(_) => panic!("expected open to fail when the script is absent"),
    }

    let client = std::sync::Arc::new(KWinIpcClient::new());
    let result = submit_and_observe_geometry(
        &mut transport(&client),
        client.epoch(),
        OperationId::FIRST,
        WindowId::new(101),
        rect(0, 0, 800, 600),
    )
    .expect("a result, not a transport error");
    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert!(!result.is_applied());
    assert_eq!(
        client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Fault(IpcFault::Disconnected)
    );
}

/// What the script announces and what the opened session exposes are the same set: a facet
/// missing for an announced operation, or one handed out for an operation not announced, fails.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_announced_operations_are_exactly_the_exposed_facets() {
    use tessera_backend_test_support::contract::factory_declaration_mismatches;

    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    // Each command alone, then the shipped script's full announcement.
    for kind in CommandKind::ALL {
        script.hello_announcing(&[kind.wire_name()]);
        assert_eq!(
            factory_declaration_mismatches(&adapter).expect("the announcing script opens"),
            Vec::<String>::new(),
            "announced {kind:?}"
        );
    }
    script.open();
    assert_eq!(
        factory_declaration_mismatches(&adapter).expect("the shipped script opens"),
        Vec::<String>::new()
    );
}

/// A connected script whose installed copy is not the shipped one is available but degraded
/// (typed), an identical or unknown install is plain available, and nothing is written.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_drifted_installed_script_degrades_the_probe_without_touching_it() {
    use tessera_backend::DegradedReason;
    use tessera_backend_kwin::integrity::installed_main_js;
    use tessera_backend_kwin::package::main_js;

    let home = tempfile::tempdir().unwrap();
    let path = installed_main_js(home.path());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"// an older tessera script").unwrap();

    let adapter = admitting_adapter().with_data_home(home.path());
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();

    let probe = adapter.probe();
    assert!(probe.is_available(), "drift degrades, it does not refuse");
    assert!(!probe.degraded_operations().is_empty());
    assert!(probe.degraded_operations().iter().all(|(_, reason)| *reason
        == DegradedReason::IntegrationDrifted {
            kind: tessera_backend::IntegrationKind::CompositorScript
        }));
    assert_eq!(std::fs::read(&path).unwrap(), b"// an older tessera script");

    std::fs::write(&path, main_js()).unwrap();
    assert!(adapter.probe().degraded_operations().is_empty());
}

/// The probe lists only what the script announced.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_probe_honors_the_announced_operations() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.hello_announcing(&["no_such_command"]);
    let probe = adapter.probe();
    assert!(probe.is_available());
    assert!(probe.operations().is_empty());

    // An announced state command provides exactly its own operations.
    script.hello_announcing(&["focus_window", "set_window_state"]);
    use tessera_backend::capabilities::BackendOperation as Op;
    assert_eq!(
        adapter.probe().operations(),
        OperationSet::empty()
            .with(Op::WindowUnmaximize)
            .with(Op::WindowMinimize)
            .with(Op::WindowMaximize)
            .with(Op::WindowFullscreen)
            .with(Op::WindowFocusRequest)
            .with(Op::WindowSticky)
    );
}

/// A move the script did not announce is Unsupported and never queued for it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_unannounced_move_is_unsupported_and_never_sent() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.hello_announcing(&["focus_window"]);
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId::FIRST,
        WindowId::new(7),
        rect(0, 0, 800, 600),
    )
    .expect("a result, not an error");
    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert_eq!(script.poll(epoch), KWinReply::Idle);
}

/// Every operation omitted by dropping the announced commands that provide it is not
/// advertised and its dispatch is refused as Unsupported and never queued for the script.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_omitting_any_single_operation_makes_its_dispatch_unsupported() {
    use tessera_backend::capabilities::BackendOperation as Op;
    use tessera_backend_kwin::protocol::CommandKind;
    // The match below must stay exhaustive: a new operation fails to compile until it is
    // classified as dispatched or as having no dispatch here.
    macro_rules! no_dispatch {
        () => {
            Op::WindowEnumerate
                | Op::WindowObserve
                | Op::WindowGeometryRead
                | Op::WindowFocusRead
                | Op::WorkspaceEnumerate
                | Op::WorkspaceObserve
                | Op::OutputEnumerate
                | Op::OutputGeometryRead
                | Op::OutputObserve
                | Op::GlobalHotkeyRegister
                | Op::GlobalHotkeyUnregister
                | Op::WindowPick
                | Op::WindowAbove
                | Op::WindowBackground
                | Op::WindowInspect
                | Op::PointerRead
                | Op::WindowSizeLimitsRead
        };
    }
    fn refused<T>(result: Result<OperationResult<T>, KWinIpcError>) -> bool {
        matches!(
            result,
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable
            })
        )
    }
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let (w, ws) = (WindowId::new(7), WorkspaceId::new(2));
    for omitted in Op::ALL {
        // Inspection is derived from inventory, so omit the snapshot command for both.
        let omitted_command = if omitted == Op::WindowInspect {
            Op::WindowEnumerate
        } else {
            omitted
        };
        // The script announces wire commands: siblings of a shared command go with it.
        let names: Vec<&str> = CommandKind::ALL
            .into_iter()
            .filter(|kind| {
                // The page also carries the desktop count, current desktop and pointer.
                let page_reads = *kind == CommandKind::RequestSnapshotPage
                    && matches!(
                        omitted_command,
                        Op::WorkspaceEnumerate
                            | Op::WorkspaceObserve
                            | Op::PointerRead
                            | Op::WindowSizeLimitsRead
                    );
                !kind.operations().contains(&omitted_command) && !page_reads
            })
            .map(CommandKind::wire_name)
            .collect();
        let epoch = script.hello_announcing(&names);
        assert!(
            !daemon.client.announced_operations().contains(omitted),
            "{omitted:?} still advertised"
        );
        let (id, c) = (OperationId::FIRST, &daemon.client);
        // `None`: the adapter has no dispatch for this operation, so only the advertising is checked.
        let dispatched = match omitted {
            Op::WindowMove | Op::WindowResize => Some(refused(submit_and_observe_geometry(
                &mut transport(c),
                epoch,
                id,
                w,
                rect(0, 0, 100, 100),
            ))),
            Op::WindowFocusRequest => Some(refused(submit_focus(&mut transport(c), epoch, id, w))),
            Op::WorkspaceActivate => Some(refused(submit_activate_workspace(
                &mut transport(c),
                epoch,
                id,
                ws,
            ))),
            Op::WindowWorkspaceMove => Some(refused(submit_move_to_workspace(
                &mut transport(c),
                epoch,
                id,
                w,
                ws,
            ))),
            Op::WindowSticky => Some(refused(submit_sticky(
                &mut transport(c),
                epoch,
                id,
                w,
                true,
            ))),
            Op::WindowMaximize => Some(refused(submit_maximize(
                &mut transport(c),
                epoch,
                id,
                w,
                true,
            ))),
            Op::WindowUnmaximize => Some(refused(submit_maximize(
                &mut transport(c),
                epoch,
                id,
                w,
                false,
            ))),
            Op::WindowMinimize => Some(refused(submit_minimize(&mut transport(c), epoch, id, w))),
            Op::WindowFullscreen => Some(refused(submit_fullscreen(
                &mut transport(c),
                epoch,
                id,
                w,
                true,
            ))),
            Op::DecorationRead | Op::DecorationSet => Some(refused(submit_decoration(
                &mut transport(c),
                epoch,
                id,
                w,
                tessera_backend::facets::Decorations::Hidden,
            ))),
            no_dispatch!() => None,
        };
        if let Some(dispatched) = dispatched {
            assert!(dispatched, "{omitted:?} was dispatched although omitted");
        }
        assert_eq!(
            script.poll(epoch),
            KWinReply::Idle,
            "{omitted:?} was queued"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_probe_reports_the_tiling_set_for_the_real_script_operations() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.hello_announcing(&["request_snapshot_page", "move_resize_window"]);
    assert_eq!(
        adapter.probe().operations(),
        OperationSet::tiling_required()
            .with(tessera_backend::capabilities::BackendOperation::WindowInspect)
            .with(tessera_backend::capabilities::BackendOperation::WorkspaceEnumerate)
            .with(tessera_backend::capabilities::BackendOperation::WorkspaceObserve)
            .with(tessera_backend::capabilities::BackendOperation::PointerRead)
            .with(tessera_backend::capabilities::BackendOperation::WindowSizeLimitsRead)
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_session_driver_facet_getters_are_conditioned_on_announced_operations() {
    use std::sync::Arc;
    use tessera_backend::registry::SessionDriver;
    use tessera_backend_kwin::KWinSessionDriver;

    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));

    // Initially, before Hello, no operations are announced.
    assert!(driver.output_geometry().is_none());
    assert!(driver.geometry_request().is_none());
    assert!(driver.window_focus_request().is_none());
    assert!(driver.workspace_activation().is_none());
    assert!(driver.window_workspace_move().is_none());
    assert!(driver.window_sticky().is_none());
    assert!(driver.window_maximize().is_none());
    assert!(driver.window_minimize().is_none());
    assert!(driver.window_fullscreen().is_none());
    assert!(driver.decorations().is_none());
    assert!(driver.workspace_enumeration().is_none());
    assert!(driver.pointer_position().is_none());

    // When all commands are announced via standard Hello:
    script.hello();
    assert!(driver.output_geometry().is_some());
    assert!(driver.geometry_request().is_some());
    assert!(driver.window_focus_request().is_some());
    assert!(driver.workspace_activation().is_some());
    assert!(driver.window_workspace_move().is_some());
    assert!(driver.window_sticky().is_some());
    assert!(driver.window_maximize().is_some());
    assert!(driver.window_minimize().is_some());
    assert!(driver.window_fullscreen().is_some());
    assert!(driver.decorations().is_some());
    assert!(driver.workspace_enumeration().is_some());
    assert!(driver.pointer_position().is_some());

    // When the script connects with a restricted subset (e.g. only move_resize_window):
    script.hello_announcing(&["move_resize_window"]);
    assert!(driver.geometry_request().is_some());
    assert!(driver.output_geometry().is_none());
    assert!(driver.window_focus_request().is_none());
    assert!(driver.workspace_activation().is_none());
    assert!(driver.window_workspace_move().is_none());
    assert!(driver.window_sticky().is_none());
    assert!(driver.window_maximize().is_none());
    assert!(driver.window_minimize().is_none());
    assert!(driver.window_fullscreen().is_none());
    assert!(driver.decorations().is_none());
    assert!(driver.workspace_enumeration().is_none());
    assert!(driver.pointer_position().is_none());

    // When only request_snapshot_page is announced:
    script.hello_announcing(&["request_snapshot_page"]);
    assert!(driver.workspace_enumeration().is_some());
    assert!(driver.pointer_position().is_some());
    assert!(driver.output_geometry().is_some());
    assert!(driver.geometry_request().is_none());

    // When only set_window_state is announced:
    script.hello_announcing(&["set_window_state"]);
    assert!(driver.geometry_request().is_none());
    assert!(driver.window_sticky().is_some());
    assert!(driver.window_maximize().is_some());
    assert!(driver.window_minimize().is_some());
    assert!(driver.window_fullscreen().is_some());
    assert!(driver.window_focus_request().is_none());

    // When only focus_window is announced:
    script.hello_announcing(&["focus_window"]);
    assert!(driver.window_focus_request().is_some());
    assert!(driver.geometry_request().is_none());

    // When only activate_workspace is announced:
    script.hello_announcing(&["activate_workspace"]);
    assert!(driver.workspace_activation().is_some());
    assert!(driver.geometry_request().is_none());

    // When only move_window_to_workspace is announced:
    script.hello_announcing(&["move_window_to_workspace"]);
    assert!(driver.window_workspace_move().is_some());
    assert!(driver.geometry_request().is_none());

    // When only set_window_decoration is announced:
    script.hello_announcing(&["set_window_decoration"]);
    assert!(driver.decorations().is_some());
    assert!(driver.geometry_request().is_none());

    // Without the command the adapter declares no decoration support, so the gap is listed.
    script.hello_announcing(&["set_window_state"]);
    assert!(driver.decorations().is_none());
}

/// A script lost after install is absent, never drifted: the install record names the path,
/// the file is gone, and with no connection the probe reports `IntegrationAbsent`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_script_lost_after_install_probes_as_absent_not_drifted() {
    use tessera_backend_kwin::integrity::installed_main_js;

    let home = tempfile::tempdir().unwrap();
    let path = installed_main_js(home.path());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    assert!(!path.exists(), "the lost script is gone");

    let adapter = admitting_adapter().with_data_home(home.path());
    let probe = adapter.probe();
    assert!(!probe.is_available());
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript
        })
    );
    match adapter.open(&probe) {
        Err(BackendError::UnavailableBackend { reason, .. }) => {
            assert_eq!(
                reason,
                UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript
                }
            );
        }
        Err(other) => panic!("expected UnavailableBackend, got {other:?}"),
        Ok(_) => panic!("expected open to fail when the script is lost"),
    }
}
