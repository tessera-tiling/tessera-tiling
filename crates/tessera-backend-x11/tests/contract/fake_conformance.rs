// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The Xfce backend passes the whole backend contract over the scripted X server: the real
//! `Xfwm4Session` on a `RustConnection` to a scripted server, with no display and no window
//! manager. The same scripted server the `src_units` target drives answers here.
//!
//! The declaration is the whole operation set of a full session, so every check applies and
//! `capabilities.derived` confronts it with the facets the session really hands out.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use tessera_backend::WindowSizeLimits;
use tessera_backend::capabilities::{CapabilityReport, OperationSet};
use tessera_backend::facets::{OutputEnumeration, PickerFacet, WorkAreaSource};
use tessera_backend::operation::Clock;
use tessera_backend::registry::SessionDriver;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendError, BackendEvent, BackendSlug, OutputHandle, OutputId, OutputInfo, SupportProfile,
    WindowId,
};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    Check, ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts,
    run,
};
use tessera_backend_test_support::contract::monitors::{NativeMonitor, listed_monitors};
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_backend_x11::XFWM4_SLUG;
use tessera_backend_x11::session_internals::{ShortcutInventory, Xfwm4Session};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect, Rotation};
use tessera_core::rules::ManageabilityFacts;
use x11rb::protocol::randr::Rotation as X11Rotation;

use crate::scripted_x::{
    EventSpec, HashSet, ROOT, Script, ScriptOutput, Server, SystemClock, UNMOVED_SIZE, drain,
    script_desktops, session_with_outputs, session_with_outputs_and_inventory,
};

/// The window the fixture drives; the scripted server lists it and can remove it.
const WINDOW: u32 = 0x400;
const GONE: u32 = 0xdead;
const DP1: u32 = 0x200;
const HDMI1: u32 = 0x201;
/// The window manager's `_NET_SUPPORTING_WM_CHECK` window, and the one a restarted manager
/// publishes.
const WM_CHECK: u32 = 0x700;
const RESTARTED_WM_CHECK: u32 = 0x701;
/// One window of each fixture role.
const ROLES: [(Role, u32); 7] = [
    (Role::Ordinary, 0x401),
    (Role::Minimized, 0x402),
    (Role::Fullscreen, 0x403),
    (Role::Maximized, 0x404),
    (Role::OtherWorkspace, 0x405),
    (Role::Sticky, 0x406),
    (Role::Transient, 0x407),
];

/// Two outputs side by side inside the root, in the order `x` states them.
fn outputs(x: [i16; 2]) -> Vec<ScriptOutput> {
    vec![
        ScriptOutput {
            id: DP1,
            crtc: 0x300,
            name: "DP-1",
            x: x[0],
            y: 0,
            width: 960,
            height: 1080,
            rotation: X11Rotation::ROTATE0,
            primary: true,
            edid: None,
        },
        ScriptOutput {
            id: HDMI1,
            crtc: 0x301,
            name: "HDMI-1",
            x: x[1],
            y: 0,
            width: 960,
            height: 720,
            rotation: X11Rotation::ROTATE90,
            primary: false,
            edid: None,
        },
    ]
}

/// The script of one session: the fixture window, the outputs at `x`, the window the server
/// already destroyed, the active window and the window manager's own reactions.
fn script(x: [i16; 2]) -> Script {
    let mut script = Script {
        outputs: outputs(x),
        gone: HashSet::from([GONE]),
        window_manager: true,
        ..Script::default()
    };
    script_desktops(&mut script, &[WINDOW]);
    script
        .properties
        .insert((ROOT, "_NET_ACTIVE_WINDOW".to_owned()), vec![WINDOW]);
    script
}

/// The shortcut inventory the scripted session reads: one chord another client owns.
fn scripted_inventory() -> Arc<dyn ShortcutInventory> {
    Arc::new(
        |_clock: &dyn Clock| Ok("/commands/custom/<Primary><Alt>t xfce4-terminal\n".to_owned()),
    )
}

/// A session over the scripted server, kept for the whole run.
fn leaked_session(x: [i16; 2]) -> (&'static Xfwm4Session, &'static Arc<Mutex<Server>>) {
    let (session, server, _thread) =
        session_with_outputs_and_inventory(script(x), Arc::new(SystemClock), scripted_inventory());
    (Box::leak(Box::new(session)), Box::leak(Box::new(server)))
}

