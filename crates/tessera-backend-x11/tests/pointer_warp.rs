// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::os::unix::net::UnixStream;

use tessera_backend::{BackendError, WindowId};
use tessera_backend_x11::client::controller::{GeometryController, calculate_warp_coordinates};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Screen, Setup};
use x11rb::rust_connection::{DefaultStream, RustConnection};

/// Root window advertised by the mock connection.
const MOCK_ROOT: u32 = 0x0000_0100;

/// Builds a connection that is never attached to a real X server.
///
/// The warp path validates the window id and the destination coordinates
/// before any request reaches the wire, so a socket pair plus a synthetic
/// setup is enough to drive the real API (`warp_pointer_with_connection`)
/// without an X session.
fn mock_connection() -> RustConnection {
    let (client, _server) = UnixStream::pair().expect("unix socket pair");
    let (stream, _peer) = DefaultStream::from_unix_stream(client).expect("default stream");

    let screen = Screen {
        root: MOCK_ROOT,
        ..Default::default()
    };
    let setup = Setup {
        resource_id_base: 0x0040_0000,
        resource_id_mask: 0x001f_ffff,
        roots: vec![screen],
        ..Default::default()
    };

    RustConnection::for_connected_stream(stream, setup).expect("mock X11 connection")
}

#[test]
fn test_pointer_warp_targets_frame_center() {
    // (x, y, w, h) -> expected (cx, cy); integer halving, no overflow at i32::MIN.
    let cases = [
        (
            "monitor left of origin",
            (-1920, 100, 1920, 1080),
            (-960, 640),
        ),
        ("zero origin", (0, 0, 1920, 1080), (960, 540)),
        ("positive origin", (1920, 200, 1280, 720), (2560, 560)),
        ("negative x", (-1920, 0, 1920, 1080), (-960, 540)),
        ("negative y", (0, -1080, 1920, 1080), (960, -540)),
        (
            "negative x and y",
            (-2560, -1440, 2560, 1440),
            (-1280, -720),
        ),
        ("odd dimensions", (-501, 101, 1001, 501), (-1, 351)),
        (
            "extreme origin",
            (i32::MIN, i32::MIN, 100, 100),
            (i32::MIN + 50, i32::MIN + 50),
        ),
    ];
    for (name, (x, y, w, h), expected) in cases {
        let frame = Rect::new(x, y, w, h).unwrap();
        assert_eq!(
            calculate_warp_coordinates(frame),
            (i64::from(expected.0), i64::from(expected.1)),
            "{name}"
        );
    }
}

#[test]
fn test_warp_pointer_with_connection_invalid_window_id() {
    let controller = GeometryController::default();
    let connection = mock_connection();
    let frame = Rect::new(0, 0, 100, 100).unwrap();
    let invalid_id = WindowId::new(u64::MAX);

    let result = controller.warp_pointer_with_connection(
        &connection,
        connection.setup().roots[0].root,
        invalid_id,
        frame,
    );
    assert!(matches!(result, Err(BackendError::WindowGone { window }) if window == invalid_id));
}

#[test]
fn test_warp_pointer_with_connection_reports_unencodable_coordinates() {
    let controller = GeometryController::default();
    let connection = mock_connection();
    let window = WindowId::new(42);
    // X11 encodes the warp destination as i16, so this centre is out of range.
    let frame = Rect::new(-40_000, 0, 100, 100).unwrap();

    let result = controller.warp_pointer_with_connection(
        &connection,
        connection.setup().roots[0].root,
        window,
        frame,
    );
    // The real API must name the failure instead of reporting a success.
    assert!(
        matches!(result, Err(BackendError::Malformed { property, .. }) if property == "warp pointer x coordinate"),
        "the warp path must fail explicitly instead of pretending success"
    );
}

#[test]
fn test_warp_pointer_with_connection_reaches_the_server_instead_of_answering_unsupported() {
    let controller = GeometryController::default();
    let connection = mock_connection();
    let window = WindowId::new(42);
    let frame = Rect::new(0, 0, 100, 100).unwrap();

    let result = controller.warp_pointer_with_connection(
        &connection,
        connection.setup().roots[0].root,
        window,
        frame,
    );
    // The warp path talks to the X server: it never short-circuits with
    // "unsupported" and it never reports a success it did not perform.
    assert!(
        !matches!(result, Ok(())),
        "the warp must not report success without the server"
    );
    assert!(
        !matches!(result, Err(BackendError::UnsupportedOperation { .. })),
        "the warp must not be reported as an unsupported capability"
    );
    // Every failure of the request itself is reported as a protocol error.
    assert!(
        matches!(result, Err(BackendError::Protocol { .. })),
        "the warp must reach the X server instead of being answered locally"
    );
}
