// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Runs the shared semantic contract against the production `Xfwm4Session`.
//!
//! `tessera_backend_test_support::contract` states the contract once per facet. This test
//! instantiates it against the real adapter, not against a stub: it creates the
//! fixture windows the contract needs and drives every facet the adapter
//! advertises, on the display the live-session harness prepared for it.
//!
//! Requires the `all` profile (the `all` live session runs `cargo test ...`): the
//! shortcut operations go through xfconf on that profile's private D-Bus session.
//! Outside it the test prints `UNRUN` and returns, so it never reports a pass.

use crate::common;

use common::live_window::{intern, wm_state};

use std::mem::DropGuard;
use std::os::fd::BorrowedFd;
use std::process::{Command, Stdio};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::{Availability, BackendError, BackendOperation, DegradedReason, WindowId};
use tessera_backend_test_support::contract::{ContractSubject, declaration_mismatches};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

fn binary_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

fn create_window(connection: &RustConnection, root: Window) -> Window {
    let screen = &connection.setup().roots[0];
    let window = connection.generate_id().expect("window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            400,
            300,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().background_pixel(screen.white_pixel),
        )
        .expect("create fixture window");
    window
}

/// Whether the session's descriptor is readable right now.
fn readable_now(fd: BorrowedFd<'_>) -> bool {
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    poll(&mut fds, Some(&zero)).is_ok_and(|ready| ready == 1)
}

/// Marks `window` as drawing its own title bar (`_GTK_FRAME_EXTENTS`), which
/// Xfwm4 cannot undecorate: the adapter must refuse it.
fn mark_client_side(connection: &RustConnection, window: Window) {
    let atom = connection
        .intern_atom(false, b"_GTK_FRAME_EXTENTS")
        .expect("intern")
        .reply()
        .expect("atom")
        .atom;
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            atom,
            AtomEnum::CARDINAL,
            &[10, 10, 10, 10],
        )
        .expect("_GTK_FRAME_EXTENTS");
}

