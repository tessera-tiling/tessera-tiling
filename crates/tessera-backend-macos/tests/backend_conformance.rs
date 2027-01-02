// SPDX-License-Identifier: GPL-3.0-or-later
//! The macOS backend passes the whole backend contract: the thin binding of the
//! conformance kit over `MockAxClient` (no live Accessibility session).

use std::cell::RefCell;
use std::sync::Arc;

use tessera_backend::facets::{OutputEnumeration, WorkAreaSource};
use tessera_backend::output_id_from_identity;
use tessera_backend::registry::{BackendError, BackendEvent, BackendFactory};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendSlug, CapabilityReport, OutputHandle, OutputId, OutputInfo, SessionDriver,
    SupportProfile, WindowId,
};
use tessera_backend_macos::client::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxWindowSnapshot, AxWindowState,
};
use tessera_backend_macos::hotkeys::SystemHotkey;
use tessera_backend_macos::mock::{MockAxClient, ax_window};
use tessera_backend_macos::{AxNotification, MacOsAxFactory, MacOsAxSession};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, Population,
    ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts,
    run,
};
use tessera_backend_test_support::contract::monitors::{NativeMonitor, listed_monitors};
use tessera_backend_test_support::contract::{
    ContractFixture, ContractSubject, NativeFacts, chord,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};

/// The session the harness opened last, which the faults are performed on and drained from.
#[derive(Default)]
struct MacOsHarness {
    opened: RefCell<Option<(Arc<MockAxClient>, &'static MacOsAxSession<MockAxClient>)>>,
}

/// The managed window of the fixture.
const WINDOW: WindowId = WindowId::new(7);

/// The displays of the population, side by side.
const DISPLAYS: [&str; 2] = [
    "37D8832A-2D66-02CA-B9F7-8F30A301B230",
    "9AA1B2C3-0000-4000-8000-000000000001",
];

/// The roles macOS can show: it lists no workspaces, so none needs one.
const ROLES: [(Role, u64); 5] = [
    (Role::Ordinary, 101),
    (Role::Minimized, 102),
    (Role::Fullscreen, 103),
    (Role::Maximized, 104),
    (Role::Transient, 105),
];

/// The window of the population that plays `role`.
fn role_window(role: Role) -> AxWindowSnapshot {
    let (_, id) = ROLES
        .iter()
        .find(|(played, _)| *played == role)
        .expect("a role of the population");
    let mut window = AxWindowSnapshot {
        frame: Rect::new(100, 100, 640, 480).expect("rect"),
        ..ax_window(*id)
    };
    match role {
        Role::Minimized => {
            window.minimized = true;
            window
                .settable_attributes
                .extend([AxAttribute::Main, AxAttribute::Minimized]);
        }
        Role::Fullscreen => window.fullscreen = true,
        // Accessibility reads no zoom state: the window only fills the second display.
        Role::Maximized => window.frame = Rect::new(1920, 0, 1920, 1080).expect("rect"),
        Role::Transient => window.modal = true,
        _ => {}
    }
    window
}

fn population(client: &MockAxClient) -> Population {
    Population {
        outputs: client
            .displays()
            .expect("the mock lists its displays")
            .iter()
            .map(|display| display.output_id)
            .collect(),
        workspaces: Vec::new(),
        windows: ROLES
            .iter()
            .map(|(role, id)| (*role, WindowId::new(*id)))
            .collect(),
    }
}

/// What the Accessibility and CoreGraphics layer under the adapter holds: the mock's own reads.
/// Accessibility exposes no size limit and macOS no public workspace list.
fn native_facts(client: &MockAxClient) -> NativeFacts {
    let windows = client.windows().expect("the mock lists its windows");
    NativeFacts {
        frame: client.window(WINDOW).ok().map(|window| window.frame),
        focused: Some(
            windows
                .iter()
                .find(|window| window.focused)
                .map(|window| window.window_id),
        ),
        pointer: client.pointer_location().map(|(x, y)| Point::new(x, y)),
        size_limits: None,
        output_frames: Some(
            client
                .displays()
                .expect("the mock lists its displays")
                .iter()
                .map(|display| display.full_area)
                .collect(),
        ),
        workspaces: None,
        active_workspace: None,
    }
}

fn trusted_client() -> Arc<MockAxClient> {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    // Another client owns Control+Option+T, the contract's occupied chord (`kVK_ANSI_T`).
    client.set_system_hotkeys(Some(vec![SystemHotkey::new(0x11, 0x1000 | 0x0800)]));
    client.add_window(AxWindowSnapshot {
        window_id: WINDOW,
        frame: Rect::new(10, 20, 640, 480).expect("rect"),
        focused: true,
        focused_in_app: true,
        movable: true,
        resizable: true,
        settable_attributes: [
            AxAttribute::Position,
            AxAttribute::Size,
            AxAttribute::Focused,
            AxAttribute::Main,
            AxAttribute::Minimized,
        ]
        .into_iter()
        .collect(),
        ..ax_window(1)
    });
    client
}

/// The trusted client with the conformance population on two displays.
fn populated_client() -> Arc<MockAxClient> {
    let client = trusted_client();
    client.set_displays(vec![
        display(DISPLAYS[0], 0, Rotation::Normal),
        display(DISPLAYS[1], 1920, Rotation::Normal),
    ]);
    for (role, _) in ROLES {
        client.add_window(role_window(role));
    }
    client
}

/// A display as CoreGraphics and AppKit report it, identified by its UUID.
fn display(uuid: &str, x: i32, rotation: Rotation) -> AxDisplaySnapshot {
    let full = Rect::new(x, 0, 1920, 1080).expect("rect");
    AxDisplaySnapshot {
        size_mm: (0, 0),
        output_id: output_id_from_identity(Some(uuid), None).expect("UUID identity"),
        name: uuid.to_owned(),
        full_area: full,
        work_area: Ok(full),
        primary: x == 0,
        scale: Ok(RationalScale::ONE),
        builtin: false,
        rotation: Ok(rotation),
        edid_numbers: tessera_backend::Redacted::default(),
        uuid: Some(uuid.to_owned()),
    }
}

/// A session over `displays`, living for the whole run.
fn session_over(displays: Vec<AxDisplaySnapshot>) -> &'static MacOsAxSession<MockAxClient> {
    let client = Arc::new(MockAxClient::default());
    client.set_displays(displays);
    Box::leak(Box::new(MacOsAxSession::new(client)))
}

