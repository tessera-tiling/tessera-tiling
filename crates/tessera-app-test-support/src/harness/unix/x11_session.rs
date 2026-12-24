// SPDX-License-Identifier: GPL-3.0-or-later
//! A window manager and a titled client on one X display, for live tests.
//!
//! Linux only. `map_titled_window` maps a window of the test with a chosen
//! `_NET_WM_NAME`; the returned guard keeps its connection, and so the window,
//! alive until dropped.

use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, poll};
use rustix::time::Timespec;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

/// How long the window manager may take to list the mapped window.
const WM_DEADLINE: Duration = Duration::from_secs(15);

/// One display and one window manager serve every live test of a binary: hold the guard for the
/// whole scenario, so two scenarios never share the display, whichever module they live in.
pub fn display_turn() -> MutexGuard<'static, ()> {
    static DISPLAY: Mutex<()> = Mutex::new(());
    DISPLAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Pointer button 1 held on a test display. `press` sends the xdotool `mousedown`; `release`
/// sends `mouseup` and fails the test when xdotool does. Dropping a still-held guard (a panic
/// after the press) sends the `mouseup` quietly, so the next test never inherits a held button.
/// Both paths release at most once.
pub struct PointerButton {
    display: String,
    held: bool,
}

impl PointerButton {
    /// Arms the guard before the press, so a failing press is released too.
    pub fn press(display: &str) -> Self {
        let button = Self {
            display: display.to_owned(),
            held: true,
        };
        assert!(button.send("mousedown"), "xdotool mousedown 1 failed");
        button
    }

    pub fn release(&mut self) {
        if std::mem::take(&mut self.held) {
            assert!(self.send("mouseup"), "xdotool mouseup 1 failed");
        }
    }

