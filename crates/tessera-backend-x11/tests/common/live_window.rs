// SPDX-License-Identifier: GPL-3.0-or-later
//! The one live fixture window of the X11 live suites. Pattern: Object Mother.
//!
//! Every suite that needs a mapped client window builds it here: create, name,
//! size hints, map, and a wait until xfwm4 has dropped the window that last used
//! the same id. [`LiveWindow`] owns its connection and destroys the window on
//! drop; [`WindowBuilder::create`] only creates, for a fixture that owns several
//! windows on one connection.
//!
//! Live suites MUST build their windows here, and a window with extra
//! properties (a dock, a window type, hints) sets them in
//! [`WindowBuilder::before_map`].

use tessera_backend::WindowId;
use x11rb::connection::Connection;
use x11rb::properties::WmSizeHints;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::wait_for;

/// The windows xfwm4 manages, from `_NET_CLIENT_LIST` (xfwm4-4.20.0
/// `src/netwm.c:958-973`). Never panics, so a fixture can call it from `Drop`.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn managed_windows(connection: &RustConnection, root: Window) -> Vec<Window> {
    let Some(atom) = connection
        .intern_atom(false, b"_NET_CLIENT_LIST")
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| reply.atom)
    else {
        return Vec::new();
    };
    connection
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, u32::MAX)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default()
}

/// Waits until xfwm4 no longer manages `window`.
///
/// A fixture must call this for the id it is about to use. The server hands a
/// new connection the id range of the last one that closed, so a window made
/// right after another was destroyed (by the previous test, or by the previous
/// run of the same test in a reused session) gets the same id. xfwm4 drops the
/// destroyed window later, and until it does (a) `_NET_CLIENT_LIST` still lists
/// the id, so "is it managed?" is true for a window xfwm4 has not seen, and
/// (b) unframing the old window deletes `_NET_WM_STATE` and `_NET_WM_DESKTOP`
/// of whatever window has that id by then (`src/client.c:2068-2105`), which
/// wipes an initial state the new window set before its map.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn wait_until_unmanaged(connection: &RustConnection, root: Window, window: Window) -> bool {
    wait_for(super::DEADLINE, || {
        !managed_windows(connection, root).contains(&window)
    })
}

#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
type MapHook<'a> = Box<dyn Fn(&RustConnection, Window) + 'a>;

/// Describes a fixture window. The defaults are a 300x200 window at (150, 150)
/// with a 160x120 minimum size; a test overrides only what it targets.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub struct WindowBuilder<'a> {
    title: Option<&'a [u8]>,
    utf8_title: bool,
    class: Option<&'a [u8]>,
    origin: (i16, i16),
    size: (u16, u16),
    min_size: Option<(i32, i32)>,
    before_map: Option<MapHook<'a>>,
}

#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
impl<'a> WindowBuilder<'a> {
    pub fn at(mut self, x: i16, y: i16) -> Self {
        self.origin = (x, y);
        self
    }

    pub fn size(mut self, width: u16, height: u16) -> Self {
        self.size = (width, height);
        self
    }

    pub fn min_size(mut self, width: i32, height: i32) -> Self {
        self.min_size = Some((width, height));
        self
    }

    /// Sets no `WM_NORMAL_HINTS`, so the window keeps exactly its size.
    pub fn no_min_size(mut self) -> Self {
        self.min_size = None;
        self
    }

    /// Sets no `WM_NAME`.
    pub fn untitled(mut self) -> Self {
        self.title = None;
        self
    }

    /// Also sets `_NET_WM_NAME` (`UTF8_STRING`) to the title.
    pub fn utf8_title(mut self) -> Self {
        self.utf8_title = true;
        self
    }

    /// Sets `WM_CLASS` to `class`, the raw `instance\0Class\0` bytes.
    pub fn class(mut self, class: &'a [u8]) -> Self {
        self.class = Some(class);
        self
    }

    /// Runs `hook` on the window after its name and hints, before the map.
    pub fn before_map(mut self, hook: impl Fn(&RustConnection, Window) + 'a) -> Self {
        self.before_map = Some(Box::new(hook));
        self
    }

    /// Makes the window a dock that reserves `strut_partial`
    /// (`_NET_WM_STRUT_PARTIAL`), without size hints. Replaces
    /// [`before_map`](Self::before_map).
    pub fn dock(self, strut_partial: [u32; 12]) -> Self {
        self.no_min_size().before_map(move |connection, window| {
            set_atom(
                connection,
                window,
                "_NET_WM_WINDOW_TYPE",
                "_NET_WM_WINDOW_TYPE_DOCK",
            );
            set_cardinals(connection, window, "_NET_WM_STRUT_PARTIAL", &strut_partial);
        })
    }

