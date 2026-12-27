// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 pick test: a click picks the client under the pointer through the picker facet, and a click on the desktop or the panel cancels the pick.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11_pick live_pick::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.

use std::mem::DropGuard;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::common;

use common::live_window::frame_extents_of;
use common::live_window::{LiveWindow, managed_windows, set_atom, wait_until_unmanaged};
use common::pick::{assert_pick_released, begin_pick, pick_end, xdotool, xdotool_available};
use common::{select_xfwm4, wait_for};
use tessera_backend::timing::PICK_TIMEOUT;
use tessera_backend::{BackendEvent, BackendOperation, BackendSession, WindowId};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConfigureWindowAux, ConnectionExt, Window};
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

// `xdotool` on
// the PATH, moves the pointer and clicks:
//
//     the all live session cargo test -p tessera-backend-x11 --test smoke_x11_pick live_pick:: \
//         a_click_on_a_managed_window_resolves_its_client
//
// `TESSERA_LIVE_PICK_WINDOW=<client id>` also activates that managed client and
// picks it, and Escape and the timeout then run with it focused, for example
// with an open Tessera Preferences window.

fn root_window_property(connection: &RustConnection, root: Window, name: &[u8]) -> Vec<Window> {
    let atom = connection
        .intern_atom(false, name)
        .expect("intern atom")
        .reply()
        .expect("intern atom reply")
        .atom;
    connection
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, u32::MAX)
        .expect("get property")
        .reply()
        .expect("get property reply")
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default()
}

/// The centre of `window` in root coordinates, once a running Tessera has
/// stopped moving it.
fn settled_center(connection: &RustConnection, root: Window, window: Window) -> (i16, i16) {
    let read = || {
        let geometry = connection
            .get_geometry(window)
            .expect("get geometry")
            .reply()
            .expect("geometry reply");
        let half = |length: u16| i16::try_from(length / 2).expect("window fits the screen");
        let center = connection
            .translate_coordinates(window, root, half(geometry.width), half(geometry.height))
            .expect("translate coordinates")
            .reply()
            .expect("translate coordinates reply");
        (center.dst_x, center.dst_y)
    };
    let mut last = read();
    let mut stable_reads = 0;
    let deadline = Instant::now() + common::DEADLINE;
    while stable_reads < 3 && Instant::now() < deadline {
        sleep(Duration::from_millis(100));
        let next = read();
        if next == last {
            stable_reads += 1;
        } else {
            stable_reads = 0;
            last = next;
        }
    }
    assert_eq!(stable_reads, 3, "{window:#x} never stopped moving");
    last
}

/// Puts the pointer back where the test found it, on drop.
fn save_pointer(
    connection: &RustConnection,
    root: Window,
) -> DropGuard<(i16, i16), impl FnOnce((i16, i16))> {
    let pointer = connection
        .query_pointer(root)
        .expect("query pointer")
        .reply()
        .expect("query pointer reply");
    DropGuard::new((pointer.root_x, pointer.root_y), move |(x, y)| {
        let _ = connection.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, x, y);
        let _ = connection.sync();
    })
}