    fn send(&self, verb: &str) -> bool {
        Command::new("xdotool")
            .env("DISPLAY", &self.display)
            .args([verb, "1"])
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

impl Drop for PointerButton {
    fn drop(&mut self) {
        if std::mem::take(&mut self.held) {
            let _ = self.send("mouseup");
        }
    }
}

/// A mapped window whose `_NET_WM_NAME` and `WM_NAME` are the requested title.
/// Dropping it destroys the window and closes its connection.
pub struct TitledWindow {
    conn: RustConnection,
    window: u32,
}

impl Drop for TitledWindow {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

impl TitledWindow {
    /// The X window id, which is the id the backend reports for the window.
    pub fn id(&self) -> u32 {
        self.window
    }

    /// Updates `WM_NORMAL_HINTS` `PMaxSize` (`None` clears the flags).
    pub fn set_normal_hints_maximum(&self, maximum: Option<(u32, u32)>) -> bool {
        let mut hints = [0u32; 18];
        if let Some((width, height)) = maximum {
            hints[0] = 1 << 5;
            hints[7] = width;
            hints[8] = height;
        }
        self.conn
            .change_property32(
                PropMode::REPLACE,
                self.window,
                AtomEnum::WM_NORMAL_HINTS,
                AtomEnum::WM_SIZE_HINTS,
                &hints,
            )
            .is_ok()
            && self.conn.flush().is_ok()
    }
}

/// Creates and maps a 320x240 window titled `title` on `display`, and returns
/// once the window manager lists it in `_NET_CLIENT_LIST`. `None` when the
/// display cannot be opened or no window manager manages the window in time.
pub fn map_titled_window(display: &str, title: &str) -> Option<TitledWindow> {
    map_window(display, title, (320, 240), None, None)
}

/// Like [`map_titled_window`], for a window of `size` (width, height). The
/// default settings float a 320x240 window; one of 500 or more on an axis is tiled.
pub fn map_sized_window(display: &str, title: &str, size: (u16, u16)) -> Option<TitledWindow> {
    map_window(display, title, size, None, None)
}

/// Like [`map_titled_window`], for a window whose `WM_NORMAL_HINTS` declare
/// `minimum` (width, height) as its smallest size, as an application that
/// refuses to shrink does.
pub fn map_window_with_minimum_size(
    display: &str,
    title: &str,
    minimum: (u32, u32),
) -> Option<TitledWindow> {
    map_window(display, title, (320, 240), Some(minimum), None)
}

/// Like [`map_titled_window`], for a window whose `WM_NORMAL_HINTS` declare
/// `maximum` (width, height) as its largest size (`0` = unlimited on that axis).
pub fn map_window_with_maximum_size(
    display: &str,
    title: &str,
    maximum: (u32, u32),
) -> Option<TitledWindow> {
    map_window(display, title, (320, 240), None, Some(maximum))
}

fn map_window(
    display: &str,
    title: &str,
    size: (u16, u16),
    minimum: Option<(u32, u32)>,
    maximum: Option<(u32, u32)>,
) -> Option<TitledWindow> {
    let (conn, screen) = connect(display)?;
    let root = conn.setup().roots[screen].root;
    let window = conn.generate_id().ok()?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        window,
        root,
        0,
        0,
        size.0,
        size.1,
        0,
        WindowClass::INPUT_OUTPUT,
        COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )
    .ok()?;
    let utf8 = intern(&conn, b"UTF8_STRING")?;
    let net_name = intern(&conn, b"_NET_WM_NAME")?;
    conn.change_property8(PropMode::REPLACE, window, net_name, utf8, title.as_bytes())
        .ok()?;
    conn.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        title.as_bytes(),
    )
    .ok()?;
    if minimum.is_some() || maximum.is_some() {
        let mut hints = [0u32; 18];
        if let Some((width, height)) = minimum {
            hints[0] |= 1 << 4;
            hints[5] = width;
            hints[6] = height;
        }
        if let Some((width, height)) = maximum {
            hints[0] |= 1 << 5;
            hints[7] = width;
            hints[8] = height;
        }
        conn.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NORMAL_HINTS,
            AtomEnum::WM_SIZE_HINTS,
            &hints,
        )
        .ok()?;
    }
    conn.map_window(window).ok()?;
    conn.flush().ok()?;
    let guard = TitledWindow { conn, window };
    wait_managed(&guard.conn, root, window, WM_DEADLINE).then_some(guard)
}

/// A window of another program: an xterm titled `title`, closed when this is dropped. A session in
/// the process of the test never tiles the windows of that process, so it needs this one.
pub struct ProgramWindow {
    program: Child,
    window: u32,
}

