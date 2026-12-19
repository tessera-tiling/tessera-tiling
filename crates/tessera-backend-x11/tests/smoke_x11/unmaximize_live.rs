// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live proof that the adapter never un-maximizes a window on its own.
//! Needs the `x11` profile (private Xvfb with Xfwm4); the test opens its own
//! windows on that display.
//!
//! ```text
//! the x11 live session cargo test -p tessera-backend-x11 --test smoke_x11 unmaximize_live:: -- --test-threads=1
//! ```
//!
//! Opening a session, and watching a window change state, used to clear the
//! maximized state of every window the adapter saw, including windows Tessera
//! would never tile. Only the application may ask for it now, through
//! Geometry unmaximize operation, for a window it is about to tile.

use crate::common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_backend::{BackendSession, WindowId};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

struct Client {
    connection: RustConnection,
    screen_num: usize,
    root: Window,
    windows: Vec<Window>,
}

impl Client {
    fn new() -> Self {
        let (connection, screen_num) = common::connect();
        let root = connection.setup().roots[screen_num].root;
        Self {
            connection,
            screen_num,
            root,
            windows: Vec::new(),
        }
    }

    /// Maps a plain client and waits until xfwm4 manages it.
    fn window(&mut self, title: &str) -> Window {
        let window = LiveWindow::builder(title.as_bytes())
            .at(80, 80)
            .size(600, 400)
            .no_min_size()
            .create(&self.connection, self.screen_num);
        self.windows.push(window);
        assert!(
            wait_for(common::DEADLINE, || managed_windows(
                &self.connection,
                self.root
            )
            .contains(&window)),
            "xfwm4 never managed {title}"
        );
        window
    }

    fn maximized(&self, window: Window) -> bool {
        let states = wm_state(&self.connection, window);
        states.contains(&intern(&self.connection, "_NET_WM_STATE_MAXIMIZED_HORZ"))
            && states.contains(&intern(&self.connection, "_NET_WM_STATE_MAXIMIZED_VERT"))
    }

    /// Asks xfwm4 to maximize `window`, as a user or a client would, and waits
    /// until it is.
    fn maximize(&self, window: Window) {
        let event = ClientMessageEvent::new(
            32,
            window,
            intern(&self.connection, "_NET_WM_STATE"),
            [
                1,
                intern(&self.connection, "_NET_WM_STATE_MAXIMIZED_HORZ"),
                intern(&self.connection, "_NET_WM_STATE_MAXIMIZED_VERT"),
                1,
                0,
            ],
        );
        self.connection
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .expect("send");
        self.connection.flush().expect("flush");
        assert!(
            wait_for(common::DEADLINE, || self.maximized(window)),
            "xfwm4 never maximized the window"
        );
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        for window in &self.windows {
            let _ = self.connection.destroy_window(*window);
        }
        let _ = self.connection.flush();
    }
}

use common::live_window::{LiveWindow, intern, managed_windows, wm_state};
use common::wait_for;

/// Ticks the session for `duration`, as the application's idle loop does.
fn tick_for(session: &BackendSession, duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        session.tick().expect("tick");
        sleep(Duration::from_millis(20));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adapter_never_unmaximizes_a_window_on_its_own() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let mut client = Client::new();
    // Maximized before the session opens: the first sight of it.
    let before = client.window("unmaximize-live-before");
    client.maximize(before);

    let session = common::open_registry_session();
    tick_for(&session, Duration::from_millis(600));
    assert!(
        client.maximized(before),
        "opening the session un-maximized a window nobody asked to tile"
    );

    // Maximized while the session watches: its state change is observed.
    let during = client.window("unmaximize-live-during");
    tick_for(&session, Duration::from_millis(300));
    client.maximize(during);
    tick_for(&session, Duration::from_millis(600));
    assert!(
        client.maximized(during),
        "a state change un-maximized a window nobody asked to tile"
    );
    assert!(client.maximized(before));

    // The application asks, for a window it is about to tile: then it leaves
    // the maximized state.
    session
        .window_maximize()
        .expect("window maximize operation")
        .unmaximize(WindowId::new(u64::from(before)))
        .expect("unmaximize");
    assert!(
        wait_for(common::DEADLINE, || {
            session.tick().expect("tick");
            !client.maximized(before)
        }),
        "the window the application asked for stayed maximized"
    );
    assert!(
        client.maximized(during),
        "only the window asked for leaves the maximized state"
    );
}
