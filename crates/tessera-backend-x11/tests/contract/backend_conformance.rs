// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The Xfce (xfwm4) backend passes the whole backend contract: the thin binding of the
//! conformance kit over the production `Xfwm4Session` on the live session's private display.
//!
//! Requires a live Xfce session (profile `x11`, or `all` with its private D-Bus for the shortcut
//! operations); elsewhere it prints `UNRUN` and returns, never a pass.

use crate::common::{self, wm_restart::WmRestart};

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::mem::DropGuard;
use std::os::fd::BorrowedFd;
use std::process::{Command, Stdio};

use std::sync::{Arc, OnceLock};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::facets::WorkAreaSource;
use tessera_backend::timing::{BackendTimings, PICK_TIMEOUT};
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendSlug, CapabilityReport, OutputHandle,
    OutputId, OutputInfo, SupportProfile, WindowId, WindowSizeLimits,
};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    Check, ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, run,
};
use tessera_backend_test_support::contract::monitors::NativeMonitor;
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_backend_x11::XFWM4_SLUG;
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect, Rotation};
use tessera_core::rules::{ManageabilityFacts, TitleKnowledge};
use x11rb::connection::Connection;
use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, PropMode, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

fn binary_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

/// A connection to the private display that lives for the whole run.
fn shared_connection() -> &'static RustConnection {
    static CONNECTION: OnceLock<RustConnection> = OnceLock::new();
    CONNECTION.get_or_init(|| common::connect().0)
}

/// Names `window` so it carries the title an application window has.
fn name(connection: &RustConnection, window: Window, title: &str) {
    connection
        .change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            title.as_bytes(),
        )
        .expect("WM_NAME");
}

/// The rotation every active CRTC of the display reports, read from RandR itself.
fn native_rotation(connection: &RustConnection, root: Window) -> Rotation {
    let resources = connection
        .randr_get_screen_resources_current(root)
        .expect("screen resources")
        .reply()
        .expect("screen resources reply");
    let mut rotations: Vec<Rotation> = resources
        .crtcs
        .iter()
        .filter_map(|crtc| {
            let info = connection
                .randr_get_crtc_info(*crtc, resources.config_timestamp)
                .ok()?
                .reply()
                .ok()?;
            (info.mode != 0).then(|| {
                let raw = u16::from(info.rotation);
                if raw & u16::from(randr::Rotation::ROTATE90) != 0 {
                    Rotation::Rotate90
                } else if raw & u16::from(randr::Rotation::ROTATE180) != 0 {
                    Rotation::Rotate180
                } else if raw & u16::from(randr::Rotation::ROTATE270) != 0 {
                    Rotation::Rotate270
                } else {
                    Rotation::Normal
                }
            })
        })
        .collect();
    rotations.dedup();
    assert_eq!(
        rotations.len(),
        1,
        "the fixture display mixes rotations: {rotations:?}"
    );
    rotations[0]
}

/// The 32-bit items of `property` on `window`, read from the X server itself; empty when absent.
fn cardinals(connection: &RustConnection, window: Window, property: &str) -> Vec<u32> {
    let Some(atom) = connection
        .intern_atom(true, property.as_bytes())
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| reply.atom)
        .filter(|atom| *atom != x11rb::NONE)
    else {
        return Vec::new();
    };
    connection
        .get_property(false, window, atom, AtomEnum::ANY, 0, 1024)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default()
}