impl Drop for ProgramWindow {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

impl ProgramWindow {
    /// Starts the program and returns once the window manager lists its window. `None` when the
    /// program does not start or its window is not managed in time.
    pub fn open(display: &str, title: &str) -> Option<Self> {
        let program = Command::new("xterm")
            .env("DISPLAY", display)
            .args(["-T", title, "-e", "sleep", "900"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut opened = Self { program, window: 0 };
        let (conn, screen) = connect(display)?;
        let root = conn.setup().roots[screen].root;
        let deadline = Instant::now() + WM_DEADLINE;
        while Instant::now() < deadline {
            if let Some(window) = managed_window_titled(&conn, root, title) {
                opened.window = window;
                return Some(opened);
            }
            std::thread::sleep(SETTLE_POLL);
        }
        None
    }

    /// The X window id, which is the id the backend reports for the window.
    pub fn id(&self) -> u32 {
        self.window
    }
}

/// The window with the `WM_NAME` `title` in the list of the window manager.
fn managed_window_titled(conn: &RustConnection, root: u32, title: &str) -> Option<u32> {
    let list = intern(conn, b"_NET_CLIENT_LIST")?;
    let read = |window: u32, property: u32| {
        conn.get_property(false, window, property, AtomEnum::ANY, 0, 4096)
            .ok()?
            .reply()
            .ok()
    };
    read(root, list)?.value32()?.find(|&window| {
        read(window, AtomEnum::WM_NAME.into()).is_some_and(|name| name.value == title.as_bytes())
    })
}

/// Waits until the window manager lists `window` in `_NET_CLIENT_LIST`; `false` when it does not
/// within `within`, or when the display stops answering.
pub fn wait_managed(conn: &RustConnection, root: u32, window: u32, within: Duration) -> bool {
    let Some(list) = intern(conn, b"_NET_CLIENT_LIST") else {
        return false;
    };
    let deadline = Instant::now() + within;
    let Some(wake) = Wake::watch(conn, root) else {
        return false;
    };
    while Instant::now() < deadline {
        let Some(reply) = conn
            .get_property(false, root, list, AtomEnum::WINDOW, 0, 4096)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return false;
        };
        if reply
            .value32()
            .is_some_and(|mut ids| ids.any(|id| id == window))
        {
            return true;
        }
        wake.wait(deadline.saturating_duration_since(Instant::now()));
    }
    false
}

/// A private tiling scenario may share the root with the desktop and its panels.
/// A second application, even one with the same title, changes the layout under test.
pub fn assert_only_windows(conn: &RustConnection, root: u32, owned: impl IntoIterator<Item = u32>) {
    let owned: Vec<_> = owned.into_iter().collect();
    let atom = |name: &[u8]| intern(conn, name).expect("HARNESS: X11 atom lookup failed");
    let list = atom(b"_NET_CLIENT_LIST");
    let kind = atom(b"_NET_WM_WINDOW_TYPE");
    let shell = [
        atom(b"_NET_WM_WINDOW_TYPE_DOCK"),
        atom(b"_NET_WM_WINDOW_TYPE_DESKTOP"),
    ];
    let clients = conn
        .get_property(false, root, list, AtomEnum::WINDOW, 0, u32::MAX)
        .expect("HARNESS: request managed windows")
        .reply()
        .expect("HARNESS: read managed windows");
    for id in clients
        .value32()
        .expect("HARNESS: invalid _NET_CLIENT_LIST")
    {
        if owned.contains(&id) {
            continue;
        }
        let types = conn
            .get_property(false, id, kind, AtomEnum::ATOM, 0, 1)
            .expect("HARNESS: request window type")
            .reply()
            .expect("HARNESS: read window type");
        let first = types.value32().and_then(|mut values| values.next());
        assert!(
            first.is_some_and(|value| shell.contains(&value)),
            "HARNESS: foreign X11 window {id}"
        );
    }
}

fn connect(display: &str) -> Option<(RustConnection, usize)> {
    x11rb::connect(Some(display)).ok()
}

fn intern(conn: &RustConnection, name: &[u8]) -> Option<u32> {
    Some(conn.intern_atom(false, name).ok()?.reply().ok()?.atom)
}

/// A dock window that reserves the top of the screen, as a panel does. Dropping
/// it destroys the window, and the reserved strip goes with it.
pub struct Panel {
    conn: RustConnection,
    window: u32,
}

impl Drop for Panel {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

/// Maps a `width` x `height` dock window at the top-left corner of `display`
/// whose `_NET_WM_STRUT_PARTIAL` reserves its `height` pixels along the top
/// edge. `None` when the display cannot be opened.
pub fn map_panel(display: &str, width: u32, height: u32) -> Option<Panel> {
    let (conn, screen) = connect(display)?;
    let root = conn.setup().roots[screen].root;
    let window = conn.generate_id().ok()?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        window,
        root,
        0,
        0,
        u16::try_from(width).ok()?,
        u16::try_from(height).ok()?,
        0,
        WindowClass::INPUT_OUTPUT,
        COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )
    .ok()?;
    let window_type = intern(&conn, b"_NET_WM_WINDOW_TYPE")?;
    let dock = intern(&conn, b"_NET_WM_WINDOW_TYPE_DOCK")?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        window_type,
        AtomEnum::ATOM,
        &[dock],
    )
    .ok()?;
    // left, right, top, bottom, then the start and end of each strip.
    let strut = [0, 0, height, 0, 0, 0, 0, 0, 0, width.checked_sub(1)?, 0, 0];
    let strut_partial = intern(&conn, b"_NET_WM_STRUT_PARTIAL")?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        strut_partial,
        AtomEnum::CARDINAL,
        &strut,
    )
    .ok()?;
    conn.map_window(window).ok()?;
    conn.flush().ok()?;
    Some(Panel { conn, window })
}

