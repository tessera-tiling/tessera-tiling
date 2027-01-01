// SPDX-License-Identifier: GPL-3.0-or-later
//! A connection to the test's X display, with the reads that several live tests share.

use std::time::Duration;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;

use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, PropMode, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::x11_session;
use x11rb::rust_connection::RustConnection;

pub struct Display {
    pub conn: RustConnection,
    pub root: u32,
}

impl Display {
    pub fn open() -> Self {
        let (conn, screen) = x11rb::connect(None).expect("X display");
        let root = conn.setup().roots[screen].root;
        Self { conn, root }
    }

    pub fn atom(&self, name: &[u8]) -> u32 {
        self.conn
            .intern_atom(false, name)
            .unwrap()
            .reply()
            .unwrap()
            .atom
    }

    /// The 32-bit values of `property` on `window`; empty when it is unset.
    pub fn values(&self, window: u32, property: &[u8], kind: AtomEnum) -> Vec<u32> {
        self.conn
            .get_property(false, window, self.atom(property), kind, 0, 4096)
            .unwrap()
            .reply()
            .unwrap()
            .value32()
            .map(Iterator::collect)
            .unwrap_or_default()
    }
}

/// Ends `test` as `UNRUN` when the session has no monitor at `place`, and names the monitors it has.
/// `UNRUN` ends the process and drops nothing: call this before the test changes the session.
pub fn require_monitor(conn: &RustConnection, root: u32, test: &str, place: Rect) {
    let monitors: Vec<Rect> = conn
        .randr_get_monitors(root, true)
        .unwrap()
        .reply()
        .expect("the monitors of the X display")
        .monitors
        .iter()
        .map(|monitor| {
            Rect::new(
                i32::from(monitor.x),
                i32::from(monitor.y),
                u32::from(monitor.width),
                u32::from(monitor.height),
            )
            .expect("an active monitor has a size")
        })
        .collect();
    if !monitors.contains(&place) {
        tessera_backend_test_support::live_session::exit_unrun(
            test,
            &format!("a monitor at {place:?}"),
            &format!("the session has {monitors:?}"),
        );
    }
}

/// How long xfwm4 gets to manage a freshly mapped window.
const MANAGED_DEADLINE: Duration = Duration::from_secs(20);

impl Display {
    /// A normal window titled `title`, mapped, then asked to sit at `x` (600 high: not a small window).
    pub fn map(&self, title: &str, x: i32) -> u32 {
        let window = self.conn.generate_id().unwrap();
        self.conn
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                self.root,
                0,
                0,
                400,
                600,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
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
        let class = format!("{title}\0{title}\0");
        self.conn
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                class.as_bytes(),
            )
            .unwrap();
        self.conn.map_window(window).unwrap();
        self.conn.flush().unwrap();
        assert!(
            x11_session::wait_managed(&self.conn, self.root, window, MANAGED_DEADLINE),
            "xfwm4 never managed window {window:#x}"
        );
        // _NET_MOVERESIZE_WINDOW: source = application, x/y/width/height valid.
        let flags = (1u32 << 12) | (0b1111 << 8);
        let event = ClientMessageEvent::new(
            32,
            window,
            self.atom(b"_NET_MOVERESIZE_WINDOW"),
            [flags, x as u32, 100, 400, 600],
        );
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .unwrap();
        self.conn.flush().unwrap();
        window
    }

    /// Client area in root coordinates: `(x, y, width, height)`.
    pub fn area(&self, window: u32) -> (i32, i32, i32, i32) {
        let geometry = self.conn.get_geometry(window).unwrap().reply().unwrap();
        let origin = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .unwrap()
            .reply()
            .unwrap();
        (
            i32::from(origin.dst_x),
            i32::from(origin.dst_y),
            i32::from(geometry.width),
            i32::from(geometry.height),
        )
    }
}
