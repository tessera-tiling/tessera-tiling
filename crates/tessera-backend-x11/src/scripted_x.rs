// SPDX-License-Identifier: GPL-3.0-or-later
//! A scripted X server for the event-drain and session tests of `Xfwm4Session`.
//!
//! A real session needs a display; these tests hand the session a
//! `RustConnection` over a socket pair instead, whose other end is a thread
//! that answers every request from a script and sends the scripted events
//! just before it answers the drain's `QueryPointer`. The drain then decodes
//! exactly those events, in that order, with no window manager in between.
//!
//! What they pin: the output cache forgets its monitors when a root
//! `ConfigureNotify` passes through the drain (the `observe_event` call at
//! the top of `decode_event`); events
//! about windows the session never inventoried produce nothing; and a
//! destroy, an unmap and a focus change keep their protocol order, with the
//! unmap left to the lifecycle debounce.

pub use std::cell::Cell;
pub use std::collections::{HashMap, HashSet};
pub use std::io::{Read, Write};
pub use std::os::unix::net::UnixStream;
pub use std::sync::{Arc, Mutex};
pub use std::thread::JoinHandle;

pub use tessera_backend::operation::{Clock, SystemClock};
pub use tessera_backend::{
    BackendEvent, GeometryStatus, GeometrySubmit, SessionDriver, WindowId, WindowInfo,
};
pub use x11rb::protocol::xproto::{
    ConfigureNotifyEvent, DestroyNotifyEvent, EnterNotifyEvent, LeaveNotifyEvent, MapNotifyEvent,
    NotifyDetail, NotifyMode, Property, PropertyNotifyEvent, Screen, Setup, UnmapNotifyEvent,
};
pub use x11rb::rust_connection::{DefaultStream, RustConnection};
pub use x11rb::x11_utils::Serialize;

pub use crate::session_internals::{
    ShortcutInventory, XfconfQueryInventory, Xfwm4Session, read_cached_monitors,
};
pub use crate::xfwm4::randr::{MonitorGeometry, ObservedMonitor};

mod server;
pub use server::*;

pub const ROOT: u32 = 0x1a2;
pub const SCREEN: (u16, u16) = (1920, 1080);
/// The first id the fake server hands out for an interned atom, above the
/// predefined ones.
pub const FIRST_ATOM: u32 = 0x100;

pub const X_GET_GEOMETRY: u8 = 14;
pub const X_GET_WINDOW_ATTRIBUTES: u8 = 3;
pub const X_GET_KEYBOARD_MAPPING: u8 = 101;
pub const X_GET_MODIFIER_MAPPING: u8 = 119;
pub const X_GRAB_POINTER: u8 = 26;
pub const X_GRAB_KEYBOARD: u8 = 31;
pub const X_GRAB_KEY: u8 = 33;
pub const X_QUERY_TREE: u8 = 15;
pub const X_INTERN_ATOM: u8 = 16;
pub const X_GET_ATOM_NAME: u8 = 17;
pub const X_GET_PROPERTY: u8 = 20;
pub const X_SEND_EVENT: u8 = 25;
pub const X_QUERY_POINTER: u8 = 38;
pub const X_WARP_POINTER: u8 = 41;
pub const X_TRANSLATE_COORDINATES: u8 = 40;
pub const X_GET_INPUT_FOCUS: u8 = 43;
pub const X_QUERY_EXTENSION: u8 = 98;
pub const X_CONFIGURE_WINDOW: u8 = 12;
pub const X_CHANGE_WINDOW_ATTRIBUTES: u8 = 2;

/// `ClientMessage` in `Xproto.h`: the event a `SendEvent` carries to the window manager.
const CLIENT_MESSAGE: u8 = 33;

/// The visual the scripted screen declares, and the one every window's attributes state.
pub const VISUAL: u32 = 0x21;

/// The keysyms the scripted keymap binds, one keycode each from `min_keycode` on: the letters
/// the conformance kit's chords use.
const SCRIPTED_KEYSYMS: [(u8, u32); 3] = [(8, 0x6a), (9, 0x6b), (10, 0x74)];

/// The major opcode the scripted server answers RandR on, and the event and error bases it
/// announces for it.
pub const RANDR_MAJOR: u8 = 140;
pub const RANDR_FIRST_EVENT: u8 = 89;
pub const RANDR_FIRST_ERROR: u8 = 147;