/// The interval between two frame readings of `settle`.
const SETTLE_POLL: Duration = Duration::from_millis(100);

/// Frames unchanged for this long count as quiet.
pub const QUIET: Duration = Duration::from_secs(2);

/// How long `settle` and the live tests wait before they give up.
pub const DEADLINE: Duration = Duration::from_secs(30);

/// What is wrong with a reading of the frames: out of the screen, under the panel strut, or
/// overlapping another window.
pub fn clear_of(screen: Rect, work_area: Rect, titles: &[String], frames: &[Rect]) -> Vec<String> {
    let mut found = Vec::new();
    for (title, frame) in titles.iter().zip(frames) {
        if screen.intersection(*frame) != Some(*frame) {
            found.push(format!("{title} {frame:?} leaves the screen {screen:?}"));
        } else if work_area.intersection(*frame) != Some(*frame) {
            found.push(format!(
                "{title} {frame:?} is under the panel strut (work area {work_area:?})"
            ));
        }
    }
    for (i, a) in frames.iter().enumerate() {
        for (j, b) in frames.iter().enumerate().skip(i + 1) {
            if let Some(common) = a.intersection(*b) {
                found.push(format!(
                    "{} and {} overlap by {common:?}",
                    titles[i], titles[j]
                ));
            }
        }
    }
    found
}

/// Reads the frames until the daemon's layout converged and returns the last reading.
///
/// Quiet alone is not convergence: the daemon learns a window's minimum only after its startup
/// work, which stretches without bound under CPU load, and retiles then. So the layout counts as
/// settled only when it was quiet for `QUIET` and `clear` accepts it (no overlap, nothing
/// off-screen), and, with `require_move`, after the first change from `first` (the daemon has
/// tiled at all). At `DEADLINE` the last reading is returned and the caller's assertions judge
/// it. `on_change` sees every distinct reading with its time since the call; `check` runs once
/// per poll, for the caller to notice the daemon dying.
pub fn settle(
    first: Vec<Rect>,
    require_move: bool,
    mut read: impl FnMut() -> Vec<Rect>,
    clear: impl Fn(&[Rect]) -> bool,
    mut on_change: impl FnMut(Duration, &[Rect]),
    mut check: impl FnMut(),
) -> Vec<Rect> {
    let (conn, screen) = x11rb::connect(None).expect("HARNESS: connect to the display");
    let root = conn.setup().roots[screen].root;
    let wake = Wake::watch(conn, root).expect("HARNESS: watch the display");
    let begun = Instant::now();
    let mut last = first;
    let mut changed_at = begun;
    let mut moved = !require_move;
    loop {
        wake.wait(SETTLE_POLL);
        let now = read();
        if now != last {
            on_change(begun.elapsed(), &now);
            last = now;
            changed_at = Instant::now();
            moved = true;
        }
        if (moved && changed_at.elapsed() >= QUIET && clear(&last)) || begun.elapsed() >= DEADLINE {
            return last;
        }
        check();
    }
}

