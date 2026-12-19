// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 observation test: the facets, the windows, the workspace, the outputs and the geometry reconciliation.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 live_observation::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.

use tessera_core::WorkspaceId;

use crate::common;

use common::live_window::frame_extents_of;
use common::live_window::{LiveWindow, managed_windows, wait_until_unmanaged};
use common::select_xfwm4;
use common::wait_for;
use tessera_backend::{
    BackendOperation, GeometryStatus, InspectionRequest, InspectionScope, TitleVisibility, WindowId,
};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const WINDOW_SIZE: (u16, u16) = (320, 240);
const MIN_CLIENT_SIZE: (i32, i32) = (200, 150);

struct Fixture {
    connection: RustConnection,
    windows: Vec<Window>,
}

impl Fixture {
    fn new() -> Self {
        let (connection, screen_num) = common::connect();
        let mut windows = Vec::new();
        for index in 0..2i16 {
            let title = format!("tessera-live-{index}");
            windows.push(
                LiveWindow::builder(title.as_bytes())
                    .at(40 + index * 360, 40)
                    .size(WINDOW_SIZE.0, WINDOW_SIZE.1)
                    .min_size(MIN_CLIENT_SIZE.0, MIN_CLIENT_SIZE.1)
                    .create(&connection, screen_num),
            );
        }
        connection.flush().expect("flush fixture");
        let root = connection.setup().roots[screen_num].root;
        for &window in &windows {
            assert!(
                wait_for(common::DEADLINE, || managed_windows(&connection, root)
                    .contains(&window)
                    && frame_extents_of(&connection, window).is_some()),
                "xfwm4 never managed the fixture window {window:#x}"
            );
        }
        Self {
            connection,
            windows,
        }
    }

    fn ids(&self) -> Vec<WindowId> {
        self.windows
            .iter()
            .map(|window| WindowId::new(u64::from(*window)))
            .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for window in &self.windows {
            let _ = self.connection.destroy_window(*window);
        }
        let _ = self.connection.flush();
        // The next test starts from a display xfwm4 has already cleaned up
        // (see `wait_until_unmanaged`).
        if let Some(root) = self
            .connection
            .setup()
            .roots
            .first()
            .map(|screen| screen.root)
        {
            for window in &self.windows {
                wait_until_unmanaged(&self.connection, root, *window);
            }
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_live_session_declares_the_root_screen_space() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    assert_eq!(session.screen_space(), tessera_backend::ScreenSpace::Root);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn workspace_assignment_and_iconify_are_acknowledged_by_xfwm4() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = Fixture::new();
    let window = fixture.ids()[0];
    let session = select_xfwm4();
    assert!(wait_for(common::DEADLINE, || session
        .snapshot()
        .unwrap()
        .window(window)
        .is_some()));
    let initial = session.snapshot().unwrap();
    let destination = initial
        .workspaces
        .iter()
        .copied()
        .find(|workspace| *workspace != initial.workspace)
        .expect("two workspaces");
    session
        .window_workspace_move()
        .unwrap()
        .move_window_to(window, destination)
        .unwrap();
    assert!(wait_for(common::DEADLINE, || session
        .tick()
        .unwrap()
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.window(window))
        .is_some_and(|info| info.membership == destination.into())));
    assert_eq!(
        session.snapshot().unwrap().workspace,
        initial.workspace,
        "assigning a window must not switch the user's workspace"
    );
    session
        .window_minimize()
        .unwrap()
        .minimize_window(window)
        .unwrap();
    assert!(wait_for(common::DEADLINE, || session
        .tick()
        .unwrap()
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.window(window))
        .is_some_and(|info| info.state.iconic.is_known_true())));
}

/// Shared body; only the minimum connected-output count differs. Xvfb exposes
/// one output, the Xorg dummy two.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn observes_windows_workspace_outputs_and_reconciles_geometry_on_one_output() {
    observe_and_reconcile_geometry(1);
}

/// Needs the Xorg dummy RandR harness (two outputs): the `x11-dummy` live session.
#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn observes_windows_workspace_outputs_and_reconciles_geometry_on_two_outputs() {
    if !common::require_dummy_harness() {
        return;
    }
    observe_and_reconcile_geometry(2);
}