/// One output of the scripted server, as the RandR < 1.5 read path reads it: a connector
/// driving one CRTC, whose geometry and rotation state the monitor.
#[derive(Clone, Debug)]
pub struct ScriptOutput {
    pub id: u32,
    pub crtc: u32,
    pub name: &'static str,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub rotation: x11rb::protocol::randr::Rotation,
    pub primary: bool,
    /// The bytes of the `EDID` property; `None`: the output has no such property.
    pub edid: Option<Vec<u8>>,
}

/// The size `GetGeometry` answers, at the origin, for a window the window manager never moved.
pub const UNMOVED_SIZE: (u16, u16) = (400, 300);

/// What the fake server answers and sends.
///
/// Pattern: none; plain data the server thread reads.
#[derive(Default)]
pub struct Script {
    /// `(window, atom name)` → 32-bit items, for `GetProperty`.
    pub properties: HashMap<(u32, String), Vec<u32>>,
    /// Built from atom names once the session interned them.
    pub events: Vec<EventSpec>,
    /// Windows destroyed on the server: `GetGeometry` answers `BadDrawable`.
    pub gone: HashSet<u32>,
    /// Windows whose property read the server refuses with a refusal other
    /// than `BadWindow`: the client is alive, the read failed.
    pub refused: HashSet<u32>,
    /// Windows whose `ChangeWindowAttributes` (the event mask) the server
    /// refuses with `BadAccess`: the client is alive, the subscription failed.
    pub refused_masks: HashSet<u32>,
    /// Keycodes another client holds: `GrabKey` answers `BadAccess`.
    pub held_keys: HashSet<u8>,
    /// The button and modifier mask returned by `QueryPointer`.
    pub pointer_mask: u16,
    /// The window the server marks on all desktops when a request reaches it:
    /// the window manager's own reaction, applied at the send.
    pub sticky_on_send: Option<u32>,
    /// Whether the server applies the client messages it receives the way the window manager
    /// does; off leaves a delivered request unconfirmed.
    pub window_manager: bool,
    /// The frame each window was moved to by the window manager: `[x, y, width, height]`.
    pub frames: HashMap<u32, [i32; 4]>,
    /// The outputs RandR answers with; empty leaves the extension answering with none.
    pub outputs: Vec<ScriptOutput>,
    /// Whether the server hangs up at the next request instead of answering it, as an X
    /// server that went away does.
    pub hang_up: bool,
}