/// Clicks at `(x, y)` while the adapter picks and returns how the pick ended.
fn pick_at(
    session: &BackendSession,
    connection: &RustConnection,
    root: Window,
    (x, y): (i16, i16),
) -> Option<BackendEvent> {
    connection
        .warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, x, y)
        .expect("warp pointer");
    connection.sync().expect("sync");
    begin_pick(session);
    let mut click = xdotool(&["click", "1"]);
    let ended = pick_end(session, PICK_TIMEOUT);
    assert!(click.wait().expect("xdotool click").success());
    assert_pick_released();
    ended
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_pick_cursor_has_black_and_white_pixels() {
    use x11rb::protocol::xfixes::ConnectionExt as _;

    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (connection, screen_num) = common::connect();
    connection
        .xfixes_query_version(5, 0)
        .expect("XFixes request")
        .reply()
        .expect("XFixes version");
    let root = connection.setup().roots[screen_num].root;
    let _pointer = save_pointer(&connection, root);
    let session = select_xfwm4();
    begin_pick(&session);
    let image = connection
        .xfixes_get_cursor_image()
        .expect("cursor request")
        .reply()
        .expect("cursor image");
    let visible: Vec<_> = image
        .cursor_image
        .into_iter()
        .filter(|pixel| pixel >> 24 != 0)
        .collect();
    assert!(
        visible.iter().any(|pixel| pixel & 0x00ff_ffff == 0),
        "cursor has black pixels: {visible:x?}"
    );
    assert!(
        visible
            .iter()
            .any(|pixel| pixel & 0x00ff_ffff == 0x00ff_ffff),
        "cursor has white pixels: {visible:x?}"
    );
    session
        .picker()
        .expect("picker")
        .cancel_pick()
        .expect("cancel pick");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_on_a_managed_window_resolves_its_client() {
    if !xdotool_available("a_click_on_a_managed_window_resolves_its_client") {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = Fixture::new();
    let session = select_xfwm4();
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::WindowPick),
        "Xfwm4 declares the picker: {:?}",
        session
            .capabilities()
            .availability(BackendOperation::WindowPick)
    );
    assert!(
        wait_for(common::DEADLINE, || {
            let snapshot = session.snapshot().expect("snapshot");
            fixture
                .ids()
                .iter()
                .all(|id| snapshot.window(*id).is_some())
        }),
        "Xfwm4 never managed the fixture windows"
    );
    let (connection, screen_num) = common::connect();
    let screen = &connection.setup().roots[screen_num];
    let root = screen.root;
    let corner = (
        i16::try_from(screen.width_in_pixels).expect("screen fits") - 2,
        i16::try_from(screen.height_in_pixels).expect("screen fits") - 2,
    );
    let _pointer = save_pointer(&connection, root);
    // Xfwm4 may place both fixture windows at the centre of the screen, one
    // over the other; side by side, each centre shows its own window.
    for (x, &window) in [100, 600].into_iter().zip(&fixture.windows) {
        connection
            .configure_window(window, &ConfigureWindowAux::new().x(x).y(100))
            .expect("move fixture window");
    }
    connection.sync().expect("sync");
    // xfwm4 focuses a new window a few milliseconds after it manages it (the
    // focus change comes back to it as a FocusIn, handled in a later turn of
    // its event loop), and a window made while another is focused is focused
    // after it. The baseline below must not be read before the newest window
    // has the focus, or the focus xfwm4 still owes it reads as the click's.
    let newest = *fixture.windows.last().expect("the fixture has windows");
    assert!(
        wait_for(common::DEADLINE, || {
            root_window_property(&connection, root, b"_NET_ACTIVE_WINDOW").first() == Some(&newest)
        }),
        "xfwm4 never focused the newest fixture window {newest:#x}: {:?}",
        root_window_property(&connection, root, b"_NET_ACTIVE_WINDOW")
    );

    for &window in &fixture.windows {
        let active = root_window_property(&connection, root, b"_NET_ACTIVE_WINDOW");
        let center = settled_center(&connection, root, window);
        let ended = pick_at(&session, &connection, root, center);
        assert_eq!(
            ended,
            Some(BackendEvent::WindowPicked {
                window: WindowId::new(u64::from(window))
            }),
            "a click on {window:#x} picks its client, not the Xfwm4 frame around it"
        );
        // Xfwm4 focuses on click through a passive button grab on the client
        // (xfwm4-4.20.0 `src/focus.c:701-720`); the active grab preempts it.
        // A focus change would come from a click xfwm4 had queued, so assert
        // once it has handled every event queued so far.
        common::xfwm4_has_caught_up(&fixture.connection, root, window);
        assert_eq!(
            root_window_property(&connection, root, b"_NET_ACTIVE_WINDOW"),
            active,
            "the grab keeps the click away from Xfwm4's click-to-focus"
        );
    }

    if let Ok(id) = std::env::var("TESSERA_LIVE_PICK_WINDOW") {
        let window = match id.strip_prefix("0x") {
            Some(hex) => Window::from_str_radix(hex, 16),
            None => id.parse(),
        }
        .expect("TESSERA_LIVE_PICK_WINDOW is a window id");
        let activated = xdotool(&["windowactivate", "--sync", &window.to_string()])
            .wait()
            .expect("xdotool windowactivate");
        assert!(activated.success(), "activate {window:#x}");
        let center = settled_center(&connection, root, window);
        let ended = pick_at(&session, &connection, root, center);
        assert_eq!(
            ended,
            Some(BackendEvent::WindowPicked {
                window: WindowId::new(u64::from(window))
            }),
            "a click on {window:#x} must pick it"
        );
    }

    // A click where no managed client is ends the pick without a window.
    let ended = pick_at(&session, &connection, root, corner);
    assert_eq!(
        ended,
        Some(BackendEvent::PickCancelled),
        "a bare-root click"
    );

    begin_pick(&session);
    // A second start while one runs changes nothing.
    begin_pick(&session);
    let mut escape = xdotool(&["key", "Escape"]);
    let ended = pick_end(&session, PICK_TIMEOUT);
    assert!(escape.wait().expect("xdotool key").success());
    assert_eq!(ended, Some(BackendEvent::PickCancelled), "Escape cancels");
    assert_pick_released();

    begin_pick(&session);
    session
        .picker()
        .expect("Xfwm4 offers the picker")
        .cancel_pick()
        .expect("the pick is cancelled");
    assert_eq!(
        pick_end(&session, Duration::from_secs(1)),
        Some(BackendEvent::PickCancelled),
        "a cancel request is reported like Escape"
    );
    assert_pick_released();

    // The deadline starts inside `begin_pick`, so the clock starts first.
    let started = Instant::now();
    begin_pick(&session);
    let ended = pick_end(&session, PICK_TIMEOUT + Duration::from_secs(2));
    let waited = started.elapsed();
    assert_eq!(
        ended,
        Some(BackendEvent::PickCancelled),
        "no click before the deadline"
    );
    assert!(waited >= PICK_TIMEOUT, "gave up after {waited:?}");
    assert_pick_released();
}