/// What the X server and xfwm4 hold for the fixture session, read on the harness's own
/// connection, never through the adapter: `window`'s client geometry in root coordinates grown
/// by xfwm4's `_NET_FRAME_EXTENTS`, the root's EWMH focus and desktops, the pointer and the
/// active RandR monitors. The harness sets no `WM_NORMAL_HINTS`, so the window declares no size
/// limit; a hint someone else set leaves the limits unjudged.
fn native_facts(connection: &RustConnection, root: Window, window: Window) -> NativeFacts {
    let frame = (|| {
        let geometry = connection.get_geometry(window).ok()?.reply().ok()?;
        let origin = connection
            .translate_coordinates(window, root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let extents = cardinals(connection, window, "_NET_FRAME_EXTENTS");
        let [left, right, top, bottom] =
            <[u32; 4]>::try_from(extents.as_slice()).unwrap_or_default();
        Rect::new(
            i32::from(origin.dst_x) - i32::try_from(left).ok()?,
            i32::from(origin.dst_y) - i32::try_from(top).ok()?,
            u32::from(geometry.width) + left + right,
            u32::from(geometry.height) + top + bottom,
        )
    })();
    let pointer = connection
        .query_pointer(root)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| Point::new(i32::from(reply.root_x), i32::from(reply.root_y)));
    let output_frames = connection
        .randr_get_monitors(root, true)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| {
            reply
                .monitors
                .iter()
                .filter_map(|monitor| {
                    Rect::new(
                        i32::from(monitor.x),
                        i32::from(monitor.y),
                        u32::from(monitor.width),
                        u32::from(monitor.height),
                    )
                })
                .collect()
        });
    let hinted = !cardinals(connection, window, "WM_NORMAL_HINTS").is_empty();
    NativeFacts {
        frame,
        focused: Some(
            cardinals(connection, root, "_NET_ACTIVE_WINDOW")
                .first()
                .filter(|active| **active != x11rb::NONE)
                .map(|active| WindowId::new(u64::from(*active))),
        ),
        pointer,
        size_limits: (!hinted).then(WindowSizeLimits::default),
        output_frames,
        workspaces: cardinals(connection, root, "_NET_NUMBER_OF_DESKTOPS")
            .first()
            .map(|count| (0..*count).map(WorkspaceId::new).collect()),
        active_workspace: cardinals(connection, root, "_NET_CURRENT_DESKTOP")
            .first()
            .map(|index| WorkspaceId::new(*index)),
    }
}

fn create_window(connection: &RustConnection, root: Window) -> Window {
    create_window_at(connection, root, 0, 0)
}

fn create_window_at(connection: &RustConnection, root: Window, x: i16, y: i16) -> Window {
    let screen = &connection.setup().roots[0];
    let window = connection.generate_id().expect("window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            x,
            y,
            400,
            300,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().background_pixel(screen.white_pixel),
        )
        .expect("create fixture window");
    window
}

/// Whether the session's descriptor is readable right now.
pub(super) fn readable_now(fd: BorrowedFd<'_>) -> bool {
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    poll(&mut fds, Some(&zero)).is_ok_and(|ready| ready == 1)
}

/// Marks `window` as drawing its own title bar (`_GTK_FRAME_EXTENTS`), which
/// Xfwm4 cannot undecorate: the adapter must refuse it.
fn mark_client_side(connection: &RustConnection, window: Window) {
    let atom = connection
        .intern_atom(false, b"_GTK_FRAME_EXTENTS")
        .expect("intern")
        .reply()
        .expect("atom")
        .atom;
    connection
        .change_property32(
            PropMode::REPLACE,
            window,
            atom,
            AtomEnum::CARDINAL,
            &[10, 10, 10, 10],
        )
        .expect("_GTK_FRAME_EXTENTS");
}

fn wait_for<T: std::fmt::Debug>(what: &str, observed: impl FnMut() -> Option<T>) -> T {
    common::wait_until(what, common::DEADLINE, observed, Option::is_some)
        .expect("wait_until returned a satisfied observation")
}

fn atom(connection: &RustConnection, name: &str) -> u32 {
    connection
        .intern_atom(false, name.as_bytes())
        .expect("intern")
        .reply()
        .expect("intern reply")
        .atom
}

/// The `_NET_WM_STATE` atoms xfwm4 holds for the window of `role`.
fn role_states(role: Role) -> &'static [&'static str] {
    match role {
        Role::Minimized => &["_NET_WM_STATE_HIDDEN"],
        Role::Fullscreen => &["_NET_WM_STATE_FULLSCREEN"],
        Role::Maximized => &[
            "_NET_WM_STATE_MAXIMIZED_HORZ",
            "_NET_WM_STATE_MAXIMIZED_VERT",
        ],
        Role::Sticky => &["_NET_WM_STATE_STICKY"],
        Role::Transient => &["_NET_WM_STATE_MODAL"],
        Role::Ordinary | Role::OtherWorkspace => &[],
    }
}

/// The `_NET_WM_DESKTOP` of the window of `role`: the second desktop, every desktop, or the first.
fn role_desktop(role: Role) -> u32 {
    match role {
        Role::OtherWorkspace => 1,
        Role::Sticky => 0xFFFF_FFFF,
        _ => 0,
    }
}

