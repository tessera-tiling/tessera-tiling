// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The settle of a frame request answers the frame the
//! window ends at, never the first frame change.
//!
//! A reparenting window manager moves the frame and resizes the client with
//! separate requests, and a client may resize itself afterwards, so the first
//! change seen after a request can be an intermediate frame on its way to the
//! target. `GeometryController::settle` therefore completes only when the frame
//! equals the requested one or the settle deadline passes; the synchronous
//! `request` no longer polls, it answers pending and leaves the answer to
//! that settle. Run through the `all` live session.

use crate::common;

use std::time::{Duration, Instant};

use tessera_backend::{BackendEvent, GeometryStatus, WindowId};
use tessera_backend_x11::client::controller::{GeometryController, XSession};
use tessera_backend_x11::xfwm4::ewmh::{Atoms, client_frame};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, CreateWindowAux, WindowClass};
use x11rb::rust_connection::RustConnection;

/// One round trip: every request sent before it was applied by the server.
fn sync(connection: &RustConnection) {
    connection
        .get_input_focus()
        .expect("round trip")
        .reply()
        .expect("round trip reply");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_move_before_the_resize_is_not_the_answer() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let display = common::display();
    let (tessera, screen) = x11rb::connect(Some(&display)).expect("the private display");
    let root = tessera.setup().roots[screen].root;
    let atoms = Atoms::intern(&tessera).expect("atoms");
    // The window manager: another client, which applies the request in two
    // steps. The window is override-redirect, so the live xfwm4 of the test
    // display leaves it (and the `_NET_MOVERESIZE_WINDOW` sent for it) alone.
    let (manager, _) = x11rb::connect(Some(&display)).expect("the private display");
    let window = manager.generate_id().expect("window id");
    manager
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            100,
            100,
            600,
            500,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().override_redirect(1),
        )
        .expect("create the window");
    manager.map_window(window).expect("map the window");
    sync(&manager);

    let id = WindowId::new(u64::from(window));
    let target = Rect::new(300, 200, 400, 300).unwrap();
    let mut controller = GeometryController::default();
    let immediate = controller
        .submit(
            XSession {
                connection: &tessera,
                root,
                atoms: &atoms,
            },
            window,
            id,
            target,
            Instant::now(),
        )
        .expect("the request is sent");
    assert_eq!(
        immediate, None,
        "precondition: the request awaits the manager"
    );

    // Step one: the frame reaches the target origin; the size follows.
    manager
        .configure_window(window, &ConfigureWindowAux::new().x(300).y(200))
        .expect("move");
    sync(&manager);
    let mut outcomes = controller
        .settle(&tessera, root, &atoms, Instant::now())
        .expect("settle after the move");
    // Step two: the size reaches the target, well inside the deadline.
    manager
        .configure_window(window, &ConfigureWindowAux::new().width(400).height(300))
        .expect("resize");
    sync(&manager);
    common::wait_until(
        "the resized frame to reach the server",
        common::DEADLINE,
        || client_frame(&tessera, &tessera, root, window, &atoms).expect("frame read"),
        |frame| *frame == Some(target),
    );
    outcomes.extend(
        controller
            .settle(&tessera, root, &atoms, Instant::now())
            .expect("settle after the resize"),
    );
    let _ = manager.destroy_window(window);
    let _ = manager.flush();

    let answers: Vec<(GeometryStatus, Rect)> = outcomes
        .iter()
        .map(|outcome| (outcome.status, outcome.effective))
        .collect();
    assert_eq!(
        answers,
        vec![(GeometryStatus::Applied, target)],
        "the window ended at {target:?}; the settle answered {outcomes:?}"
    );
}