/// A synthetic client window declaring `_NET_WM_WINDOW_TYPE_<kind>`.
/// Destroyed when dropped.
fn synthetic_shell_window(kind: &str, x: i16, y: i16, width: u16, height: u16) -> LiveWindow {
    let title = format!("tessera-synthetic-{kind}");
    let window_type = format!("_NET_WM_WINDOW_TYPE_{kind}");
    LiveWindow::builder(title.as_bytes())
        .at(x, y)
        .size(width, height)
        .no_min_size()
        .before_map(|connection, window| {
            set_atom(connection, window, "_NET_WM_WINDOW_TYPE", &window_type);
        })
        .map()
}

/// The client in `_NET_CLIENT_LIST` whose `_NET_WM_WINDOW_TYPE` is
/// `_NET_WM_WINDOW_TYPE_<kind>`.
fn client_of_type(connection: &RustConnection, root: Window, kind: &str) -> Option<Window> {
    let wanted = format!("_NET_WM_WINDOW_TYPE_{kind}");
    let window_type = connection
        .intern_atom(false, b"_NET_WM_WINDOW_TYPE")
        .expect("intern atom")
        .reply()
        .expect("intern atom reply")
        .atom;
    root_window_property(connection, root, b"_NET_CLIENT_LIST")
        .into_iter()
        .find(|client| {
            connection
                .get_property(false, *client, window_type, AtomEnum::ATOM, 0, u32::MAX)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .and_then(|reply| reply.value32().map(Iterator::collect::<Vec<Atom>>))
                .unwrap_or_default()
                .into_iter()
                .any(|atom| {
                    connection
                        .get_atom_name(atom)
                        .ok()
                        .and_then(|cookie| cookie.reply().ok())
                        .is_some_and(|name| name.name == wanted.as_bytes())
                })
        })
}