fn wait_for<T: std::fmt::Debug>(what: &str, observed: impl FnMut() -> Option<T>) -> T {
    common::wait_until(what, common::DEADLINE, observed, Option::is_some)
        .expect("wait_until returned a satisfied observation")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfwm4_session_passes_the_shared_semantic_contract() {
    if !common::require_profile("xfwm4_semantic_contract", &["all"]) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let _shortcut_guard = seed_xfconf_shortcut();
    let xfconf_available = binary_available("xfconf-query");
    assert!(
        tessera_backend_x11::registry().select(None).is_ok(),
        "the all live session must start Xfwm4 on the private display"
    );
    let (connection, _) = common::connect();
    let root = connection.setup().roots[0].root;
    let first = create_window(&connection, root);
    let second = create_window(&connection, root);
    let client_side = create_window(&connection, root);
    mark_client_side(&connection, client_side);
    connection.map_window(first).expect("map fixture window");
    connection.map_window(second).expect("map fixture window");
    connection
        .map_window(client_side)
        .expect("map fixture window");
    connection.flush().expect("flush fixture windows");

    // A window the window manager never managed: it is destroyed before Xfwm4
    // can map it, so its identifier stays invalid for the whole run.
    let gone = create_window(&connection, root);
    connection
        .destroy_window(gone)
        .expect("destroy the unmanaged fixture window");
    connection.flush().expect("flush the destroyed window");

    let managed = wait_for("Xfwm4 manages both fixture windows", || {
        let snapshot = tessera_backend_x11::registry()
            .select(None)
            .ok()?
            .snapshot()
            .ok()?;
        let ids: Vec<WindowId> = snapshot.windows.iter().map(|info| info.window).collect();
        [first, second, client_side]
            .iter()
            .all(|window| ids.contains(&WindowId::new(u64::from(*window))))
            .then_some(snapshot)
    });

    let window = snapshot_window_id(managed.windows.as_slice(), first);
    let backend = tessera_backend_x11::registry()
        .select(None)
        .expect("Xfwm4 serves this display");
    assert_eq!(
        backend.screen_space(),
        tessera_backend::ScreenSpace::Root,
        "Xfwm4 reports root-window coordinates"
    );

    for operation in BackendOperation::ALL {
        assert!(
            backend.capabilities().is_available(operation),
            "Xfwm4 must declare {operation}: {:?}",
            backend.capabilities().availability(operation)
        );
    }
    if !xfconf_available {
        assert!(matches!(
            backend
                .capabilities()
                .availability(BackendOperation::GlobalHotkeyRegister),
            Availability::Degraded(DegradedReason::ShortcutInventoryUnreadable)
        ));
    }

    // The session declares exactly the operations it hands out, including
    // shortcut operations.
    assert_eq!(
        declaration_mismatches(backend.capabilities().operations(), backend.driver()),
        Vec::<String>::new(),
        "Xfwm4Session declares and exposes different operations"
    );
    let subject = ContractSubject::from_driver(backend.driver()).with_readiness(readable_now);
    for operation in BackendOperation::ALL {
        assert!(
            subject.implements(operation),
            "an advertised operation must be exposed by the driver: {operation}"
        );
    }
    // The shared semantic cases run in `backend_conformance.rs` (the kit's Steady scenario).

    // The shared contract only checks that `WindowMaximize` is answered `Applied`:
    // the inventory carries no maximized state. Prove the adapter's maximize path
    // really drives Xfwm4, by watching `_NET_WM_STATE` change.
    let maximize = subject
        .window_maximize
        .expect("the driver exposes the maximize facet");
    let horz = intern(&connection, "_NET_WM_STATE_MAXIMIZED_HORZ");
    let vert = intern(&connection, "_NET_WM_STATE_MAXIMIZED_VERT");
    maximize
        .maximize_window(window)
        .expect("Xfwm4 maximizes the fixture window");
    wait_for("Xfwm4 sets both maximized states", || {
        let states = wm_state(&connection, first);
        (states.contains(&horz) && states.contains(&vert)).then_some(states)
    });
    maximize
        .unmaximize(window)
        .expect("Xfwm4 un-maximizes the fixture window");
    wait_for("Xfwm4 clears the maximized states", || {
        let states = wm_state(&connection, first);
        (!states.contains(&horz) && !states.contains(&vert)).then_some(states)
    });
}

fn snapshot_window_id(windows: &[tessera_backend::WindowInfo], raw: Window) -> WindowId {
    let expected = WindowId::new(u64::from(raw));
    windows
        .iter()
        .find(|info| info.window == expected)
        .map(|info| info.window)
        .expect("the fixture window is part of the managed inventory")
}

/// Seeds the `<Primary><Alt>t` shortcut when `xfconf-query` is there and the
/// shortcut is not; the guard removes what it seeded on drop.
fn seed_xfconf_shortcut() -> DropGuard<bool, impl FnOnce(bool)> {
    let seeded = binary_available("xfconf-query") && {
        let already_existed = Command::new("xfconf-query")
            .args([
                "-c",
                "xfce4-keyboard-shortcuts",
                "-p",
                "/commands/custom/<Primary><Alt>t",
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !already_existed {
            let status = Command::new("xfconf-query")
                .args([
                    "-c",
                    "xfce4-keyboard-shortcuts",
                    "--create",
                    "-t",
                    "string",
                    "-p",
                    "/commands/custom/<Primary><Alt>t",
                    "-s",
                    "exo-open --launch TerminalEmulator",
                ])
                .status();
            assert!(
                status.is_ok_and(|s| s.success()),
                "failed to seed /commands/custom/<Primary><Alt>t via xfconf-query"
            );
        }
        !already_existed
    };
    DropGuard::new(seeded, |seeded| {
        if seeded {
            let _ = Command::new("xfconf-query")
                .args([
                    "-c",
                    "xfce4-keyboard-shortcuts",
                    "-p",
                    "/commands/custom/<Primary><Alt>t",
                    "-r",
                ])
                .status();
        }
    })
}

/// Reading a property on a destroyed window must map `BadWindow`
/// to `BackendError::WindowGone`, not fatal `BackendError::Protocol`. Callers
/// like `clear_maximized`, `request_maximized` and `WindowMaximize` facets
/// rely on this mapping to distinguish a dead window from an X11 failure.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn reading_a_property_on_a_destroyed_window_reports_window_gone() {
    let Some((connection, screen_num)) =
        common::connect_or_unrun("reading_a_property_on_a_destroyed_window_reports_window_gone")
    else {
        return;
    };
    let Some(_guard) = common::live_or_unrun() else {
        return;
    };
    let root = connection.setup().roots[screen_num].root;
    let atoms = tessera_backend_x11::xfwm4::ewmh::Atoms::intern(&connection).expect("atoms");

    let dead = connection.generate_id().expect("dead window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            dead,
            root,
            0,
            0,
            100,
            100,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create dead window");
    connection
        .destroy_window(dead)
        .expect("destroy dead window");
    connection.flush().expect("flush dead window");

    let result =
        tessera_backend_x11::xfwm4::ewmh::read_property(&connection, dead, atoms.net_wm_state);
    let expected_id = WindowId::new(u64::from(dead));
    assert!(
        matches!(result, Err(BackendError::WindowGone { window }) if window == expected_id),
        "expected WindowGone({expected_id:?}), got {result:?}"
    );

    let clear_result =
        tessera_backend_x11::xfwm4::ewmh::clear_maximized(&connection, root, dead, &atoms);
    assert!(
        matches!(clear_result, Err(BackendError::WindowGone { window }) if window == expected_id),
        "expected clear_maximized to return WindowGone({expected_id:?}), got {clear_result:?}"
    );
}