/// The outputs of a session whose server lists `connected`, with the bytes of each monitor in the
/// `EDID` property of its RandR output.
pub(crate) fn scripted_monitors(connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
    let mut script = script([0, 960]);
    script.outputs.truncate(connected.len());
    for (output, monitor) in script.outputs.iter_mut().zip(connected) {
        output.name = monitor.port;
        output.edid.clone_from(&monitor.edid);
    }
    let (session, _server, _thread) =
        session_with_outputs_and_inventory(script, Arc::new(SystemClock), scripted_inventory());
    listed_monitors(&session)
}

/// Adds the window of each role to the session the server runs: two desktops, the first one
/// current, and the `_NET_WM_STATE`, `_NET_WM_DESKTOP`, transient link and frame xfwm4 writes
/// for each window.
fn populate(server: &mut Server) {
    let atom = |server: &Server, name: &str| {
        *server
            .atoms
            .get(name)
            .unwrap_or_else(|| panic!("the session interned {name}"))
    };
    let clients: Vec<u32> = std::iter::once(WINDOW)
        .chain(ROLES.iter().map(|(_, window)| *window))
        .collect();
    script_desktops(&mut server.script, &clients);
    let root = [
        ("_NET_NUMBER_OF_DESKTOPS", vec![2]),
        ("_NET_SUPPORTING_WM_CHECK", vec![WM_CHECK]),
    ];
    for (name, items) in root {
        server
            .script
            .properties
            .insert((ROOT, name.to_owned()), items);
    }
    server.script.properties.insert(
        (WM_CHECK, "_NET_SUPPORTING_WM_CHECK".to_owned()),
        vec![WM_CHECK],
    );
    for (role, window) in ROLES {
        let states: &[&str] = match role {
            Role::Minimized => &["_NET_WM_STATE_HIDDEN"],
            Role::Fullscreen => &["_NET_WM_STATE_FULLSCREEN"],
            Role::Maximized => &[
                "_NET_WM_STATE_MAXIMIZED_HORZ",
                "_NET_WM_STATE_MAXIMIZED_VERT",
            ],
            Role::Sticky => &["_NET_WM_STATE_STICKY"],
            Role::Transient => &["_NET_WM_STATE_MODAL"],
            Role::Ordinary | Role::OtherWorkspace => &[],
        };
        let states = states.iter().map(|name| atom(server, name)).collect();
        let desktop = match role {
            Role::OtherWorkspace => 1,
            Role::Sticky => 0xFFFF_FFFF,
            _ => 0,
        };
        let properties = &mut server.script.properties;
        properties.insert((window, "_NET_WM_STATE".to_owned()), states);
        properties.insert((window, "_NET_WM_DESKTOP".to_owned()), vec![desktop]);
        if role == Role::Transient {
            properties.insert((window, "WM_TRANSIENT_FOR".to_owned()), vec![ROLES[0].1]);
        }
        let frame = match role {
            Role::Fullscreen => [0, 0, 960, 1080],
            Role::Maximized => [960, 0, 960, 720],
            _ => [0, 0, i32::from(UNMOVED_SIZE.0), i32::from(UNMOVED_SIZE.1)],
        };
        server.script.frames.insert(window, frame);
    }
}

/// What the scripted server holds: the fixture window's geometry, the root's EWMH properties and
/// the RandR CRTCs. `QueryPointer` answers the root origin, and the script sets no
/// `WM_NORMAL_HINTS`, so the window declares no size limit.
fn native_facts(server: &Server) -> NativeFacts {
    let script = &server.script;
    let root = |name: &str| script.properties.get(&(ROOT, name.to_owned()));
    let frame = script.frames.get(&WINDOW).map_or_else(
        || Rect::new(0, 0, u32::from(UNMOVED_SIZE.0), u32::from(UNMOVED_SIZE.1)),
        |[x, y, width, height]| {
            Rect::new(
                *x,
                *y,
                u32::try_from(*width).ok()?,
                u32::try_from(*height).ok()?,
            )
        },
    );
    let desktops = root("_NET_NUMBER_OF_DESKTOPS")
        .and_then(|items| items.first())
        .map(|count| (0..*count).map(WorkspaceId::new).collect());
    NativeFacts {
        frame,
        focused: Some(
            root("_NET_ACTIVE_WINDOW")
                .and_then(|items| items.first())
                .map(|window| WindowId::new(u64::from(*window))),
        ),
        pointer: Some(Point::new(0, 0)),
        size_limits: Some(WindowSizeLimits::default()),
        output_frames: Some(
            script
                .outputs
                .iter()
                .filter_map(|output| {
                    Rect::new(
                        i32::from(output.x),
                        i32::from(output.y),
                        u32::from(output.width),
                        u32::from(output.height),
                    )
                })
                .collect(),
        ),
        workspaces: desktops,
        active_workspace: root("_NET_CURRENT_DESKTOP")
            .and_then(|items| items.first())
            .map(|index| WorkspaceId::new(*index)),
    }
}

