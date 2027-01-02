// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! `WindowBackground::set_opaque_background` on a live xfwm4: a window
//! that never paints, given its background before the map, shows that colour from the first
//! frame the manager shows it, never the black the reparent leaves behind a window created
//! without a background (what GDK does). The change cannot be read back from X11, so the
//! answer is `Partial` with `IncompleteObservation`; the screen is the observation.
//!
//! A compositing xfwm4 draws the window some time after the server calls it viewable. Until
//! then the screen still holds the desktop, which is no frame of the window.

use std::time::{Duration, Instant};

use crate::common;

use common::wait_for;
use tessera_backend::{BackendError, DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::contract::OPAQUE_BACKGROUND;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::damage::{ConnectionExt as _, ReportLevel};
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, ImageFormat, MapState, PropMode, Rectangle, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// The pixels the screen shows in `area`, four bytes each.
fn screen(connection: &RustConnection, root: Window, area: Rectangle) -> Vec<u8> {
    connection
        .get_image(
            ImageFormat::Z_PIXMAP,
            root,
            area.x,
            area.y,
            area.width,
            area.height,
            !0,
        )
        .expect("get image")
        .reply()
        .expect("image reply")
        .data
}

/// Whether the server reported drawing inside `area` since the last call.
fn drawn_in(connection: &RustConnection, area: Rectangle) -> bool {
    let overlaps = |a: i16, a_len: u16, b: i16, b_len: u16| {
        i32::from(a) < i32::from(b) + i32::from(b_len)
            && i32::from(b) < i32::from(a) + i32::from(a_len)
    };
    let mut drawn = false;
    while let Some(event) = connection.poll_for_event().expect("X events") {
        if let Event::DamageNotify(damage) = event {
            let hit = damage.area;
            drawn |= overlaps(hit.x, hit.width, area.x, area.width)
                && overlaps(hit.y, hit.height, area.y, area.height);
        }
    }
    drawn
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_first_frame_the_manager_shows_has_the_requested_background() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (connection, screen_num) = common::connect();
    let root = connection.setup().roots[screen_num].root;
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let background = session
        .window_background()
        .expect("window background facet");

    // Reports every drawing on the screen from before the map on, so no first frame is missed.
    connection
        .damage_query_version(1, 1)
        .expect("query the Damage extension")
        .reply()
        .expect("the server has the Damage extension");
    let damage = connection.generate_id().expect("damage id");
    connection
        .damage_create(damage, root, ReportLevel::RAW_RECTANGLES)
        .expect("watch the screen")
        .check()
        .expect("the server reports drawing on the screen");

    // Created like GDK creates the HUD: no background, never painted by the client.
    let window = connection.generate_id().expect("window id");
    let (width, height) = (300u16, 200u16);
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            150,
            150,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create window");
    connection
        .change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"tessera-hud-background-live",
        )
        .expect("set WM_NAME");
    // The backend has a connection of its own: the server must know the window before it asks.
    connection.sync().expect("sync");

    let outcome = background
        .set_opaque_background(WindowId::new(u64::from(window)), OPAQUE_BACKGROUND)
        .expect("the server accepts the background");
    assert!(
        matches!(
            outcome,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation
            }
        ),
        "an unobservable change must not be Applied: {outcome:?}"
    );

    // The manager chooses the place, so the whole screen is kept.
    let size = connection
        .get_geometry(root)
        .expect("screen size")
        .reply()
        .expect("screen size reply");
    let whole = Rectangle {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
    };
    let desktop = screen(&connection, root, whole);

    connection.map_window(window).expect("map");
    connection.flush().expect("flush");

    // The window is shown once its frame is: the client is viewable inside a parent that is
    // not the root.
    let shown = |connection: &RustConnection| -> bool {
        let Ok(tree) = connection.query_tree(window).map(|c| c.reply()) else {
            return false;
        };
        let Ok(tree) = tree else { return false };
        let viewable = |id| {
            connection
                .get_window_attributes(id)
                .ok()
                .and_then(|c| c.reply().ok())
                .is_some_and(|a| a.map_state == MapState::VIEWABLE)
        };
        tree.parent != root && viewable(window) && viewable(tree.parent)
    };
    assert!(
        wait_for(common::DEADLINE, || shown(&connection)),
        "xfwm4 never showed the window"
    );

    let origin = connection
        .translate_coordinates(window, root, 0, 0)
        .expect("translate")
        .reply()
        .expect("translate reply");
    let area = Rectangle {
        x: origin.dst_x,
        y: origin.dst_y,
        width,
        height,
    };
    let left = usize::try_from(area.x).expect("the window is on the screen") * 4;
    let top = usize::try_from(area.y).expect("the window is on the screen");
    let desktop: Vec<u8> = desktop
        .chunks_exact(usize::from(whole.width) * 4)
        .skip(top)
        .take(usize::from(height))
        .flat_map(|row| &row[left..left + usize::from(width) * 4])
        .copied()
        .collect();

    // Any other picture than the desktop is a frame of the window, whatever its colour.
    let mut picture = Vec::new();
    assert!(
        wait_for(common::DEADLINE, || {
            drawn_in(&connection, area) && {
                picture = screen(&connection, root, area);
                picture != desktop
            }
        }),
        "the window never appeared on the screen"
    );

    let deadline = Instant::now() + Duration::from_millis(500);
    let mut frames = 0;
    loop {
        // 24-bit depth on a 32-bit pixel: blue, green, red, pad.
        for (n, pixel) in picture.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(
                [pixel[2], pixel[1], pixel[0]],
                OPAQUE_BACKGROUND,
                "frame {frames}: pixel {n} is not the requested background"
            );
        }
        if Instant::now() >= deadline {
            break;
        }
        frames += 1;
        picture = screen(&connection, root, area);
    }
    let _ = connection.destroy_window(window);
    let _ = connection.flush();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_that_does_not_exist_is_gone_not_a_success() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let background = session
        .window_background()
        .expect("window background facet");
    let missing = WindowId::new(0x7fff_fff0);
    assert_eq!(
        background
            .set_opaque_background(missing, OPAQUE_BACKGROUND)
            .unwrap_err(),
        BackendError::WindowGone { window: missing }
    );
}
