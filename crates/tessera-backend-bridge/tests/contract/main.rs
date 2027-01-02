// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared driver's `contract` target: the backend conformance kit over
//! `BridgeSessionDriver` and an in-memory compositor, so the driver is proven once and the
//! GNOME and KWin harnesses prove only their platform binding. Also the bridge's own limits.

mod bridge_limits;
mod fake_compositor;

use std::cell::RefCell;

use tessera_backend::facets::{OutputEnumeration, WorkAreaSource};
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendSlug, CapabilityReport, OperationSet, OutputHandle, OutputId, OutputInfo,
    SupportProfile, WindowId,
};
use tessera_backend_bridge::BridgeSessionDriver;
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    ConformanceHarness, Fault, Injection, OpenedSession, OutputTransition, ReservedEdge, Scenario,
    TombstoneSession, Unsupported, Waiver, ordinary_window_facts, run,
};
use tessera_backend_test_support::contract::fakes::ReferenceInputs;
use tessera_backend_test_support::contract::monitors::{NativeMonitor, listed_monitors};
use tessera_backend_test_support::contract::{ContractFixture, ContractSubject, chord};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rotation;
use tessera_core::rules::ManageabilityFacts;

use fake_compositor::{FakeCompositor, MANAGED, SERVED};

/// The session the harness opened last, which the faults are performed on and drained from.
type Opened = (
    Box<dyn Fn(Fault)>,
    &'static BridgeSessionDriver<FakeCompositor>,
);

#[derive(Default)]
struct BridgeHarness {
    opened: RefCell<Option<Opened>>,
}

impl ConformanceHarness for BridgeHarness {
    fn slug(&self) -> BackendSlug {
        BackendSlug::new("bridge")
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Reference
    }

    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    // The compositor lists one titled window.
    fn listing_facts(&self, _window: WindowId) -> ManageabilityFacts {
        ordinary_window_facts()
    }

    // One output, listed the same way in either order; the compositor states its rotation.
    fn output_transition(&self) -> OutputTransition<'_> {
        let driver: &'static BridgeSessionDriver<FakeCompositor> =
            Box::leak(Box::new(BridgeSessionDriver::new(FakeCompositor::new())));
        let before = driver.outputs().expect("outputs");
        OutputTransition {
            output: before[0].output,
            after: before.iter().rev().cloned().collect(),
            before,
            geometry: driver,
            native_rotation: Some(Rotation::Normal),
        }
    }

    // The driver passes on the outputs of its compositor; each platform reads its own EDIDs.
    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        let outputs = ReferenceInputs::new(true).listed_monitors(connected);
        let compositor =
            FakeCompositor::with_outputs(outputs.into_iter().map(|(output, _)| output).collect());
        listed_monitors(&BridgeSessionDriver::<FakeCompositor>::new(compositor))
    }

    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let driver: &'static BridgeSessionDriver<FakeCompositor> =
            Box::leak(Box::new(BridgeSessionDriver::new(FakeCompositor::new())));
        ReservedEdge {
            output: driver.outputs().expect("outputs")[0].output,
            geometry: driver,
            native_work_area: fake_compositor::work_area(),
            native_source: WorkAreaSource::PlatformEnforcedReservation,
        }
    }

    fn tombstone_session(&self, _clock: &FakeClock) -> TombstoneSession<'_> {
        let compositor = FakeCompositor::new();
        let remove = compositor.remover();
        let session: &'static BridgeSessionDriver<FakeCompositor> =
            Box::leak(Box::new(BridgeSessionDriver::new(compositor)));
        TombstoneSession {
            session,
            window: MANAGED,
            remove: Box::new(remove),
        }
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        // The session lives for the whole run: the harness owns it for the program's life.
        let compositor = FakeCompositor::new();
        let native = compositor.native();
        let inject = compositor.injector();
        let driver: &'static BridgeSessionDriver<FakeCompositor> =
            Box::leak(Box::new(BridgeSessionDriver::new(compositor)));
        *self.opened.borrow_mut() = Some((Box::new(inject), driver));
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(driver),
            fixture: ContractFixture {
                window: MANAGED,
                gone_window: WindowId::new(99),
                unknown_workspace: WorkspaceId::new(99),
                unknown_output: OutputId::new(99),
                occupied_chord: chord("t", true, true),
                refused_window: None,
                pick_timeout: None,
                native,
            },
            declared: CapabilityReport::from_operations(OperationSet::from_slice(&SERVED)),
            population: FakeCompositor::population(),
        })
    }

    // The in-memory compositor reads every state fact it lists.

    fn inject(&self, fault: Fault) -> Injection {
        let opened = self.opened.borrow();
        let (inject, _) = opened.as_ref().expect("a session is open");
        inject(fault);
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let opened = self.opened.borrow();
        let (_, driver) = opened.as_ref().expect("a session is open");
        driver.events()
    }
}

#[test]
fn the_shared_driver_passes_the_backend_contract() {
    let found = run(&BridgeHarness::default());
    assert!(found.is_empty(), "{found:#?}");
}
#[test]
fn a_geometry_reply_does_not_wait_for_a_settled_frame() {
    use tessera_backend::facets::GeometryRequest;
    use tessera_backend_test_support::contract::rect;

    let driver = BridgeSessionDriver::<FakeCompositor>::new(FakeCompositor::new());
    let result = driver.request(MANAGED, rect(10, 10, 500, 400)).unwrap();
    assert!(
        result.is_pending(),
        "the reply must leave confirmation to the session tick: {result:?}"
    );
}
