// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! EWMH workspace and sticky operation contract verification for Xfwm4.
//!
//! Validates:
//! 1. `WorkspaceActivation::activate` transitions between workspaces returning
//!    `OperationResult::Applied` with `WorkspaceActivationOutcome::Executed`, and returns
//!    `WorkspaceActivationOutcome::NoOp` when re-requesting the already-active workspace.
//!    Restores the original active desktop on drop.
//! 2. `WindowWorkspaceMove::move_window_to` moves a managed window to a target workspace
//!    returning `OperationResult::Applied` with `WindowWorkspaceMoveOutcome::Executed` and
//!    verifies wire `_NET_WM_DESKTOP`.
//! 3. `WindowSticky::set_window_sticky` executes the atomic transition cycle:
//!    `false -> true (Executed) -> true (NoOp) -> false (Executed) -> false (NoOp)`,
//!    verifying both adapter state and wire `_NET_WM_DESKTOP` / `_NET_WM_STATE`.

use std::mem::DropGuard;
use tessera_core::WorkspaceId;
use tessera_core::observed::WindowMembership;

use crate::common;

use tessera_backend::{
    BackendError, WindowId, WindowStickyOutcome, WindowWorkspaceMoveOutcome, WorkspaceActivation,
    WorkspaceActivationOutcome,
};
use tessera_backend_x11::xfwm4::ewmh::ALL_DESKTOPS;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

/// The fixture window of these tests.
fn single_window(title: &[u8]) -> LiveWindow {
    LiveWindow::builder(title)
        .at(100, 100)
        .size(320, 240)
        .min_size(200, 150)
        .map()
}

/// Activates `original` again on drop, so the test leaves the active workspace as it found it.
fn restore_active_desktop(
    activator: &dyn WorkspaceActivation,
    original: WorkspaceId,
) -> DropGuard<WorkspaceId, impl FnOnce(WorkspaceId)> {
    DropGuard::new(original, |original| {
        let _ = activator.activate(original);
    })
}

use common::live_window::{LiveWindow, intern, wm_state};
use common::wait_for;