/// The same race against the live xfwm4 of the test display. Each request
/// changes origin and size, and is settled the way the drain settles it: on
/// the first read after the request, which in the app runs as soon as the
/// frame's first `ConfigureNotify` wakes the loop.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_xfwm4_answers_the_frame_the_window_ends_at() {
    const ROUNDS: usize = 40;
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let display = common::display();
    let (tessera, screen) = x11rb::connect(Some(&display)).expect("the private display");
    let root = tessera.setup().roots[screen].root;
    let atoms = Atoms::intern(&tessera).expect("atoms");
    let (client, _) = x11rb::connect(Some(&display)).expect("the private display");
    let window = client.generate_id().expect("window id");
    client
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            100,
            100,
            600,
            500,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create the window");
    client.map_window(window).expect("map the window");
    client.flush().expect("flush");
    let frame_of = || client_frame(&tessera, &tessera, root, window, &atoms).expect("frame read");
    common::wait_until(
        "xfwm4 to manage the window",
        common::DEADLINE,
        frame_of,
        Option::is_some,
    );

    let id = WindowId::new(u64::from(window));
    let targets = [
        Rect::new(10, 10, 700, 500).unwrap(),
        Rect::new(300, 200, 400, 300).unwrap(),
        Rect::new(50, 400, 900, 200).unwrap(),
        Rect::new(500, 20, 300, 600).unwrap(),
    ];
    let mut controller = GeometryController::default();
    let mut wrong = Vec::new();
    for round in 0..ROUNDS {
        let target = targets[round % targets.len()];
        let immediate = controller
            .submit(
                XSession {
                    connection: &tessera,
                    root,
                    atoms: &atoms,
                },
                window,
                id,
                target,
                Instant::now(),
            )
            .expect("the request is sent");
        let answer = immediate.unwrap_or_else(|| {
            let deadline = Instant::now() + Duration::from_secs(1);
            loop {
                let settled = controller
                    .settle(&tessera, root, &atoms, Instant::now())
                    .expect("settle");
                if let Some(&outcome) = settled.first() {
                    break outcome;
                }
                assert!(Instant::now() < deadline, "no answer for {target:?}");
            }
        });
        // xfwm4 has handled every event of the request: the window has ended.
        common::xfwm4_has_caught_up(&client, root, window);
        let ended = frame_of().expect("the window is still managed");
        if answer.effective != ended {
            wrong.push((answer.status, answer.effective, ended));
        }
    }
    let _ = client.destroy_window(window);
    let _ = client.flush();

    assert!(
        wrong.is_empty(),
        "{} of {ROUNDS} settles answered a frame the window did not end at \
         (status, answered, ended): {wrong:?}",
        wrong.len()
    );
}

/// xfwm4 clamps Tessera's request to the client's minimum size while a mouse
/// button is held elsewhere on the screen. The clamped frame answers the
/// request in flight: the session reports neither a drag nor a mouse resize.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn own_clamped_answer_under_pressed_button_is_not_a_drag_live() {
    const TEST: &str = "own_clamped_answer_under_pressed_button_is_not_a_drag_live";
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::pick::xdotool_available(TEST) {
        return;
    }
    let session = common::select_xfwm4();
    let fixture = common::live_window::LiveWindow::builder(b"tessera-own-clamp")
        .min_size(400, 300)
        .map();
    let id = fixture.id();
    common::wait_for_window_in_snapshot(session.driver(), id);
    let target = Rect::new(20, 20, 200, 150).unwrap();

    // The press lands on the root, away from the window and its target.
    let pressed = |arguments: &[&str]| {
        let status = common::pick::xdotool(arguments)
            .wait()
            .expect("xdotool runs");
        assert!(status.success(), "xdotool {arguments:?}: {status}");
    };
    pressed(&["mousemove", "900", "700", "mousedown", "1"]);
    let _release = std::mem::DropGuard::new((), |()| pressed(&["mouseup", "1"]));

    let geometry = session.geometry_request().expect("geometry request");
    geometry.request(id, target).expect("the request is sent");
    let mut events = Vec::new();
    let outcome = common::wait_until(
        "the clamped answer to the request",
        common::DEADLINE,
        || {
            let drained = session.events().expect("events");
            let outcome = drained.iter().find_map(|event| match event {
                BackendEvent::GeometryReconciled(outcome) if outcome.window == id => Some(*outcome),
                _ => None,
            });
            events.extend(drained);
            outcome
        },
        Option::is_some,
    )
    .expect("the request is answered");
    assert_eq!(outcome.status, GeometryStatus::Clamped, "{outcome:?}");
    common::xfwm4_has_caught_up(&fixture.connection, fixture.root, fixture.window);
    events.extend(session.events().expect("events"));

    let mouse: Vec<&BackendEvent> = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                BackendEvent::WindowDragged { .. }
                    | BackendEvent::WindowDropped { .. }
                    | BackendEvent::WindowResizedByMouse { .. }
            )
        })
        .collect();
    assert!(
        mouse.is_empty(),
        "the clamped answer to Tessera's own request was read as the user's: {mouse:?}"
    );
}