fn observe_and_reconcile_geometry(min_outputs: usize) {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = Fixture::new();
    let expected = fixture.ids();
    let session = select_xfwm4();

    let capabilities = session.capabilities();
    for operation in [
        BackendOperation::WindowEnumerate,
        BackendOperation::WindowObserve,
        BackendOperation::WindowGeometryRead,
        BackendOperation::WindowMove,
        BackendOperation::WindowResize,
        BackendOperation::WindowUnmaximize,
        BackendOperation::WindowMinimize,
        BackendOperation::WindowFocusRead,
        BackendOperation::WindowFocusRequest,
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
        BackendOperation::WorkspaceActivate,
        BackendOperation::WindowWorkspaceMove,
        BackendOperation::WindowSticky,
        BackendOperation::OutputEnumerate,
        BackendOperation::OutputGeometryRead,
        BackendOperation::OutputObserve,
        BackendOperation::GlobalHotkeyRegister,
        BackendOperation::GlobalHotkeyUnregister,
        BackendOperation::DecorationRead,
        BackendOperation::DecorationSet,
        BackendOperation::WindowPick,
        BackendOperation::WindowInspect,
    ] {
        assert!(
            capabilities.is_available(operation),
            "Xfwm4 must advertise {operation}: {:?}",
            capabilities.availability(operation)
        );
    }

    // Xfwm4 must manage both fixture windows before observation is meaningful;
    // its managed client inventory is `_NET_CLIENT_LIST` (xfwm4-4.20.0
    // `src/netwm.c:958-973`).
    let observed = wait_for(common::DEADLINE, || {
        let snapshot = session.snapshot().expect("snapshot");
        let windows: Vec<WindowId> = snapshot.windows.iter().map(|info| info.window).collect();
        expected.iter().all(|id| windows.contains(id))
    });
    let snapshot = session.snapshot().expect("snapshot");
    assert!(
        observed,
        "Xfwm4 never managed {:?}; observed {:?}",
        expected,
        snapshot
            .windows
            .iter()
            .map(|info| info.window)
            .collect::<Vec<_>>()
    );

    for id in &expected {
        let info = snapshot
            .windows
            .iter()
            .find(|info| info.window == *id)
            .expect("fixture window is in the snapshot");
        assert!(info.frame.width() >= u32::from(WINDOW_SIZE.0));
        // xfwm4-4.20.0 publishes client `_NET_FRAME_EXTENTS` at
        // `src/hints.c:568-582`.
        let extents = info.extents.expect("xfwm4 always reports frame extents");
        assert!(
            extents.left + extents.right + extents.top + extents.bottom > 0,
            "expected decorated fixture window: xfwm4-4.20.0 starts every client with `HAS_BORDER` (`src/client.h:179-188`, `src/client.c:1701`); actual={info:?}"
        );
        assert!(info.state.iconic.is_known_false());
    }

    // One global XFCE workspace, shared by every output.
    let workspaces = session
        .workspace_enumeration()
        .expect("workspace enumeration operation")
        .workspaces()
        .expect("workspaces");
    assert!(
        !workspaces.is_empty(),
        "XFCE always has at least one desktop"
    );
    let active = session
        .workspace_enumeration()
        .expect("workspace enumeration operation")
        .active()
        .expect("active workspace");
    assert!(workspaces.contains(&active));
    assert_eq!(snapshot.workspace, active);
    assert_eq!(snapshot.workspaces, workspaces);
    // Windows of one XFCE desktop: our fixture inherits the active desktop.
    for id in &expected {
        let info = snapshot
            .windows
            .iter()
            .find(|info| info.window == *id)
            .unwrap();
        assert_eq!(
            info.membership,
            active.into(),
            "no per-output virtual desktop was invented"
        );
    }
    assert!(
        !snapshot.workspaces.is_empty(),
        "workspace identity is global: {:?}",
        snapshot.workspaces
    );
    let _: WorkspaceId = active;

    // Stable opaque identities, no per-output desktops.
    let outputs = session
        .output_enumeration()
        .expect("output enumeration operation")
        .outputs()
        .expect("outputs");
    common::require_outputs(&outputs, min_outputs);
    assert_eq!(
        snapshot.outputs, outputs,
        "snapshot output inventory matches the output facet"
    );
    assert_eq!(
        outputs.iter().filter(|output| output.connected).count(),
        outputs.len(),
        "only connected outputs are reported: {outputs:?}"
    );
    for output in &outputs {
        assert!(!output.name.is_empty());
        let frame = output.frame.expect("connected output has a frame");
        let area = session
            .output_geometry()
            .expect("output geometry operation")
            .work_area(output.output)
            .expect("output work area");
        assert!(area.width() > 0 && area.height() > 0);
        assert_eq!(area.intersection(frame), Some(area));
    }
    // Re-enumerating yields identical identities (no reordering churn).
    let again = session
        .output_enumeration()
        .expect("output enumeration operation")
        .outputs()
        .expect("outputs");
    assert_eq!(again, outputs);

    // Geometry request: it never waits for the window manager, so the first
    // read is pending and the effective frame is the one the later drain's
    // re-read reports.
    let target_id = expected[0];
    let target = Rect::new(60, 80, 500, 400).expect("valid target");
    let geometry = session
        .geometry_request()
        .expect("geometry request operation");
    let reconciled = |window| {
        common::wait_until(
            "GeometryReconciled for the requested frame",
            common::DEADLINE,
            || {
                session
                    .events()
                    .expect("events")
                    .into_iter()
                    .find_map(|event| match event {
                        tessera_backend::BackendEvent::GeometryReconciled(outcome)
                            if outcome.window == window =>
                        {
                            Some(outcome)
                        }
                        _ => None,
                    })
            },
            Option::is_some,
        )
        .expect("reconciled outcome")
    };
    let result = geometry
        .request(target_id, target)
        .expect("geometry request");
    assert!(
        result.is_pending(),
        "the first read of a request must be pending: {result:?}"
    );
    let outcome = reconciled(target_id);
    assert_eq!(outcome.requested, target);
    assert_eq!(
        outcome.status,
        GeometryStatus::Applied,
        "expected request handling under xfwm4-4.20.0 `src/events.c:1287-1345`; actual={outcome:?}"
    );
    assert_eq!(outcome.effective, target);

    // The frame is already at the target, so an identical retry remains applied.
    let retry = geometry.request(target_id, target).expect("geometry retry");
    let tessera_backend::OperationResult::Applied {
        observed: retry, ..
    } = retry
    else {
        panic!("identical retry should remain applied");
    };
    assert_eq!(retry.status, GeometryStatus::Applied, "{retry:?}");
    assert_eq!(retry.effective, target);

    // Request a valid 100x100 client below the fixture's declared minimum.
    let extents = snapshot
        .windows
        .iter()
        .find(|info| info.window == target_id)
        .unwrap()
        .extents
        .expect("xfwm4 always reports frame extents");
    let tiny = Rect::new(
        0,
        0,
        extents.left + extents.right + 100,
        extents.top + extents.bottom + 100,
    )
    .expect("valid, non-empty target");
    let result = geometry.request(target_id, tiny).expect("geometry request");
    assert!(result.is_pending(), "{result:?}");
    let clamped = reconciled(target_id);
    assert_eq!(
        clamped.status,
        GeometryStatus::Clamped,
        "a request below WM_NORMAL_HINTS must be clamped: {clamped:?}"
    );
    let result = geometry.request(target_id, tiny).expect("clamped retry");
    let tessera_backend::OperationResult::Partial {
        observed: Some(clamped_retry),
        detail: tessera_backend::DiagnosticCode::IncompleteObservation,
    } = result
    else {
        panic!("suppressed retry should retain partial observation: {result:?}");
    };
    assert_eq!(
        clamped_retry.status,
        GeometryStatus::Suppressed,
        "{clamped_retry:?}"
    );
    assert_eq!(clamped_retry.effective, clamped.effective);

    // Observation events are drained without inventing a window manager role.
    let _ = session.events().expect("events");
}

