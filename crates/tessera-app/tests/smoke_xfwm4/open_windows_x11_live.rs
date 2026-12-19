// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Escolher janela" picker's list, on a live X11 session with no session bus:
//! `open_windows_model` over the real xfwm4 backend lists the normal windows with
//! app, title and area, and leaves a dock and an override-redirect window out.
//!
//! The list comes from the inspection facet (X11 properties), never from a bus.
//! The `x11` profile of the live-session harness points `DBUS_SESSION_BUS_ADDRESS` at
//! a nonexistent socket, so a bus read would fail the listing.
//!
//! Needs a display with xfwm4: the `x11` live session runs `cargo test -p tessera-app
//! --test open_windows_x11_live`.

#[allow(unused_imports)]
use crate::common;
use common::test_env;
use common::x11_session;

use std::time::{Duration, Instant};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};

use tessera_app::wiring::{App, Input, open_windows_model};
use tessera_core::layout::WindowId;
use tessera_core::rules::WindowRuleSet;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, PlacementState};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

const DEADLINE: Duration = Duration::from_secs(15);

struct Client {
    conn: RustConnection,
    root: u32,
}

impl Client {
    fn open() -> Self {
        let (conn, screen) = x11rb::connect(None).expect("X display");
        let root = conn.setup().roots[screen].root;
        Self { conn, root }
    }

    fn atom(&self, name: &[u8]) -> Atom {
        self.conn
            .intern_atom(false, name)
            .unwrap()
            .reply()
            .unwrap()
            .atom
    }

    /// Maps a window named `title` with `WM_CLASS` (`instance`, `class`).
    fn map(
        &self,
        (instance, class, title): (&str, &str, &str),
        geometry: (i16, i16, u16, u16),
        window_type: Option<&[u8]>,
        override_redirect: bool,
    ) -> u32 {
        let window = self.conn.generate_id().unwrap();
        let (x, y, width, height) = geometry;
        self.conn
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                self.root,
                x,
                y,
                width,
                height,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().override_redirect(u32::from(override_redirect)),
            )
            .unwrap();
        let utf8 = self.atom(b"UTF8_STRING");
        self.conn
            .change_property8(
                PropMode::REPLACE,
                window,
                self.atom(b"_NET_WM_NAME"),
                utf8,
                title.as_bytes(),
            )
            .unwrap();
        self.conn
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                title.as_bytes(),
            )
            .unwrap();
        let wm_class = format!("{instance}\0{class}\0");
        self.conn
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                wm_class.as_bytes(),
            )
            .unwrap();
        if let Some(window_type) = window_type {
            self.conn
                .change_property32(
                    PropMode::REPLACE,
                    window,
                    self.atom(b"_NET_WM_WINDOW_TYPE"),
                    AtomEnum::ATOM,
                    &[self.atom(window_type)],
                )
                .unwrap();
        }
        self.conn.map_window(window).unwrap();
        self.conn.flush().unwrap();
        window
    }

    fn cardinal(&self, window: u32, property: &[u8]) -> Option<u32> {
        self.conn
            .get_property(false, window, self.atom(property), AtomEnum::CARDINAL, 0, 1)
            .unwrap()
            .reply()
            .unwrap()
            .value32()?
            .next()
    }

    /// Waits until the window manager lists `window` in `_NET_CLIENT_LIST`.
    fn assert_managed(&self, window: u32) {
        assert!(
            x11_session::wait_managed(&self.conn, self.root, window, DEADLINE),
            "xfwm4 never managed window {window:#x}"
        );
    }
}

fn listed(session: &App) -> Vec<OpenWindowRow> {
    match open_windows_model(session, false) {
        OpenWindows::Listed(rows) => rows,
        other => panic!("the xfwm4 backend must list its windows, got {other:?}"),
    }
}