/// The session `open` made last and the scripted server behind it.
type Opened = (&'static Xfwm4Session, &'static Arc<Mutex<Server>>);

/// The session the harness opened last, which the faults are performed on and drained from.
#[derive(Default)]
struct ScriptedXfceHarness {
    opened: RefCell<Option<Opened>>,
}

impl ConformanceHarness for ScriptedXfceHarness {
    fn slug(&self) -> BackendSlug {
        XFWM4_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Xfce
    }

    fn open(&self, scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let (session, server) = leaked_session([0, 960]);
        let native = {
            let mut server = server.lock().expect("the scripted server");
            populate(&mut server);
            native_facts(&server)
        };
        if scenario != Scenario::Steady {
            // The session learns the clients and the manager before the fault, as a running one
            // has.
            drain(
                session,
                server,
                vec![
                    EventSpec::Property(ROOT, "_NET_CLIENT_LIST"),
                    EventSpec::Property(ROOT, "_NET_SUPPORTING_WM_CHECK"),
                ],
            );
        }
        self.opened.replace(Some((session, server)));
        let outputs = session.outputs().expect("output enumeration");
        let output = |name: &str| {
            outputs
                .iter()
                .find(|info| info.name == name)
                .expect("a scripted output")
                .output
        };
        let population = Population {
            outputs: vec![output("DP-1"), output("HDMI-1")],
            workspaces: vec![WorkspaceId::new(0), WorkspaceId::new(1)],
            windows: ROLES
                .iter()
                .map(|(role, window)| (*role, WindowId::new(u64::from(*window))))
                .collect(),
        };
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(session)
                .with_readiness(crate::backend_conformance::readable_now),
            fixture: ContractFixture {
                window: WindowId::new(u64::from(WINDOW)),
                gone_window: WindowId::new(u64::from(GONE)),
                unknown_workspace: WorkspaceId::new(999),
                unknown_output: OutputId::new(u64::MAX),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native,
            },
            declared: CapabilityReport::from_operations(OperationSet::all()),
            population,
        })
    }

    /// Each fault is what the X server itself would show: property changes, a destroyed client
    /// and a new window behind `_NET_SUPPORTING_WM_CHECK`.
    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let (_, server) = opened.as_ref().expect("a session is open");
        let mut server = server.lock().expect("the scripted server");
        let script = &mut server.script;
        match fault {
            Fault::EventFlood => {
                for _ in 0..3 {
                    for (_, window) in ROLES {
                        script
                            .events
                            .push(EventSpec::Property(window, "_NET_WM_STATE"));
                    }
                }
            }
            Fault::WindowVanishesMidRequest => {
                let ordinary = ROLES[0].1;
                script.gone.insert(ordinary);
                if let Some(clients) = script
                    .properties
                    .get_mut(&(ROOT, "_NET_CLIENT_LIST".to_owned()))
                {
                    clients.retain(|client| *client != ordinary);
                }
                script.events.push(EventSpec::Destroy(ordinary));
                script
                    .events
                    .push(EventSpec::Property(ROOT, "_NET_CLIENT_LIST"));
            }
            Fault::RestartedSession => {
                let properties = &mut script.properties;
                properties.insert(
                    (ROOT, "_NET_SUPPORTING_WM_CHECK".to_owned()),
                    vec![RESTARTED_WM_CHECK],
                );
                properties.insert(
                    (RESTARTED_WM_CHECK, "_NET_SUPPORTING_WM_CHECK".to_owned()),
                    vec![RESTARTED_WM_CHECK],
                );
                script
                    .events
                    .push(EventSpec::Property(ROOT, "_NET_SUPPORTING_WM_CHECK"));
            }
            Fault::PeerDrop => script.hang_up = true,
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
        let (session, _) = opened.as_ref().expect("a session is open");
        session.events()
    }

    fn waivers(&self) -> Vec<Waiver> {
        vec![Waiver {
            check: Check::Decorations,
            since: "2026-12-12",
            reason: "the scripted server plays no xfwm4 frame: it publishes no \
                         _NET_FRAME_EXTENTS and ignores _MOTIF_WM_HINTS, so the inventory \
                         carries no extents a hide or a restore could be observed in",
        }]
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    fn listing_facts(&self, _window: WindowId) -> ManageabilityFacts {
        ordinary_window_facts()
    }

    /// Two sessions list the same two displays in opposite order; `HDMI-1`'s CRTC states a
    /// quarter turn, which is what the adapter must report.
    fn output_transition(&self) -> OutputTransition<'_> {
        let (before, _) = leaked_session([0, 960]);
        let (after, _) = leaked_session([960, 0]);
        let listed = before.outputs().expect("output enumeration");
        let rotated = listed
            .iter()
            .find(|info| info.name == "HDMI-1")
            .expect("the scripted HDMI-1 output");
        OutputTransition {
            output: rotated.output,
            before: listed,
            after: after.outputs().expect("output enumeration"),
            geometry: before,
            native_rotation: Some(Rotation::Rotate90),
        }
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        scripted_monitors(connected)
    }

    /// A 32-pixel panel docked to the top of `DP-1`; xfwm4 keeps frames out of its strut.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        const PANEL: u32 = 0x600;
        let mut script = script([0, 960]);
        script_desktops(&mut script, &[WINDOW, PANEL]);
        script.frames.insert(PANEL, [0, 0, 960, 32]);
        script.properties.insert(
            (PANEL, "_NET_WM_STRUT_PARTIAL".to_owned()),
            vec![0, 0, 32, 0, 0, 0, 0, 0, 0, 959, 0, 0],
        );
        let (session, server, _thread) =
            session_with_outputs_and_inventory(script, Arc::new(SystemClock), scripted_inventory());
        let session: &'static Xfwm4Session = Box::leak(Box::new(session));
        {
            let mut server = server.lock().expect("the scripted server");
            let dock = server.atoms["_NET_WM_WINDOW_TYPE_DOCK"];
            server
                .script
                .properties
                .insert((PANEL, "_NET_WM_WINDOW_TYPE".to_owned()), vec![dock]);
        }
        let output = session
            .outputs()
            .expect("output enumeration")
            .into_iter()
            .find(|info| info.name == "DP-1")
            .expect("the scripted DP-1 output")
            .output;
        ReservedEdge {
            geometry: session,
            output,
            native_work_area: Rect::new(0, 32, 960, 1048).expect("rect"),
            native_source: WorkAreaSource::PlatformEnforcedReservation,
        }
    }

    /// A real session whose one window the scripted server drops from `_NET_CLIENT_LIST`
    /// while a resync is in flight.
    fn tombstone_session(&self, clock: &FakeClock) -> TombstoneSession<'_> {
        let (session, server, _thread) =
            session_with_outputs(script([0, 960]), Arc::new(clock.clone()));
        let session: &'static Xfwm4Session = Box::leak(Box::new(session));
        let server: &'static Arc<Mutex<Server>> = Box::leak(Box::new(server));
        TombstoneSession {
            session,
            window: WindowId::new(u64::from(WINDOW)),
            remove: Box::new(move || {
                let mut server = server.lock().expect("the scripted server");
                server
                    .script
                    .properties
                    .insert((ROOT, "_NET_CLIENT_LIST".to_owned()), Vec::new());
            }),
        }
    }
}