#[derive(Clone)]
pub enum EventSpec {
    ConfigureRoot,
    Configure(u32),
    Destroy(u32),
    Unmap(u32),
    Property(u32, &'static str),
    Enter(u32),
    Leave(u32, NotifyDetail),
    /// `MapNotify` of a window, with its `override_redirect` flag.
    Map(u32, bool),
    /// `ConfigureNotify` of a window, with its `override_redirect` flag.
    ConfigureOr(u32, bool),
}

/// Serves one session until either side hangs up ([`Script::hang_up`]); the drain's `QueryPointer` is
/// preceded by the scripted events, once. A write to a client that already
/// hung up ends the session like a failed read: `check()` returns on the
/// error of a void request without waiting for the sync reply behind it, so
/// the client may close before the server answers that sync.
pub fn serve(mut stream: UnixStream, server: Arc<Mutex<Server>>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut request = [0_u8; 12];
        if stream.read_exact(&mut request).is_err() {
            return;
        }
        stream.write_all(&setup()).expect("setup");
        let mut sequence: u16 = 0;
        loop {
            let mut header = [0_u8; 4];
            if stream.read_exact(&mut header).is_err() {
                return;
            }
            let words = usize::from(u16::from_le_bytes([header[2], header[3]]));
            let mut body = vec![0_u8; words.max(1) * 4];
            body[..4].copy_from_slice(&header);
            if stream.read_exact(&mut body[4..]).is_err() {
                return;
            }
            sequence = sequence.wrapping_add(1);
            let mut server = server.lock().unwrap();
            if server.script.hang_up {
                // Both directions: the client's next read sees end of stream.
                let _ = stream.shutdown(std::net::Shutdown::Both);
                return;
            }
            server.log.push(header[0]);
            if header[0] == X_GET_PROPERTY {
                server
                    .property_lengths
                    .push(u32::from_le_bytes(body[20..24].try_into().unwrap()));
            }
            if header[0] == X_GET_PROPERTY {
                server.property_reads.push((
                    u32::from_le_bytes(body[4..8].try_into().unwrap()),
                    u32::from_le_bytes(body[8..12].try_into().unwrap()),
                ));
            }
            if header[0] == X_SEND_EVENT
                && let Some(window) = server.script.sticky_on_send.take()
            {
                server
                    .script
                    .properties
                    .insert((window, "_NET_WM_DESKTOP".to_owned()), vec![0xFFFF_FFFF]);
            }
            if header[0] == X_SEND_EVENT
                && server.script.window_manager
                && let Some(event) = body.get(12..44)
            {
                server.apply_client_message(event);
            }
            if header[0] == X_QUERY_POINTER && !server.script.events.is_empty() {
                let events = std::mem::take(&mut server.script.events);
                for spec in &events {
                    let event = server.event(spec, sequence.wrapping_sub(1));
                    if stream.write_all(&event).is_err() {
                        return;
                    }
                }
            }
            let window = body
                .get(4..8)
                .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()));
            if header[0] == X_GET_PROPERTY
                && window.is_some_and(|window| server.script.refused.contains(&window))
            {
                let window = window.unwrap();
                let mut error = [0_u8; 32];
                // `BadAlloc`: the server refuses the read, the window is there.
                error[1] = 11;
                error[2..4].copy_from_slice(&sequence.to_le_bytes());
                error[4..8].copy_from_slice(&window.to_le_bytes());
                error[10] = header[0];
                if stream.write_all(&error).is_err() {
                    return;
                }
                continue;
            }
            if header[0] == X_CHANGE_WINDOW_ATTRIBUTES
                && window.is_some_and(|window| server.script.refused_masks.contains(&window))
            {
                let mut error = [0_u8; 32];
                // `BadAccess`: another client already selected the exclusive
                // event the mask asks for.
                error[1] = 10;
                error[2..4].copy_from_slice(&sequence.to_le_bytes());
                error[4..8].copy_from_slice(&window.unwrap().to_le_bytes());
                error[10] = header[0];
                if stream.write_all(&error).is_err() {
                    return;
                }
                continue;
            }
            if header[0] == X_GRAB_KEY && server.script.held_keys.contains(&body[10]) {
                let mut error = [0_u8; 32];
                // `BadAccess`: another client holds the key.
                error[1] = 10;
                error[2..4].copy_from_slice(&sequence.to_le_bytes());
                error[10] = header[0];
                if stream.write_all(&error).is_err() {
                    return;
                }
                continue;
            }
            if matches!(
                header[0],
                X_GET_GEOMETRY
                    | X_GET_PROPERTY
                    | X_CHANGE_WINDOW_ATTRIBUTES
                    | X_GET_WINDOW_ATTRIBUTES
            ) && window.is_some_and(|window| server.script.gone.contains(&window))
            {
                let window = window.unwrap();
                let mut error = [0_u8; 32];
                // A destroyed window answers GetGeometry with BadDrawable and
                // GetProperty and ChangeWindowAttributes with BadWindow.
                error[1] = if header[0] == X_GET_GEOMETRY { 9 } else { 3 };
                error[2..4].copy_from_slice(&sequence.to_le_bytes());
                error[4..8].copy_from_slice(&window.to_le_bytes());
                error[10] = header[0];
                if stream.write_all(&error).is_err() {
                    return;
                }
                continue;
            }
            if let Some(reply) = server.answer(header[0], &body, sequence)
                && stream.write_all(&reply).is_err()
            {
                return;
            }
        }
    })
}

/// A session over the scripted server, and the server.
pub fn session(script: Script) -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    let (session, server, thread) = session_with_clock(script, Arc::new(SystemClock));
    (session, server, thread)
}