/// Asks xfwm4 for `message` on the root, as a pager does.
fn root_message(connection: &RustConnection, root: Window, message: &str, data: [u32; 5]) {
    let event = ClientMessageEvent::new(32, root, atom(connection, message), data);
    connection
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .expect("root client message");
}

/// Two desktops at least, the first one current.
fn two_desktops(connection: &RustConnection, root: Window) {
    let count = cardinals(connection, root, "_NET_NUMBER_OF_DESKTOPS")
        .first()
        .copied()
        .unwrap_or(0);
    if count < 2 {
        root_message(connection, root, "_NET_NUMBER_OF_DESKTOPS", [2, 0, 0, 0, 0]);
    }
    root_message(
        connection,
        root,
        "_NET_CURRENT_DESKTOP",
        [0, x11rb::CURRENT_TIME, 0, 0, 0],
    );
    connection.flush().expect("flush the desktop requests");
    common::wait_for(common::DEADLINE, || {
        cardinals(connection, root, "_NET_NUMBER_OF_DESKTOPS")
            .first()
            .is_some_and(|count| *count >= 2)
            && cardinals(connection, root, "_NET_CURRENT_DESKTOP").first() == Some(&0)
    });
}

/// ICCCM 4.1.2.4 `WM_HINTS` flag of the initial state.
const STATE_HINT: u32 = 2;

/// One mapped window per role, each with the initial state its client asks xfwm4 for before the
/// map: `_NET_WM_STATE`, `_NET_WM_DESKTOP`, an iconic `WM_HINTS` for the minimized one and a
/// `WM_TRANSIENT_FOR` the ordinary one for the modal one. The maximized window starts on
/// `second_output` when the display has one.
fn open_roles(
    connection: &RustConnection,
    root: Window,
    second_output: Option<(i16, i16)>,
) -> Vec<(Role, Window)> {
    let mut windows: Vec<(Role, Window)> = Vec::new();
    for role in Role::ALL.iter().copied() {
        let (x, y) = match (role, second_output) {
            (Role::Maximized, Some(origin)) => origin,
            _ => (0, 0),
        };
        let window = create_window_at(connection, root, x, y);
        name(connection, window, &format!("{role:?}"));
        // Without a position hint xfwm4 places a new window on the output under the pointer.
        if role == Role::Maximized && second_output.is_some() {
            WmSizeHints {
                position: Some((
                    WmSizeHintsSpecification::UserSpecified,
                    i32::from(x),
                    i32::from(y),
                )),
                ..WmSizeHints::default()
            }
            .set_normal_hints(connection, window)
            .expect("WM_NORMAL_HINTS");
        }
        let states: Vec<u32> = role_states(role)
            .iter()
            .map(|state| atom(connection, state))
            .collect();
        connection
            .change_property32(
                PropMode::REPLACE,
                window,
                atom(connection, "_NET_WM_STATE"),
                AtomEnum::ATOM,
                &states,
            )
            .expect("_NET_WM_STATE");
        connection
            .change_property32(
                PropMode::REPLACE,
                window,
                atom(connection, "_NET_WM_DESKTOP"),
                AtomEnum::CARDINAL,
                &[role_desktop(role)],
            )
            .expect("_NET_WM_DESKTOP");
        if role == Role::Minimized {
            connection
                .change_property32(
                    PropMode::REPLACE,
                    window,
                    AtomEnum::WM_HINTS,
                    AtomEnum::WM_HINTS,
                    &[STATE_HINT, 0, ICONIC_STATE, 0, 0, 0, 0, 0, 0],
                )
                .expect("WM_HINTS");
        }
        if role == Role::Transient
            && let Some((_, ordinary)) = windows.first()
        {
            connection
                .change_property32(
                    PropMode::REPLACE,
                    window,
                    AtomEnum::WM_TRANSIENT_FOR,
                    AtomEnum::WINDOW,
                    &[*ordinary],
                )
                .expect("WM_TRANSIENT_FOR");
        }
        connection.map_window(window).expect("map role window");
        windows.push((role, window));
    }
    connection.flush().expect("flush role windows");
    windows
}