/// Sends the `_NET_WM_STATE` client message requesting fullscreen on or off.
pub fn set_fullscreen(conn: &RustConnection, root: u32, window: u32, on: bool) {
    let net_wm_state = intern(conn, b"_NET_WM_STATE").expect("_NET_WM_STATE");
    let fullscreen = intern(conn, b"_NET_WM_STATE_FULLSCREEN").expect("_NET_WM_STATE_FULLSCREEN");
    let message = x11rb::protocol::xproto::ClientMessageEvent::new(
        32,
        window,
        net_wm_state,
        [u32::from(on), fullscreen, 0, 1, 0],
    );
    conn.send_event(
        false,
        root,
        x11rb::protocol::xproto::EventMask::SUBSTRUCTURE_REDIRECT
            | x11rb::protocol::xproto::EventMask::SUBSTRUCTURE_NOTIFY,
        message,
    )
    .expect("send the fullscreen request");
    conn.flush().expect("flush");
}

/// Reads the visible frame of a window in root coordinates.
pub fn read_visible_frame(conn: &RustConnection, root: u32, window: u32) -> Option<Rect> {
    let geometry = conn.get_geometry(window).ok()?.reply().ok()?;
    let origin = conn
        .translate_coordinates(window, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    let gtk_atom = intern(conn, b"_GTK_FRAME_EXTENTS")?;
    let net_frame_atom = intern(conn, b"_NET_FRAME_EXTENTS")?;
    let get_cardinals = |prop: u32| {
        conn.get_property(false, window, prop, AtomEnum::CARDINAL, 0, 64)
            .ok()?
            .reply()
            .ok()?
            .value32()
            .map(Iterator::collect::<Vec<u32>>)
    };
    let (x, y) = (i32::from(origin.dst_x), i32::from(origin.dst_y));
    let (width, height) = (u32::from(geometry.width), u32::from(geometry.height));
    if let Some(gtk) = get_cardinals(gtk_atom)
        && let [left, right, top, bottom] = gtk[..]
    {
        let signed = |v: u32| i32::try_from(v).ok();
        return Rect::new(
            x.checked_add(signed(left)?)?,
            y.checked_add(signed(top)?)?,
            width.saturating_sub(left + right).max(1),
            height.saturating_sub(top + bottom).max(1),
        );
    }
    if let Some(net) = get_cardinals(net_frame_atom)
        && let [left, right, top, bottom] = net[..]
    {
        let signed = |v: u32| i32::try_from(v).ok();
        return Rect::new(
            x.checked_sub(signed(left)?)?,
            y.checked_sub(signed(top)?)?,
            width.checked_add(left + right)?,
            height.checked_add(top + bottom)?,
        );
    }
    Rect::new(x, y, width, height)
}

/// Waits on the display's own event stream instead of sleeping: an event wakes the wait at once.
struct Wake<C: std::borrow::Borrow<RustConnection>>(C);

impl<C: std::borrow::Borrow<RustConnection>> Wake<C> {
    /// Starts watching the root window's property and structure changes.
    fn watch(conn: C, root: u32) -> Option<Self> {
        let events = ChangeWindowAttributesAux::new()
            .event_mask(EventMask::PROPERTY_CHANGE | EventMask::SUBSTRUCTURE_NOTIFY);
        conn.borrow()
            .change_window_attributes(root, &events)
            .ok()?
            .check()
            .ok()?;
        Some(Self(conn))
    }

    /// Takes the queued events; whether there were any.
    fn drain(&self) -> bool {
        let mut any = false;
        while let Ok(Some(_)) = self.0.borrow().poll_for_event() {
            any = true;
        }
        any
    }

    /// Blocks until an event arrived or `within` passed.
    fn wait(&self, within: Duration) {
        if self.drain() {
            return;
        }
        let timeout = Timespec {
            tv_sec: within.as_secs().try_into().unwrap_or(i64::MAX),
            tv_nsec: within.subsec_nanos().into(),
        };
        let conn = self.0.borrow();
        let _ = poll(
            &mut [PollFd::new(conn.stream(), PollFlags::IN)],
            Some(&timeout),
        );
        self.drain();
    }
}
