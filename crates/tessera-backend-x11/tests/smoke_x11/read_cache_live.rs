// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live proof that the per-window read cache never changes what the session
//! reports. Needs the `x11` profile (private Xvfb with Xfwm4) and at least two
//! workspaces on that display; the scripted changes move a window to another desktop.
//!
//! ```text
//! the x11 live session cargo test -p tessera-backend-x11 --test smoke_x11 read_cache_live:: -- --test-threads=1
//! ```
//!
//! The long-lived session is the one under test: it caches what it read from
//! every window and forgets it only when an X event says so. Its reference is
//! a session opened fresh at the same moment, whose first inventory is a
//! full read with nothing cached (the old behaviour). After every scripted
//! change the two must report the same snapshot and the same metadata.
//!
//! The safety refresh is set to an hour, so a missing invalidation cannot be
//! healed by it: the long-lived session then never matches and the step times
//! out.

use crate::common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_backend::{SessionDriver, Snapshot, WindowId, WindowMetadata};
use tessera_backend_x11::SessionOptions;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, PropMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use common::live_window::{LiveWindow, intern, set_cardinals};

/// The `_NET_WM_STRUT_PARTIAL` of a 400-wide dock that reserves `top` pixels.
fn strut(top: u32) -> [u32; 12] {
    [0, 0, top, 0, 0, 0, 0, 0, 0, 399, 0, 0]
}

/// The client that owns the windows the test changes.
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
        let windows = (0..3_i16)
            .map(|index| {
                let title = format!("read-cache-{index}");
                LiveWindow::builder(title.as_bytes())
                    .at(60 + index * 300, 60)
                    .size(280, 220)
                    .no_min_size()
                    .class(b"instance\0ReadCache\0")
                    .create(&connection, screen_num)
            })
            .collect();
        Self {
            connection,
            screen_num,
            root,
            windows,
        }
    }

    fn id(&self, index: usize) -> WindowId {
        WindowId::new(u64::from(self.windows[index]))
    }

    fn set_title(&self, window: Window, title: &str) {
        self.connection
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                title.as_bytes(),
            )
            .expect("set WM_NAME");
        self.connection.flush().expect("flush");
    }

    fn set_class(&self, window: Window, instance: &str, class: &str) {
        self.connection
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                format!("{instance}\0{class}\0").as_bytes(),
            )
            .expect("set WM_CLASS");
        self.connection.flush().expect("flush");
    }

    /// Maps a dock that reserves `top` pixels at the top of the screen.
    fn dock(&self, top: u32) -> Window {
        LiveWindow::builder(b"read-cache-dock")
            .at(0, 0)
            .size(400, 40)
            .dock(strut(top))
            .create(&self.connection, self.screen_num)
    }

    fn set_strut(&self, window: Window, top: u32) {
        set_cardinals(
            &self.connection,
            window,
            "_NET_WM_STRUT_PARTIAL",
            &strut(top),
        );
        self.connection.flush().expect("flush");
    }

    fn configure(&self, window: Window, aux: &ConfigureWindowAux) {
        self.connection
            .configure_window(window, aux)
            .expect("configure window");
        self.connection.flush().expect("flush");
    }

    /// Asks the window manager through the root window, as EWMH says.
    fn message(&self, window: Window, type_: &str, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, window, intern(&self.connection, type_), data);
        self.connection
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .expect("send client message");
        self.connection.flush().expect("flush");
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

/// The metadata of every window of a snapshot, in snapshot order.
fn metadata_of(session: &dyn SessionDriver, snapshot: &Snapshot) -> Vec<Option<WindowMetadata>> {
    snapshot
        .windows
        .iter()
        .map(|info| {
            session
                .window_metadata(info.window, None)
                .expect("metadata")
        })
        .collect()
}