/// Whether xfwm4 manages the window of `role` in the state and on the desktop it was asked for.
fn role_settled(connection: &RustConnection, root: Window, role: Role, window: Window) -> bool {
    let states = cardinals(connection, window, "_NET_WM_STATE");
    cardinals(connection, root, "_NET_CLIENT_LIST").contains(&window)
        && role_states(role)
            .iter()
            .all(|state| states.contains(&atom(connection, state)))
        && cardinals(connection, window, "_NET_WM_DESKTOP").first() == Some(&role_desktop(role))
}

/// The resource base of every X client this process holds, by the X-Resource extension.
fn own_clients(connection: &RustConnection) -> BTreeSet<u32> {
    let pid = std::process::id();
    connection
        .res_query_client_ids(&[ClientIdSpec {
            client: 0,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        }])
        .expect("query client ids")
        .reply()
        .expect("the server has the X-Resource extension")
        .ids
        .into_iter()
        .filter(|id| id.value.first() == Some(&pid))
        .map(|id| id.spec.client)
        .collect()
}

/// Every socket descriptor this process holds, by `/proc/self/fd`.
fn own_sockets() -> BTreeSet<i32> {
    std::fs::read_dir("/proc/self/fd")
        .expect("/proc/self/fd")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let target = std::fs::read_link(entry.path()).ok()?;
            target
                .to_str()?
                .starts_with("socket:")
                .then(|| entry.file_name().to_str()?.parse().ok())?
        })
        .collect()
}

/// The session `open` made last: its backend, the X clients and sockets the backend opened, the
/// fixture's own connection and the window of each role.
struct Opened {
    backend: &'static tessera_backend::BackendSession,
    peers: BTreeSet<u32>,
    sockets: BTreeSet<i32>,
    connection: &'static RustConnection,
    windows: Vec<(Role, Window)>,
}

/// The session the harness opened last, which the faults are performed on and drained from.
#[derive(Default)]
struct XfceHarness {
    opened: RefCell<Option<Opened>>,
    restart: RefCell<Option<WmRestart>>,
}

/// ICCCM 4.1.3.1 `WM_STATE` values of a window its client shows.
const NORMAL_STATE: u32 = 1;
const ICONIC_STATE: u32 = 3;

/// A backend of the private display that lives for the whole run.
fn leaked_backend() -> &'static tessera_backend::BackendSession {
    Box::leak(Box::new(
        tessera_backend_x11::registry()
            .select(None)
            .expect("Xfwm4 serves this display"),
    ))
}

impl ConformanceHarness for XfceHarness {
    fn slug(&self) -> BackendSlug {
        XFWM4_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Xfce
    }