/// The inspection facet reports the `_NET_WM_PID` a client published, which
/// the rule editors use to leave Tessera's own windows out.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_inspection_reads_the_pid_a_client_published() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = Fixture::new();
    let pid_atom = fixture
        .connection
        .intern_atom(false, b"_NET_WM_PID")
        .expect("intern atom")
        .reply()
        .expect("intern atom reply")
        .atom;
    fixture
        .connection
        .change_property32(
            PropMode::REPLACE,
            fixture.windows[0],
            pid_atom,
            AtomEnum::CARDINAL,
            &[4242],
        )
        .expect("set _NET_WM_PID");
    fixture.connection.sync().expect("sync");
    let session = select_xfwm4();
    let pids = || {
        session
            .inspection()
            .expect("Xfwm4 inspects")
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Redacted,
                },
                &tessera_core::rules::WindowRuleSet::default(),
            )
            .expect("inspect windows")
            .into_iter()
            .filter(|window| fixture.windows.iter().any(|id| u64::from(*id) == window.id))
            .map(|window| (window.id, window.pid))
            .collect::<Vec<_>>()
    };
    assert!(
        wait_for(common::DEADLINE, || pids().len() == 2),
        "Xfwm4 never managed the fixture windows"
    );
    let pids = pids();
    assert!(
        pids.contains(&(u64::from(fixture.windows[0]), Some(4242))),
        "{pids:?}"
    );
    assert!(
        pids.contains(&(u64::from(fixture.windows[1]), None)),
        "{pids:?}"
    );
}