impl ConformanceHarness for MacOsHarness {
    fn slug(&self) -> BackendSlug {
        tessera_backend_macos::adapter::MACOS_SLUG
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::MacOs
    }

    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }

    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let (client, _) = opened.as_ref().expect("a session is open");
        match fault {
            Fault::EventFlood => {
                for _ in 0..3 {
                    for (role, _) in ROLES {
                        let window = role_window(role);
                        client.emit(AxNotification::WindowStateChanged(
                            window.window_id,
                            AxWindowState::from(&window),
                        ));
                    }
                }
            }
            Fault::WindowVanishesMidRequest => {
                let (_, id) = ROLES[0];
                client.remove_window(WindowId::new(id));
                client.emit(AxNotification::WindowDestroyed(WindowId::new(id)));
            }
            Fault::PermissionRevoked => client.set_trusted(false),
            Fault::PeerDrop => {
                return Injection::Inapplicable {
                    reason: "Accessibility has no peer process to drop",
                };
            }
            Fault::RestartedSession => client.emit(AxNotification::Awake),
        }
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let opened = self.opened.borrow();
        let (_, session) = opened.as_ref().expect("a session is open");
        session.events()
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    // The fixture lists one visible, titled standard window.
    fn listing_facts(&self, _window: WindowId) -> tessera_core::rules::ManageabilityFacts {
        ordinary_window_facts()
    }

    // The same two displays after a reconnection: other `CGDirectDisplayID`s, the other order.
    // `CGDisplayRotation` reads 90 degrees for the first.
    fn output_transition(&self) -> OutputTransition<'_> {
        let first = "37D8832A-2D66-02CA-B9F7-8F30A301B230";
        let second = "9AA1B2C3-0000-4000-8000-000000000001";
        let before = session_over(vec![
            display(first, 0, Rotation::Rotate90),
            display(second, 1920, Rotation::Normal),
        ]);
        let after = session_over(vec![
            display(second, 1920, Rotation::Normal),
            display(first, 0, Rotation::Rotate90),
        ]);
        let listed = before.outputs().expect("outputs before");
        OutputTransition {
            output: listed[0].output,
            before: listed,
            after: after.outputs().expect("outputs after"),
            geometry: before,
            native_rotation: Some(Rotation::Rotate90),
        }
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let displays = (0..)
            .step_by(1920)
            .zip(DISPLAYS)
            .zip(connected)
            .map(|((x, uuid), monitor)| AxDisplaySnapshot {
                edid_numbers: tessera_backend::Redacted(monitor.numbers),
                ..display(uuid, x, Rotation::Normal)
            })
            .collect();
        listed_monitors(session_over(displays))
    }

    /// A display under the 25-point menu bar; macOS keeps windows out of it.
    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let uuid = "37D8832A-2D66-02CA-B9F7-8F30A301B230";
        let work_area = Rect::new(0, 25, 1920, 1055).expect("rect");
        let session = session_over(vec![AxDisplaySnapshot {
            work_area: Ok(work_area),
            ..display(uuid, 0, Rotation::Normal)
        }]);
        ReservedEdge {
            output: session.outputs().expect("outputs")[0].output,
            geometry: session,
            native_work_area: work_area,
            native_source: WorkAreaSource::PlatformEnforcedReservation,
        }
    }

    fn tombstone_session(&self, clock: &FakeClock) -> TombstoneSession<'_> {
        let client = trusted_client();
        let id = WindowId::new(7);
        let session: &'static MacOsAxSession<MockAxClient> = Box::leak(Box::new(
            MacOsAxSession::with_clock(Arc::clone(&client), Arc::new(clock.clone())),
        ));
        TombstoneSession {
            session,
            window: id,
            remove: Box::new(move || {
                client.remove_window(id);
                client.emit(AxNotification::WindowDestroyed(id));
            }),
        }
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        let client = populated_client();
        let declared = CapabilityReport::from_operations(
            MacOsAxFactory::new(client.clone()).probe().operations(),
        );
        // The session lives for the whole run: the harness owns it for the program's life.
        let native = native_facts(&client);
        let population = population(&client);
        let session: &'static MacOsAxSession<MockAxClient> =
            Box::leak(Box::new(MacOsAxSession::new(Arc::clone(&client))));
        *self.opened.borrow_mut() = Some((client, session));
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(session),
            fixture: ContractFixture {
                window: WINDOW,
                gone_window: WindowId::new(999_999),
                unknown_workspace: WorkspaceId::new(99),
                unknown_output: OutputId::new(99),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native,
            },
            declared,
            population,
        })
    }
}

#[test]
fn the_macos_backend_passes_the_backend_contract() {
    let found = run(&MacOsHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}
