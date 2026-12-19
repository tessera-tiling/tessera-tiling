// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! `WindowBackground::set_opaque_background` on a live xfwm4 without a compositor: a window
//! that never paints, given its background before the map, shows that colour from the first
//! frame the manager shows it, never the black the reparent leaves behind a window created
//! without a background (what GDK does). The change cannot be read back from X11, so the
//! answer is `Partial` with `IncompleteObservation`; the screen is the observation.

use std::time::{Duration, Instant};

use crate::common;

use common::wait_for;
use tessera_backend::{BackendError, DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::contract::OPAQUE_BACKGROUND;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, ImageFormat, MapState, PropMode, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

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
    connection.flush().expect("flush");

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

    connection.map_window(window).expect("map");
    connection.flush().expect("flush");

    // The window is shown once its frame is: the client is viewable inside a parent that is
    // not the root.
    let shown = |connection: &x11rb::rust_connection::RustConnection| -> bool {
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
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut frames = 0;
    while Instant::now() < deadline {
        let image = connection
            .get_image(
                ImageFormat::Z_PIXMAP,
                root,
                origin.dst_x,
                origin.dst_y,
                width,
                height,
                !0,
            )
            .expect("get image")
            .reply()
            .expect("image reply");
        // 24-bit depth on a 32-bit pixel: blue, green, red, pad.
        for (n, pixel) in image.data.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(
                [pixel[2], pixel[1], pixel[0]],
                OPAQUE_BACKGROUND,
                "frame {frames}: pixel {n} is not the requested background"
            );
        }
        frames += 1;
    }
    assert!(frames > 0, "no frame was captured");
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