/// The work area of every output, which the session reads from the type and
/// the strut of every client.
fn work_areas(session: &dyn SessionDriver, snapshot: &Snapshot) -> Vec<Result<Rect, String>> {
    let outputs = session
        .output_geometry()
        .expect("the output geometry operation");
    snapshot
        .outputs
        .iter()
        .map(|output| {
            outputs
                .work_area(output.output)
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// The long-lived session, ticked until it matches a fresh read and the
/// change of the step is visible in it.
///
/// A mismatch that outlives the timeout is a stale read: the cache kept what
/// an event had announced as changed.
fn converge(
    long_lived: &dyn SessionDriver,
    step: &str,
    visible: impl Fn(&Snapshot, &dyn Fn(WindowId) -> Option<WindowMetadata>) -> bool,
) -> Snapshot {
    converge_with_areas(long_lived, step, |snapshot, metadata, _| {
        visible(snapshot, metadata)
    })
}

/// [`converge`] for a step whose change shows in the work area too.
fn converge_with_areas(
    long_lived: &dyn SessionDriver,
    step: &str,
    visible: impl Fn(
        &Snapshot,
        &dyn Fn(WindowId) -> Option<WindowMetadata>,
        &[Result<Rect, String>],
    ) -> bool,
) -> Snapshot {
    let started = Instant::now();
    loop {
        let cached = long_lived
            .tick()
            .expect("cached tick")
            .snapshot
            .expect("cached snapshot");
        let cached_metadata = metadata_of(long_lived, &cached);
        // A session opened now reads every window with nothing cached.
        let fresh_session =
            tessera_backend_x11::open_session_with_options(SessionOptions::default())
                .expect("fresh session");
        let fresh = fresh_session.driver().snapshot().expect("fresh snapshot");
        let fresh_metadata = metadata_of(fresh_session.driver(), &fresh);
        let cached_areas = work_areas(long_lived, &cached);
        let fresh_areas = work_areas(fresh_session.driver(), &fresh);
        let same =
            cached == fresh && cached_metadata == fresh_metadata && cached_areas == fresh_areas;
        let lookup = |window: WindowId| {
            fresh_session
                .driver()
                .window_metadata(window, None)
                .expect("metadata")
                .or(None)
        };
        if same && visible(&fresh, &lookup, &fresh_areas) {
            return fresh;
        }
        if started.elapsed() > common::DEADLINE {
            let deadline = common::DEADLINE;
            panic!(
                "step `{step}`: after {deadline:?} the cached session {} the fresh read\n\
                 cached: {cached:#?}\nfresh:  {fresh:#?}\ncached metadata: {cached_metadata:#?}\n\
                 fresh metadata:  {fresh_metadata:#?}\ncached work areas: {cached_areas:?}\n\
                 fresh work areas:  {fresh_areas:?}",
                if same {
                    "matches, but the change is not visible in"
                } else {
                    "still differs from"
                }
            );
        }
        sleep(common::POLL);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cached_session_matches_a_fresh_read_after_every_change() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    // An hour: only an event may invalidate what the long-lived session read.
    let client = Client::new();
    let long_lived_session = tessera_backend_x11::open_session_with_options(
        SessionOptions::default().with_read_cache_refresh(Duration::from_secs(3600)),
    )
    .expect("long-lived session");
    let long_lived = long_lived_session.driver();
    let all = [client.id(0), client.id(1), client.id(2)];
    let present = |snapshot: &Snapshot, windows: &[WindowId]| {
        windows
            .iter()
            .all(|window| snapshot.window(*window).is_some())
    };

    let start = converge(long_lived, "map", |snapshot, _| present(snapshot, &all));
    let frame_of = |snapshot: &Snapshot, window: WindowId| snapshot.window(window).unwrap().frame;

    // Move.
    let before = frame_of(&start, all[0]);
    client.configure(client.windows[0], &ConfigureWindowAux::new().x(700).y(300));
    let moved = converge(long_lived, "move", |snapshot, _| {
        frame_of(snapshot, all[0]) != before
    });

    // Resize.
    let before = frame_of(&moved, all[1]);
    client.configure(
        client.windows[1],
        &ConfigureWindowAux::new().width(500).height(380),
    );
    converge(long_lived, "resize", |snapshot, _| {
        frame_of(snapshot, all[1]) != before
    });

    // Retitle, three times: each title is a new event on the same property.
    for round in 0..3 {
        let title = format!("retitled-{round}");
        client.set_title(client.windows[2], &title);
        converge(long_lived, "retitle", |_, metadata| {
            metadata(all[2]).is_some_and(|meta| meta.title == title)
        });
    }

    // Change class.
    client.set_class(client.windows[1], "other", "Changed");
    converge(long_lived, "class", |_, metadata| {
        metadata(all[1]).is_some_and(|meta| meta.class == "Changed")
    });

    // Change workspace.
    let snapshot = long_lived.snapshot().expect("snapshot");
    let destination = snapshot
        .workspaces
        .iter()
        .copied()
        .find(|workspace| {
            !snapshot
                .window(all[0])
                .unwrap()
                .membership
                .contains(*workspace)
        })
        .expect("two workspaces");
    client.message(
        client.windows[0],
        "_NET_WM_DESKTOP",
        [destination.raw(), 1, 0, 0, 0],
    );
    converge(long_lived, "workspace", |snapshot, _| {
        snapshot
            .window(all[0])
            .is_some_and(|info| info.membership == destination.into())
    });

    // Fullscreen, and back.
    let fullscreen = intern(&client.connection, "_NET_WM_STATE_FULLSCREEN");
    client.message(client.windows[2], "_NET_WM_STATE", [1, fullscreen, 0, 1, 0]);
    converge(long_lived, "fullscreen", |snapshot, _| {
        snapshot
            .window(all[2])
            .is_some_and(|info| info.state.fullscreen.is_known_true())
    });
    client.message(client.windows[2], "_NET_WM_STATE", [0, fullscreen, 0, 1, 0]);
    converge(long_lived, "leave fullscreen", |snapshot, _| {
        snapshot
            .window(all[2])
            .is_some_and(|info| info.state.fullscreen.is_known_false())
    });

    // Unmap leaves the client list, map brings the window back.
    client
        .connection
        .unmap_window(client.windows[1])
        .expect("unmap");
    client.connection.flush().expect("flush");
    converge(long_lived, "unmap", |snapshot, _| {
        snapshot.window(all[1]).is_none()
    });
    client
        .connection
        .map_window(client.windows[1])
        .expect("map");
    client.connection.flush().expect("flush");
    converge(long_lived, "map again", |snapshot, _| {
        snapshot.window(all[1]).is_some()
    });

    // A dock reserves space: the work area follows its strut, then its
    // changed strut, then its destruction.
    let free = work_areas(long_lived, &long_lived.snapshot().expect("snapshot"));
    let dock = client.dock(48);
    converge_with_areas(long_lived, "dock", |_, _, areas| areas != free);
    let reserved = work_areas(long_lived, &long_lived.snapshot().expect("snapshot"));
    client.set_strut(dock, 90);
    converge_with_areas(long_lived, "strut", |_, _, areas| {
        areas != free && areas != reserved
    });
    client
        .connection
        .destroy_window(dock)
        .expect("destroy dock");
    client.connection.flush().expect("flush");
    converge_with_areas(long_lived, "dock destroyed", |_, _, areas| areas == free);

    // Destroy.
    client
        .connection
        .destroy_window(client.windows[0])
        .expect("destroy");
    client.connection.flush().expect("flush");
    converge(long_lived, "destroy", |snapshot, _| {
        snapshot.window(all[0]).is_none()
    });
}