#[test]
fn the_xfce_backend_passes_the_backend_contract_over_the_scripted_server() {
    let found = run(&ScriptedXfceHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}

/// The three checks this target binds are reported as passed, not skipped: the declaration is
/// the whole set, so each one applies.
#[test]
fn the_scripted_session_binds_the_output_and_tombstone_checks() {
    let report = tessera_backend_test_support::contract::conformance::report(
        &ScriptedXfceHarness::default(),
    );
    for check in [
        Check::OutputIdentity,
        Check::OutputRotation,
        Check::TombstoneResync,
    ] {
        assert_eq!(
            report.outcomes.get(&check),
            Some(&tessera_backend_test_support::contract::conformance::Outcome::Passed),
            "{check:?} was not reported as passed"
        );
    }
}

/// A readiness-driven caller learns of a cancelled pick from the descriptor alone: the
/// scripted server sends no event and the test sleeps not at all.
#[test]
fn a_cancelled_pick_wakes_the_descriptor_without_x_traffic() {
    let (session, _server) = leaked_session([0, 960]);
    session.begin_pick().expect("begin the pick");
    session.cancel_pick().expect("cancel the pick");
    assert!(
        crate::backend_conformance::readable_now(session.wake_fd().expect("a wake descriptor")),
        "the queued cancellation is pending work the descriptor must announce"
    );
    assert_eq!(
        session.events().expect("the drain"),
        vec![BackendEvent::PickCancelled]
    );
}