    // Without `xfconf-query` the declaration drops the hotkey operations its facets still offer.
    fn waivers(&self) -> Vec<Waiver> {
        if binary_available("xfconf-query") {
            return Vec::new();
        }
        vec![Waiver {
            check: Check::DerivedCapabilities,
            since: "2026-12-12",
            reason: "without xfconf-query the declaration drops the hotkey operations the \
                     session's facets still offer",
        }]
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    // xfwm4 publishes every fact through EWMH and ICCCM.

    /// Each fault is one the X server and xfwm4 produce themselves: unchanged `_NET_WM_STATE`
    /// rewrites, a destroyed client, the adapter's X connection closed under it and
    /// `xfwm4 --replace`. Each waits until the server has carried it out.
    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let opened = opened.as_ref().expect("a session is open");
        let connection = opened.connection;
        let root = connection.setup().roots[0].root;
        match fault {
            Fault::EventFlood => {
                let state = atom(connection, "_NET_WM_STATE");
                for _ in 0..3 {
                    for (_, window) in &opened.windows {
                        let held = cardinals(connection, *window, "_NET_WM_STATE");
                        connection
                            .change_property32(
                                PropMode::REPLACE,
                                *window,
                                state,
                                AtomEnum::ATOM,
                                &held,
                            )
                            .expect("rewrite _NET_WM_STATE");
                    }
                }
                connection.sync().expect("sync the rewrites");
            }
            Fault::WindowVanishesMidRequest => {
                let (_, ordinary) = opened.windows[0];
                connection
                    .destroy_window(ordinary)
                    .expect("destroy the ordinary window");
                connection.flush().expect("flush the destroyed window");
                common::live_window::wait_until_unmanaged(connection, root, ordinary);
            }
            Fault::PeerDrop => {
                // The adapter owns only server-allocated resources (its event selections), which
                // `KillClient` refuses with `BadValue`; the connection is closed under it instead,
                // through a duplicate of its descriptor, so the X server drops the client.
                let process = rustix::process::pidfd_open(
                    rustix::process::getpid(),
                    rustix::process::PidfdFlags::empty(),
                )
                .expect("pidfd of this process");
                for socket in &opened.sockets {
                    let duplicate = rustix::process::pidfd_getfd(
                        &process,
                        *socket,
                        rustix::process::PidfdGetfdFlags::empty(),
                    )
                    .expect("duplicate the adapter's socket");
                    rustix::net::shutdown(&duplicate, rustix::net::Shutdown::Both)
                        .expect("close the adapter's connection");
                }
                assert!(
                    common::wait_for(common::DEADLINE, || own_clients(connection)
                        .is_disjoint(&opened.peers)),
                    "the X server kept the adapter's connection"
                );
            }
            Fault::RestartedSession => {
                let mut restart = self.restart.borrow_mut();
                assert!(restart.is_none(), "the restart fault is already active");
                *restart = Some(WmRestart::start());
            }
            Fault::PermissionRevoked => {
                return Injection::Inapplicable {
                    reason: "X11 grants no session-wide permission to revoke",
                };
            }
        }
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let opened = self.opened.borrow();
        opened
            .as_ref()
            .expect("a session is open")
            .backend
            .driver()
            .events()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    // The window's own X properties: shown by its client, named, transient for another window.
    // xfwm4 unmaps a client on another desktop or iconified, so the map state says nothing about
    // whether the client shows the window: its ICCCM `WM_STATE` does (Normal or Iconic, never
    // Withdrawn), and the inventory lists every desktop and iconified windows too.
    fn listing_facts(&self, window: WindowId) -> ManageabilityFacts {
        let connection = shared_connection();
        let id = Window::try_from(window.raw()).expect("an X window id");
        let shown = matches!(
            cardinals(connection, id, "WM_STATE").first(),
            Some(&NORMAL_STATE | &ICONIC_STATE)
        );
        let property = |property: AtomEnum, kind: AtomEnum| {
            connection
                .get_property(false, id, property, kind, 0, 1024)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| reply.value)
                .unwrap_or_default()
        };
        let named = !property(AtomEnum::WM_NAME, AtomEnum::ANY).is_empty();
        ManageabilityFacts {
            visible: shown,
            title: if named {
                TitleKnowledge::Present
            } else {
                TitleKnowledge::Absent
            },
            transient: !property(AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW).is_empty(),
            ..ManageabilityFacts::default()
        }
    }