    /// Creates and maps the window on `connection` once xfwm4 has forgotten
    /// the window that last had its id, and returns its id.
    pub fn create(&self, connection: &RustConnection, screen_num: usize) -> Window {
        let screen = connection
            .setup()
            .roots
            .get(screen_num)
            .expect("X server must expose the selected screen");
        let window = connection
            .generate_id()
            .expect("generate fixture window id");
        assert!(
            wait_until_unmanaged(connection, screen.root, window),
            "xfwm4 still manages earlier fixture window {window:#x}"
        );
        connection
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                screen.root,
                self.origin.0,
                self.origin.1,
                self.size.0,
                self.size.1,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new()
                    .background_pixel(screen.white_pixel)
                    .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY),
            )
            .expect("create fixture window");
        if let Some(title) = self.title {
            connection
                .change_property8(
                    PropMode::REPLACE,
                    window,
                    AtomEnum::WM_NAME,
                    AtomEnum::STRING,
                    title,
                )
                .expect("set fixture WM_NAME");
            if self.utf8_title {
                connection
                    .change_property8(
                        PropMode::REPLACE,
                        window,
                        intern(connection, "_NET_WM_NAME"),
                        intern(connection, "UTF8_STRING"),
                        title,
                    )
                    .expect("set fixture _NET_WM_NAME");
            }
        }
        if let Some(class) = self.class {
            connection
                .change_property8(
                    PropMode::REPLACE,
                    window,
                    AtomEnum::WM_CLASS,
                    AtomEnum::STRING,
                    class,
                )
                .expect("set fixture WM_CLASS");
        }
        if let Some(min_size) = self.min_size {
            WmSizeHints {
                min_size: Some(min_size),
                ..WmSizeHints::default()
            }
            .set_normal_hints(connection, window)
            .expect("set fixture WM_NORMAL_HINTS")
            .check()
            .expect("WM_NORMAL_HINTS accepted");
        }
        if let Some(hook) = &self.before_map {
            hook(connection, window);
        }
        connection.map_window(window).expect("map fixture window");
        connection.flush().expect("flush fixture window");
        window
    }

    /// [`create`](Self::create) on a connection of its own, destroyed with the
    /// returned [`LiveWindow`].
    pub fn map(&self) -> LiveWindow {
        let (connection, screen_num) = super::connect();
        let window = self.create(&connection, screen_num);
        let root = connection.setup().roots[screen_num].root;
        LiveWindow {
            connection,
            window,
            root,
        }
    }
}

/// A mapped window on its own connection; dropping it destroys the window and
/// waits until xfwm4 has let go of it.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub struct LiveWindow {
    pub connection: RustConnection,
    pub window: Window,
    pub root: Window,
}

#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
impl LiveWindow {
    pub fn builder(title: &[u8]) -> WindowBuilder<'_> {
        WindowBuilder {
            title: Some(title),
            utf8_title: false,
            class: None,
            origin: (150, 150),
            size: (300, 200),
            min_size: Some((160, 120)),
            before_map: None,
        }
    }

    pub fn id(&self) -> WindowId {
        WindowId::new(u64::from(self.window))
    }
}

impl Drop for LiveWindow {
    fn drop(&mut self) {
        let _ = self.connection.destroy_window(self.window);
        let _ = self.connection.flush();
        wait_until_unmanaged(&self.connection, self.root, self.window);
    }
}

#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn intern(connection: &RustConnection, name: &str) -> Atom {
    connection
        .intern_atom(false, name.as_bytes())
        .expect("intern atom")
        .reply()
        .expect("atom")
        .atom
}

/// `_NET_WM_STATE` of `window`, as atoms.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn wm_state(connection: &RustConnection, window: Window) -> Vec<Atom> {
    connection
        .get_property(
            false,
            window,
            intern(connection, "_NET_WM_STATE"),
            AtomEnum::ATOM,
            0,
            1024,
        )
        .expect("GetProperty")
        .reply()
        .expect("GetProperty reply")
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default()
}

/// Sets the `ATOM` property `property` of `window` to the atom named `value`.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn set_atom(connection: &RustConnection, window: Window, property: &str, value: &str) {
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            intern(connection, property),
            AtomEnum::ATOM,
            &[intern(connection, value)],
        )
        .expect("set atom property");
}

/// Sets the `CARDINAL` property `property` of `window` to `items`.
#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
pub fn set_cardinals(connection: &RustConnection, window: Window, property: &str, items: &[u32]) {
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            intern(connection, property),
            AtomEnum::CARDINAL,
            items,
        )
        .expect("set cardinal property");
}

#[allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]
/// `_NET_FRAME_EXTENTS` of `window`, once xfwm4 has set it (xfwm4-4.20.0
/// `src/hints.c:568-582`). Unlike `_NET_CLIENT_LIST`, it dies with the window,
/// so it is never left over from an earlier window with the same id.
pub fn frame_extents_of(connection: &RustConnection, window: Window) -> Option<Vec<u32>> {
    let atom = connection
        .intern_atom(false, b"_NET_FRAME_EXTENTS")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let reply = connection
        .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 4)
        .ok()?
        .reply()
        .ok()?;
    reply.value32().map(Iterator::collect)
}