pub fn session_with_clock(
    script: Script,
    clock: Arc<dyn Clock>,
) -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    let (client, server_end) = UnixStream::pair().expect("socket pair");
    let server = Arc::new(Mutex::new(Server {
        script,
        ..Server::default()
    }));
    let thread = serve(server_end, Arc::clone(&server));
    let stream = DefaultStream::from_unix_stream(client).expect("stream").0;
    let connection = RustConnection::connect_to_stream(stream, 0).expect("scripted connection");
    // RandR stays out: the cache is driven directly.
    let session = Xfwm4Session::for_tests(connection, ROOT, clock, false);
    (session, server, thread)
}

/// A session over the scripted server whose output facets are handed out: the RandR replies
/// of `script.outputs` are what `outputs()` and `rotation()` read.
pub fn session_with_outputs(
    script: Script,
    clock: Arc<dyn Clock>,
) -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    session_with_outputs_and_inventory(script, clock, Arc::new(XfconfQueryInventory))
}

/// [`session_with_outputs`] whose shortcut inventory is `inventory`.
pub fn session_with_outputs_and_inventory(
    script: Script,
    clock: Arc<dyn Clock>,
    inventory: Arc<dyn ShortcutInventory>,
) -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    let (client, server_end) = UnixStream::pair().expect("socket pair");
    let server = Arc::new(Mutex::new(Server {
        script,
        ..Server::default()
    }));
    let thread = serve(server_end, Arc::clone(&server));
    let stream = DefaultStream::from_unix_stream(client).expect("stream").0;
    let connection = RustConnection::connect_to_stream(stream, 0).expect("scripted connection");
    let session = Xfwm4Session::for_tests_with_inventory(connection, ROOT, clock, true, inventory);
    (session, server, thread)
}

/// One drain of the scripted events.
pub fn drain(
    session: &Xfwm4Session,
    server: &Mutex<Server>,
    events: Vec<EventSpec>,
) -> Vec<BackendEvent> {
    server.lock().unwrap().script.events = events;
    session.events().expect("the scripted drain succeeds")
}

pub fn root_list(window_ids: &[u32]) -> Vec<u32> {
    window_ids.to_vec()
}

pub fn monitor() -> ObservedMonitor {
    ObservedMonitor {
        edid: None,
        name: "eDP-1".to_owned(),
        primary: true,
        geometry: MonitorGeometry {
            x: 0,
            y: 0,
            width: u32::from(SCREEN.0),
            height: u32::from(SCREEN.1),
        },
        connectors: vec!["eDP-1".to_owned()],
        size_mm: (0, 0),
    }
}

/// Reads the outputs through the session cache, counting the real reads.
pub fn cached_read(session: &Xfwm4Session, reads: &Cell<u32>) {
    let root = tessera_core::geometry::Rect::new(0, 0, u32::from(SCREEN.0), u32::from(SCREEN.1))
        .expect("root");
    let monitors: Result<_, ()> = read_cached_monitors(&session.inner, root, || {
        reads.set(reads.get() + 1);
        Ok(vec![monitor()])
    });
    assert_eq!(monitors, Ok(vec![monitor()]));
}

pub fn script_desktops(script: &mut Script, clients: &[u32]) {
    for (name, items) in [
        ("_NET_NUMBER_OF_DESKTOPS", vec![1]),
        ("_NET_CURRENT_DESKTOP", vec![0]),
        ("_NET_CLIENT_LIST", root_list(clients)),
    ] {
        script.properties.insert((ROOT, name.to_owned()), items);
    }
    // xfwm4 writes `_NET_WM_STATE` on every client it manages, an empty list included.
    for client in clients {
        script
            .properties
            .entry((*client, "_NET_WM_STATE".to_owned()))
            .or_default();
    }
}

pub fn names_window(event: &BackendEvent, window: WindowId) -> bool {
    match event {
        BackendEvent::WindowAppeared(id)
        | BackendEvent::WindowDisappeared(id)
        | BackendEvent::WindowMetadataChanged(id)
        | BackendEvent::WindowClicked(id)
        | BackendEvent::PointerEntered(id) => *id == window,
        BackendEvent::WindowFrameChanged { window: id, .. }
        | BackendEvent::WindowStateChanged { window: id, .. }
        | BackendEvent::WindowDragged { window: id, .. }
        | BackendEvent::WindowDropped { window: id, .. }
        | BackendEvent::WindowResizedByMouse { window: id, .. } => *id == window,
        BackendEvent::ActiveWindowChanged(id) => *id == Some(window),
        _ => false,
    }
}