fn read_net_wm_desktop(connection: &RustConnection, window: Window) -> Option<u32> {
    let atom = connection
        .intern_atom(false, b"_NET_WM_DESKTOP")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let reply = connection
        .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    reply.value32()?.next()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_workspace_activation_executed_and_noop_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");

    let enumeration = session
        .workspace_enumeration()
        .expect("workspace enumeration facet must exist");
    let activation = session
        .workspace_activation()
        .expect("workspace activation facet must exist");

    let original = enumeration.active().expect("read active workspace");
    let workspaces = enumeration.workspaces().expect("enumerate workspaces");
    assert!(
        workspaces.len() >= 2,
        "contract requires at least two workspaces, found {}",
        workspaces.len()
    );

    let _restorer = restore_active_desktop(activation, original);

    let target = workspaces
        .iter()
        .copied()
        .find(|&ws| ws != original)
        .expect("target workspace differing from original");

    for (step, to) in [("activate target", target), ("activate original", original)] {
        let _first = common::assert_executed_then_noop(
            step,
            activation.activate(to).expect("activation must succeed"),
            |observed| matches!(observed, WorkspaceActivationOutcome::Executed { workspace } if *workspace == to),
            || enumeration.active().ok() == Some(to),
            || activation.activate(to).expect("re-activation must succeed"),
            |observed| matches!(observed, WorkspaceActivationOutcome::NoOp { workspace } if *workspace == to),
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_window_workspace_move_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let enumeration = session
        .workspace_enumeration()
        .expect("workspace enumeration facet must exist");
    let mover = session
        .window_workspace_move()
        .expect("window workspace move facet must exist");

    let fixture = single_window(b"tessera-ws-move-contract");
    let window_id = fixture.id();
    let raw_win = fixture.window;

    assert!(
        wait_for(common::DEADLINE, || {
            session
                .snapshot()
                .ok()
                .and_then(|s| s.window(window_id).cloned())
                .is_some()
        }),
        "xfwm4 never observed window {raw_win:#x}"
    );

    let workspaces = enumeration.workspaces().expect("enumerate workspaces");
    let WindowMembership::One(initial_ws) = session
        .snapshot()
        .expect("session snapshot")
        .window(window_id)
        .expect("window info")
        .membership
        .clone()
    else {
        panic!("a new window is on one desktop");
    };
    let target = workspaces
        .iter()
        .copied()
        .find(|&ws| ws != initial_ws)
        .expect("differing workspace");

    for (step, to) in [("move to target", target), ("move back", initial_ws)] {
        let _first = common::assert_executed_then_noop(
            step,
            mover
                .move_window_to(window_id, to)
                .expect("move_window_to must not error"),
            |observed| matches!(observed, WindowWorkspaceMoveOutcome::Executed { window, workspace } if *window == window_id && *workspace == to),
            || {
                session.snapshot().is_ok_and(|s| {
                    s.window(window_id)
                        .is_some_and(|info| info.membership == to.into())
                })
            },
            || {
                mover
                    .move_window_to(window_id, to)
                    .expect("repeat move must not error")
            },
            |observed| matches!(observed, WindowWorkspaceMoveOutcome::NoOp { window, workspace } if *window == window_id && *workspace == to),
        );
        assert_eq!(
            read_net_wm_desktop(&fixture.connection, raw_win),
            Some(to.raw()),
            "{step}: wire _NET_WM_DESKTOP must match the target workspace"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_window_sticky_atomic_transition_cycle_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let sticky_facet = session
        .window_sticky()
        .expect("window sticky facet must exist");

    let fixture = single_window(b"tessera-sticky-cycle-contract");
    let window_id = fixture.id();
    let raw_win = fixture.window;

    assert!(
        wait_for(common::DEADLINE, || {
            session
                .snapshot()
                .ok()
                .and_then(|s| s.window(window_id).cloned())
                .is_some()
        }),
        "xfwm4 never observed window {raw_win:#x}"
    );

    let initial = session.snapshot().expect("session snapshot");
    let active_ws = initial.workspace;
    let initial_info = initial.window(window_id).expect("initial window info");
    assert!(
        initial_info.state.sticky.is_known_false(),
        "new window must not start as sticky"
    );

    let net_wm_state_sticky = intern(&fixture.connection, "_NET_WM_STATE_STICKY");
    // false -> true -> false; each step is Executed, then NoOp on the repeat.
    for (step, sticky, desktop) in [
        ("stick", true, ALL_DESKTOPS),
        ("unstick", false, active_ws.raw()),
    ] {
        let _first = common::assert_executed_then_noop(
            step,
            sticky_facet
                .set_window_sticky(window_id, sticky)
                .expect("set_window_sticky must succeed"),
            |observed| matches!(observed, WindowStickyOutcome::Executed { window, sticky: s } if *window == window_id && *s == sticky),
            || {
                session.snapshot().is_ok_and(|s| {
                    s.window(window_id).is_some_and(|info| {
                        // Sticky is every workspace (`All`); unpinned is the active desktop only.
                        info.state.sticky == tessera_core::observed::Observed::Known(sticky)
                            && info.membership
                                == if sticky {
                                    WindowMembership::All
                                } else {
                                    active_ws.into()
                                }
                    })
                })
            },
            || {
                sticky_facet
                    .set_window_sticky(window_id, sticky)
                    .expect("repeat set_window_sticky must succeed")
            },
            |observed| matches!(observed, WindowStickyOutcome::NoOp { window, sticky: s } if *window == window_id && *s == sticky),
        );
        assert_eq!(
            read_net_wm_desktop(&fixture.connection, raw_win),
            Some(desktop),
            "{step}: wire _NET_WM_DESKTOP"
        );
        assert_eq!(
            wm_state(&fixture.connection, raw_win).contains(&net_wm_state_sticky),
            sticky,
            "{step}: wire _NET_WM_STATE sticky"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_set_window_sticky_rejects_unmanaged_window() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let sticky = session
        .window_sticky()
        .expect("window sticky facet must exist");

    let out_of_range = WindowId::new(u64::MAX);
    assert!(matches!(
        sticky.set_window_sticky(out_of_range, true),
        Err(BackendError::WindowGone { window }) if window == out_of_range
    ));

    let unmanaged = WindowId::new(0x0fff_fffe);
    assert!(matches!(
        sticky.set_window_sticky(unmanaged, true),
        Err(BackendError::WindowGone { window }) if window == unmanaged
    ));
}