fn row<'a>(rows: &'a [OpenWindowRow], app: &str) -> Option<&'a OpenWindowRow> {
    rows.iter().find(|row| row.app == app)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_picker_lists_normal_windows_on_x11_without_a_session_bus() {
    if !test_env::require_profile("open_windows_x11_live", &["x11", "all", "gate"]) {
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n  - wide\n").unwrap();
    let (mut session, _) = App::load_with_registry(config, "en", &tessera_backend_x11::registry())
        .expect("a live xfwm4 session");

    // Before anything is mapped the picker lists none of the three.
    let before = listed(&session);
    for app in ["PickerAlpha", "PickerBeta", "PickerDock", "PickerGhost"] {
        assert!(row(&before, app).is_none(), "{app} listed before it exists");
    }

    let client = Client::open();
    let alpha = client.map(
        ("alpha", "PickerAlpha", "Alpha — relatório"),
        (40, 60, 420, 300),
        None,
        false,
    );
    let beta = client.map(
        ("beta", "PickerBeta", "Beta notes"),
        (520, 80, 360, 240),
        None,
        false,
    );
    let dock = client.map(
        ("dock", "PickerDock", "Picker dock"),
        (0, 0, 300, 24),
        Some(b"_NET_WM_WINDOW_TYPE_DOCK"),
        false,
    );
    let ghost = client.map(
        ("ghost", "PickerGhost", "Picker override-redirect"),
        (700, 500, 200, 100),
        None,
        true,
    );
    client.assert_managed(alpha);
    client.assert_managed(beta);

    // The session learns the windows from its ticks; the list is read the way the picker reads it.
    let deadline = Instant::now() + DEADLINE;
    let rows = loop {
        session.handle(Input::Tick).result.expect("tick");
        let rows = listed(&session);
        let seen = |app: &str| row(&rows, app).is_some_and(|row| row.placement.is_some());
        if seen("PickerAlpha") && seen("PickerBeta") {
            break rows;
        }
        assert!(
            Instant::now() < deadline,
            "the normal windows never reached the list: {rows:#?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };

    for (window, app, instance, title) in [
        (alpha, "PickerAlpha", "alpha", "Alpha — relatório"),
        (beta, "PickerBeta", "beta", "Beta notes"),
    ] {
        let row = row(&rows, app).unwrap();
        assert_eq!(row.instance, instance);
        assert_eq!(row.title.as_deref(), Some(title));
        let placement = row.placement.as_ref().expect("the area it is on");
        let _: WindowId = placement.window;
        let area = client
            .cardinal(window, b"_NET_WM_DESKTOP")
            .expect("xfwm4 sets _NET_WM_DESKTOP");
        assert_eq!(placement.area, area, "{app}: the area the server says");
        assert_eq!(row.workspace, Some(area));
        let (width, height) = row.size.expect("the size it measures");
        assert!(width > 0 && height > 0, "{app}: size {width}x{height}");
    }

    // The dock and the override-redirect window carry a class and a title, so only their type
    // keeps them out: `debug windows --all` (the unmanaged inventory) still sees the dock.
    for (app, window) in [("PickerDock", dock), ("PickerGhost", ghost)] {
        assert!(
            row(&rows, app).is_none(),
            "{app} ({window:#x}) is no rule target but the picker lists it"
        );
    }
    let everything = session
        .backend()
        .inspection()
        .expect("the inspection facet")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("the unmanaged inventory");
    assert!(
        everything.iter().any(|w| w.app_name == "PickerDock"),
        "control: the dock is a real client the unmanaged inventory lists"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_in_system_full_screen_is_listed_full_screen_not_floating() {
    if !test_env::require_profile("open_windows_x11_live", &["x11", "all", "gate"]) {
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").unwrap();
    let (mut session, _) = App::load_with_registry(config, "en", &tessera_backend_x11::registry())
        .expect("a live xfwm4 session");

    let client = Client::open();
    let window = client.map(
        ("gamma", "PickerGamma", "Gamma full screen"),
        (60, 80, 400, 300),
        None,
        false,
    );
    client.assert_managed(window);
    // What F11 of an application asks of the window manager.
    x11_session::set_fullscreen(&client.conn, client.root, window, true);

    let deadline = Instant::now() + DEADLINE;
    loop {
        session.handle(Input::Tick).result.expect("tick");
        let rows = listed(&session);
        let state = row(&rows, "PickerGamma")
            .and_then(|row| row.placement.as_ref())
            .map(|placement| placement.state);
        if state == Some(PlacementState::FullScreen) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the full-screen window never reached the list as full screen: {state:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