/// The desktop and the panel are managed clients Xfwm4 frames, yet a click on
/// them is a click on no window the user can name: it cancels the pick.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_on_the_desktop_or_the_panel_cancels_the_pick() {
    if !xdotool_available("a_click_on_the_desktop_or_the_panel_cancels_the_pick") {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let fixture = Fixture::new();
    let session = select_xfwm4();
    let (connection, screen_num) = common::connect();
    let root = connection.setup().roots[screen_num].root;
    let _desktop = (client_of_type(&connection, root, "DESKTOP").is_none())
        .then(|| synthetic_shell_window("DESKTOP", 0, 0, 1920, 1080));
    let _panel = (client_of_type(&connection, root, "DOCK").is_none())
        .then(|| synthetic_shell_window("DOCK", 0, 0, 1920, 32));
    assert!(
        wait_for(common::DEADLINE, || {
            client_of_type(&connection, root, "DESKTOP").is_some()
                && client_of_type(&connection, root, "DOCK").is_some()
        }),
        "synthetic desktop and panel never became clients of Xfwm4"
    );
    let _pointer = save_pointer(&connection, root);
    let desktop = client_of_type(&connection, root, "DESKTOP").expect("the desktop client");
    let panel = client_of_type(&connection, root, "DOCK").expect("the panel client");
    let panel_center = settled_center(&connection, root, panel);
    let desktop_point = (1500, 900);

    for (what, point, shell) in [
        ("the desktop", desktop_point, desktop),
        ("the panel", panel_center, panel),
    ] {
        let ended = pick_at(&session, &connection, root, point);
        assert_eq!(
            ended,
            Some(BackendEvent::PickCancelled),
            "a click on {what} ({shell:#x}) names no window the user can name"
        );
    }

    // A window above the desktop is still picked: only the shell is refused.
    // Move fixture windows side by side so they don't overlap each other.
    for (x, &window) in [300, 700].into_iter().zip(&fixture.windows) {
        connection
            .configure_window(window, &ConfigureWindowAux::new().x(x).y(300))
            .expect("move fixture window");
    }
    connection.sync().expect("sync");
    let center = settled_center(&connection, root, fixture.windows[0]);
    assert_eq!(
        pick_at(&session, &connection, root, center),
        Some(BackendEvent::WindowPicked {
            window: WindowId::new(u64::from(fixture.windows[0]))
        }),
        "a window over the desktop is picked"
    );
}
/// How many cursors `connection`'s client holds on the server, by the
/// X-Resource extension.
fn cursors_held(connection: &RustConnection) -> u32 {
    use x11rb::protocol::res::ConnectionExt as _;

    let base = connection.setup().resource_id_base;
    let resources = connection
        .res_query_client_resources(base)
        .expect("query client resources")
        .reply()
        .expect("the server has the X-Resource extension");
    resources
        .types
        .iter()
        .filter(|resource| {
            connection
                .get_atom_name(resource.resource_type)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some_and(|name| name.name == b"CURSOR")
        })
        .map(|resource| resource.count)
        .sum()
}

/// A pick whose pointer grab the server answers with an error (here a
/// grab window that does not exist) gives the crosshair cursor back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pick_that_cannot_grab_the_pointer_frees_its_cursor() {
    let Some((connection, _)) =
        crate::common::connect_or_unrun("a_pick_that_cannot_grab_the_pointer_frees_its_cursor")
    else {
        return;
    };
    let before = cursors_held(&connection);
    for _ in 0..5 {
        let refused = tessera_backend_x11::session_internals::ActivePick::begin(
            &connection,
            0x7fff_fffe,
            Instant::now(),
        );
        assert!(
            refused.is_err(),
            "a window that does not exist is no grab window"
        );
    }
    assert_eq!(
        cursors_held(&connection),
        before,
        "each refused pick left its cursor on the server"
    );
}