    // The private display takes no monitor with an EDID; the scripted server does.
    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        crate::fake_conformance::scripted_monitors(connected)
    }

    // Two sessions of the same display list its outputs; RandR states their rotation.
    fn output_transition(&self) -> OutputTransition<'_> {
        let connection = shared_connection();
        let root = connection.setup().roots[0].root;
        let before = leaked_backend();
        let after = leaked_backend();
        let listed = before
            .driver()
            .output_enumeration()
            .expect("output enumeration")
            .outputs()
            .expect("outputs");
        OutputTransition {
            output: listed[0].output,
            before: listed,
            after: after
                .driver()
                .output_enumeration()
                .expect("output enumeration")
                .outputs()
                .expect("outputs"),
            geometry: before.driver().output_geometry().expect("output geometry"),
            native_rotation: Some(native_rotation(connection, root)),
        }
    }

    // A dock 24 pixels taller than any top panel the session already has; xfwm4 keeps the
    // largest top strut, states the work area it leaves in `_NET_WORKAREA` and keeps frames
    // out of the strut itself.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let connection = shared_connection();
        let screen = &connection.setup().roots[0];
        let root = screen.root;
        let reserved = cardinals(connection, root, "_NET_WORKAREA")
            .get(1)
            .copied()
            .unwrap_or(0);
        let panel = reserved + 24;
        let atom = |name: &str| atom(connection, name);
        let dock = create_window(connection, root);
        connection
            .change_property32(
                PropMode::REPLACE,
                dock,
                atom("_NET_WM_WINDOW_TYPE"),
                AtomEnum::ATOM,
                &[atom("_NET_WM_WINDOW_TYPE_DOCK")],
            )
            .expect("_NET_WM_WINDOW_TYPE");
        let right = u32::from(screen.width_in_pixels) - 1;
        connection
            .change_property32(
                PropMode::REPLACE,
                dock,
                atom("_NET_WM_STRUT_PARTIAL"),
                AtomEnum::CARDINAL,
                &[0, 0, panel, 0, 0, 0, 0, 0, 0, right, 0, 0],
            )
            .expect("_NET_WM_STRUT_PARTIAL");
        connection.map_window(dock).expect("map dock");
        connection.flush().expect("flush dock");
        assert!(
            common::wait_for(common::DEADLINE, || {
                cardinals(connection, root, "_NET_WORKAREA").get(1) == Some(&panel)
            }),
            "xfwm4 never reserved the dock strut"
        );
        let native = cardinals(connection, root, "_NET_WORKAREA");
        let backend = leaked_backend();
        let first = backend
            .driver()
            .output_enumeration()
            .expect("output enumeration")
            .outputs()
            .expect("outputs")
            .swap_remove(0);
        // `_NET_WORKAREA` spans the whole desktop (every output); the work area of one output is
        // its part inside that output's RandR monitor.
        let frame = first.frame.expect("the first output's frame");
        let monitors = connection
            .randr_get_monitors(root, true)
            .expect("monitors")
            .reply()
            .expect("monitors reply")
            .monitors;
        assert!(
            monitors.iter().any(|monitor| Rect::new(
                i32::from(monitor.x),
                i32::from(monitor.y),
                u32::from(monitor.width),
                u32::from(monitor.height),
            ) == Some(frame)),
            "the first output {frame:?} is no RandR monitor"
        );
        let desktop = Rect::new(
            i32::try_from(native[0]).expect("x"),
            i32::try_from(native[1]).expect("y"),
            native[2],
            native[3],
        )
        .expect("_NET_WORKAREA");
        ReservedEdge {
            geometry: backend.driver().output_geometry().expect("output geometry"),
            output: first.output,
            native_work_area: desktop
                .intersection(frame)
                .expect("the work area overlaps the first output"),
            native_source: WorkAreaSource::PlatformEnforcedReservation,
        }
    }

    fn tombstone_session(&self, clock: &FakeClock) -> TombstoneSession<'_> {
        let connection = shared_connection();
        let root = connection.setup().roots[0].root;
        let window = create_window(connection, root);
        name(connection, window, "tombstone");
        connection
            .map_window(window)
            .expect("map the tombstone window");
        connection.flush().expect("flush the tombstone window");
        let session: &'static tessera_backend_x11::TracedSession = Box::leak(Box::new(
            tessera_backend_x11::open_traced_session(Arc::new(clock.clone()))
                .expect("a traced session"),
        ));
        let id = WindowId::new(u64::from(window));
        wait_for("Xfwm4 manages the tombstone window", || {
            session.driver().snapshot().ok()?.window(id).map(|_| ())
        });
        TombstoneSession {
            session: session.driver(),
            window: id,
            remove: Box::new(move || {
                connection
                    .destroy_window(window)
                    .expect("destroy the tombstone window");
                connection.flush().expect("flush the destroyed window");
                common::live_window::wait_until_unmanaged(connection, root, window);
            }),
        }
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let xfconf_available = binary_available("xfconf-query");
        // The windows of the session opened before leave with it.
        if let Some(previous) = self.opened.take() {
            for (_, window) in previous.windows {
                let _ = previous.connection.destroy_window(window);
            }
            let _ = previous.connection.flush();
        }
        // The connection and the fixture windows live for the whole run.
        let (connection, _) = common::connect();
        let connection: &'static RustConnection = Box::leak(Box::new(connection));
        let root = connection.setup().roots[0].root;
        two_desktops(connection, root);
        let monitors = connection
            .randr_get_monitors(root, true)
            .expect("monitors")
            .reply()
            .expect("monitors reply")
            .monitors;
        let windows = open_roles(
            connection,
            root,
            monitors.get(1).map(|monitor| (monitor.x, monitor.y)),
        );
        // A window xfwm4 leaves in another state is the kit's to report, not the fixture's.
        common::wait_for(common::DEADLINE, || {
            windows
                .iter()
                .all(|(role, window)| role_settled(connection, root, *role, *window))
        });
        let first = create_window(connection, root);
        let second = create_window(connection, root);
        let client_side = create_window(connection, root);
        mark_client_side(connection, client_side);
        for (window, title) in [
            (first, "first"),
            (second, "second"),
            (client_side, "client side"),
        ] {
            name(connection, window, title);
            connection.map_window(window).expect("map fixture window");
        }
        connection.flush().expect("flush fixture windows");
        // A window the window manager never managed: destroyed before it can be mapped.
        let gone = create_window(connection, root);
        connection
            .destroy_window(gone)
            .expect("destroy the unmanaged window");
        connection.flush().expect("flush the destroyed window");

        wait_for("Xfwm4 manages the fixture windows", || {
            let snapshot = tessera_backend_x11::registry()
                .select(None)
                .ok()?
                .snapshot()
                .ok()?;
            let ids: Vec<WindowId> = snapshot.windows.iter().map(|info| info.window).collect();
            [first, second, client_side]
                .iter()
                .all(|window| ids.contains(&WindowId::new(u64::from(*window))))
                .then_some(())
        });
        let others = own_clients(connection);
        let other_sockets = own_sockets();
        let backend = tessera_backend_x11::registry()
            .select(None)
            .expect("Xfwm4 serves this display");
        let backend: &'static tessera_backend::BackendSession = Box::leak(Box::new(backend));
        let peers = own_clients(connection)
            .difference(&others)
            .copied()
            .collect();
        let sockets = own_sockets().difference(&other_sockets).copied().collect();
        let declared = if xfconf_available {
            backend.capabilities()
        } else {
            CapabilityReport::from_operations(
                backend
                    .capabilities()
                    .operations()
                    .without(BackendOperation::GlobalHotkeyRegister)
                    .without(BackendOperation::GlobalHotkeyUnregister),
            )
        };
        let native = native_facts(shared_connection(), root, first);
        let outputs = backend
            .driver()
            .output_enumeration()
            .expect("output enumeration")
            .outputs()
            .expect("outputs");
        let population = Population {
            outputs: outputs.iter().take(2).map(|info| info.output).collect(),
            workspaces: vec![WorkspaceId::new(0), WorkspaceId::new(1)],
            windows: windows
                .iter()
                .map(|(role, window)| (*role, WindowId::new(u64::from(*window))))
                .collect(),
        };
        self.opened.replace(Some(Opened {
            backend,
            peers,
            sockets,
            connection,
            windows,
        }));
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(backend.driver()).with_readiness(readable_now),
            fixture: ContractFixture {
                window: WindowId::new(u64::from(first)),
                gone_window: WindowId::new(u64::from(gone)),
                unknown_workspace: WorkspaceId::new(999),
                unknown_output: OutputId::new(u64::MAX),
                occupied_chord: chord("t", true, true),
                refused_window: Some(WindowId::new(u64::from(client_side))),
                pick_timeout: Some(PICK_TIMEOUT),
                native,
            },
            declared,
            population,
        })
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_backend_passes_the_backend_contract() {
    if !common::require_profile("backend_conformance", &["x11", "x11-dummy"]) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let _shortcut_guard = seed_xfconf_shortcut();
    let found = run(&XfceHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}

/// Seeds the `<Primary><Alt>t` shortcut when `xfconf-query` is there and the
/// shortcut is not; the guard removes what it seeded on drop.
fn seed_xfconf_shortcut() -> DropGuard<bool, impl FnOnce(bool)> {
    let seeded = binary_available("xfconf-query") && {
        let already_existed = Command::new("xfconf-query")
            .args([
                "-c",
                "xfce4-keyboard-shortcuts",
                "-p",
                "/commands/custom/<Primary><Alt>t",
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !already_existed {
            let status = Command::new("xfconf-query")
                .args([
                    "-c",
                    "xfce4-keyboard-shortcuts",
                    "--create",
                    "-t",
                    "string",
                    "-p",
                    "/commands/custom/<Primary><Alt>t",
                    "-s",
                    "exo-open --launch TerminalEmulator",
                ])
                .status();
            assert!(
                status.is_ok_and(|s| s.success()),
                "failed to seed /commands/custom/<Primary><Alt>t via xfconf-query"
            );
        }
        !already_existed
    };
    DropGuard::new(seeded, |seeded| {
        if seeded {
            let _ = Command::new("xfconf-query")
                .args([
                    "-c",
                    "xfce4-keyboard-shortcuts",
                    "-p",
                    "/commands/custom/<Primary><Alt>t",
                    "-r",
                ])
                .status();
        }
    })
}
