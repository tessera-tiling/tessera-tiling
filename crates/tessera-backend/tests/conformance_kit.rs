// SPDX-License-Identifier: GPL-3.0-or-later
//! The conformance kit over the in-memory reference fake, and its mutation self-test:
//! each flip of the reference must be reported with its exact tag.

use std::cell::Cell;

use tessera_backend::facets::{
    RequestStatus, WindowMaximize, WindowMinimize, WindowStateOutcome, WorkAreaSource,
};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendSlug, CapabilityReport, GeometryRequest,
    OperationResult, OperationSet, OutputHandle, OutputId, OutputInfo, SessionDriver, Snapshot,
    SupportProfile, WindowFact, WindowFactSet, WindowId,
};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    Check, ConformanceHarness, Fault, Injection, OpenedSession, Outcome, OutputTransition,
    Population, ReservedEdge, Role, Scenario, TombstoneSession, Unsupported, Violation, Waiver,
    ordinary_window_facts, report, run,
};
use tessera_backend_test_support::contract::fakes::{
    FacetDriver, PRIMARY, ReferenceInputs, populated,
};
use tessera_backend_test_support::contract::monitors::NativeMonitor;
use tessera_backend_test_support::contract::{self, ContractFixture, ContractSubject};
use tessera_core::WorkspaceId;
use tessera_core::observed::{Observed, Unobserved, WindowMembership};
use tessera_core::rules::ManageabilityFacts;

const OPERATIONS: [BackendOperation; 4] = [
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowFocusRead,
];

/// What the mutation flips; `None` is the faithful reference.
#[derive(Clone, Copy, PartialEq)]
enum Mutation {
    None,
    /// Declares an operation the driver does not serve.
    DeclareMissingFacet,
    /// Profile expects tiling operations the fake does not declare.
    TilingProfile,
    /// Declares a scenario unsupported yet keeps its capability.
    UnsupportedButDeclared,
    /// Declares nothing for the steady scenario.
    SteadyUnsupported,
    /// The platform never removes the tombstone window, and no waiver names the check.
    ResurrectsWithoutWaiver,
    /// The same failure, under a dated waiver.
    ResurrectsUnderWaiver,
    /// Waives a check that passes.
    WaivesPassingCheck,
    /// Waives a check whose operations it does not declare.
    WaivesInapplicableCheck,
    /// Waives a failing check without a date.
    WaivesWithoutDate,
    /// Waives a failing check without a reason.
    WaivesWithoutReason,
    /// Reports a work area over the panel the platform reserves.
    CoversReservedEdge,
    /// The platform enforces the reservation the adapter declares it computes.
    EnforcedReservation,
    /// Cannot open a session to inject the peer drop into, and holds no waiver.
    SkipsFault,
    /// Cannot inject the peer drop yet, under a dated waiver.
    WaivesFault,
    /// The vanished window is neither reported closed nor resynchronised.
    DropsClose,
    /// Reports an off-space fact it does not declare it reads.
    UndeclaredFact,
    /// Declares it reads off-space, yet leaves it unread on the other-workspace window.
    UnreadFact,
    /// Reports the fullscreen window maximized too.
    FullscreenMaximized,
    /// The events of the flood carry a state the snapshot does not hold.
    DivergentStateEvents,
    /// Places the maximized window on the first output.
    WrongOutput,
    /// Reports the sticky window on the first workspace only.
    WrongMembership,
    /// Builds no population.
    Unpopulated,
    /// States the peer drop cannot happen on its platform.
    LacksPeers,
    /// The same, with no reason.
    LacksPeersWithoutReason,
    /// The same, and still waives the peer-drop check.
    LacksPeersUnderWaiver,
}

impl Mutation {
    /// The operations the reference serves and declares: the output geometry too when the
    /// mutation is about a reserved edge.
    fn operations(self) -> OperationSet {
        let served = OperationSet::from_slice(&OPERATIONS);
        if self == Self::WrongMembership {
            return served.with(BackendOperation::WorkspaceEnumerate);
        }
        if matches!(self, Self::CoversReservedEdge | Self::EnforcedReservation) {
            served
                .with(BackendOperation::OutputEnumerate)
                .with(BackendOperation::OutputGeometryRead)
        } else {
            served
        }
    }
}

macro_rules! reference_inputs {
    () => {
        fn clock(&self) -> FakeClock {
            FakeClock::new()
        }
        fn timings(&self) -> BackendTimings {
            BackendTimings::DEFAULT
        }
        fn listing_facts(&self, _window: WindowId) -> ManageabilityFacts {
            ordinary_window_facts()
        }
        fn output_transition(&self) -> OutputTransition<'_> {
            self.inputs.output_transition()
        }
        fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
            self.inputs.listed_monitors(connected)
        }
        fn tombstone_session(&self, _clock: &FakeClock) -> TombstoneSession<'_> {
            self.inputs.tombstone_session()
        }
    };
    (reserved_edge) => {
        reference_inputs!();
        fn reserved_edge(&self) -> ReservedEdge<'_> {
            self.inputs.reserved_edge(false)
        }
    };
}

const WINDOW: WindowId = WindowId::new(0x4a00001);

fn fixture(driver: &FacetDriver) -> ContractFixture {
    ContractFixture {
        window: WINDOW,
        gone_window: WindowId::new(0xdead),
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: OutputId::new(0xdead_beef),
        occupied_chord: contract::chord("t", true, true),
        refused_window: None,
        pick_timeout: None,
        native: driver.native(WINDOW),
    }
}

struct ReferenceHarness {
    driver: FacetDriver,
    population: Population,
    mutation: Mutation,
    inputs: ReferenceInputs,
}

impl ReferenceHarness {
    fn new(mutation: Mutation) -> Self {
        let served = mutation.operations();
        let resurrects = matches!(
            mutation,
            Mutation::ResurrectsWithoutWaiver
                | Mutation::ResurrectsUnderWaiver
                | Mutation::WaivesWithoutDate
                | Mutation::WaivesWithoutReason
        );
        let (mut snapshot, population) = populated();
        let role = |role| population.window(role).expect("populated role");
        let (first_output, first_workspace) = (population.outputs[0], population.workspaces[0]);
        for info in &mut snapshot.windows {
            let window = info.window;
            match mutation {
                Mutation::UndeclaredFact | Mutation::UnreadFact
                    if window == role(Role::OtherWorkspace) =>
                {
                    info.state.off_space = Observed::Unknown(Unobserved::Unread);
                }
                Mutation::FullscreenMaximized if window == role(Role::Fullscreen) => {
                    info.state.maximized = Observed::Known(true);
                }
                Mutation::WrongOutput if window == role(Role::Maximized) => {
                    info.output = Some(first_output);
                }
                Mutation::WrongMembership if window == role(Role::Sticky) => {
                    info.membership = WindowMembership::One(first_workspace);
                }
                _ => {}
            }
        }
        let mut driver = FacetDriver::new(served, snapshot);
        if mutation == Mutation::UndeclaredFact {
            driver = driver.with_observable_facts(WindowFactSet::from_slice(&[
                WindowFact::Iconic,
                WindowFact::Fullscreen,
                WindowFact::Maximized,
                WindowFact::Modal,
                WindowFact::Sticky,
                WindowFact::FixedSize,
            ]));
        }
        Self {
            driver,
            population: if mutation == Mutation::Unpopulated {
                Population::default()
            } else {
                population
            },
            mutation,
            inputs: ReferenceInputs::new(!resurrects),
        }
    }
}

const TODAY: &str = "2026-12-12";

impl ConformanceHarness for ReferenceHarness {
    fn slug(&self) -> BackendSlug {
        PRIMARY
    }

    fn profile(&self) -> SupportProfile {
        match self.mutation {
            Mutation::TilingProfile => SupportProfile::Xfce,
            _ => SupportProfile::Reference,
        }
    }

    fn open(&self, scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        if scenario == Scenario::Steady && matches!(self.mutation, Mutation::SteadyUnsupported) {
            return Err(Unsupported {
                reason: "no session",
                capability: None,
            });
        }
        if scenario == Scenario::PeerDrop
            && matches!(
                self.mutation,
                Mutation::UnsupportedButDeclared | Mutation::SkipsFault
            )
        {
            return Err(Unsupported {
                reason: "the reference has no peers",
                capability: matches!(self.mutation, Mutation::UnsupportedButDeclared)
                    .then_some(BackendOperation::WindowObserve),
            });
        }
        let mut declared = self.mutation.operations();
        if matches!(self.mutation, Mutation::DeclareMissingFacet) {
            declared = declared.with(BackendOperation::WindowMove);
        }
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(&self.driver),
            fixture: fixture(&self.driver),
            declared: CapabilityReport::from_operations(declared),
            population: self.population.clone(),
        })
    }

    fn waivers(&self) -> Vec<Waiver> {
        let waiver = |check, since, reason| {
            vec![Waiver {
                check,
                since,
                reason,
            }]
        };
        match self.mutation {
            Mutation::ResurrectsUnderWaiver => waiver(
                Check::TombstoneResync,
                TODAY,
                "the platform keeps the window",
            ),
            Mutation::WaivesPassingCheck => waiver(Check::EventsOrder, TODAY, "stale"),
            Mutation::WaivesInapplicableCheck => waiver(Check::Confirm, TODAY, "no placement"),
            Mutation::WaivesWithoutDate => waiver(Check::TombstoneResync, "", "no date"),
            Mutation::WaivesWithoutReason => waiver(Check::TombstoneResync, TODAY, " "),
            Mutation::LacksPeersUnderWaiver => waiver(Check::PeerDrop, TODAY, "no peers"),
            _ => Vec::new(),
        }
    }

    fn inject(&self, fault: Fault) -> Injection {
        match (self.mutation, fault) {
            (Mutation::WaivesFault, Fault::PeerDrop) => Injection::Waived(Waiver {
                check: Check::PeerDrop,
                since: TODAY,
                reason: "the reference has no peers yet",
            }),
            (Mutation::LacksPeers | Mutation::LacksPeersUnderWaiver, Fault::PeerDrop) => {
                Injection::Inapplicable {
                    reason: "the reference talks to no peer",
                }
            }
            (Mutation::LacksPeersWithoutReason, Fault::PeerDrop) => {
                Injection::Inapplicable { reason: " " }
            }
            (Mutation::DropsClose, Fault::WindowVanishesMidRequest) => Injection::Performed,
            _ => {
                self.driver.perform(fault, &self.population);
                Injection::Performed
            }
        }
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut events = self.driver.events()?;
        if self.mutation == Mutation::DivergentStateEvents {
            for event in &mut events {
                if let BackendEvent::WindowStateChanged { state, .. } = event {
                    state.sticky = Observed::Known(!matches!(state.sticky, Observed::Known(true)));
                }
            }
        }
        Ok(events)
    }

    fn reserved_edge(&self) -> ReservedEdge<'_> {
        let mut edge = self
            .inputs
            .reserved_edge(self.mutation == Mutation::CoversReservedEdge);
        if self.mutation == Mutation::EnforcedReservation {
            edge.native_source = WorkAreaSource::PlatformEnforcedReservation;
        }
        edge
    }

    reference_inputs!();
}

fn tags(found: &[Violation]) -> Vec<&str> {
    found.iter().map(|v| v.tag.as_str()).collect()
}

#[test]
fn the_reference_fake_conforms() {
    assert_eq!(run(&ReferenceHarness::new(Mutation::None)), Vec::new());
}

#[test]
fn a_work_area_over_a_reserved_edge_is_reported() {
    let found = run(&ReferenceHarness::new(Mutation::CoversReservedEdge));
    assert!(tags(&found).contains(&"outputs.reserved-edge"), "{found:?}");
    assert!(
        !tags(&found).contains(&"outputs.work-area-source"),
        "{found:?}"
    );
}

#[test]
fn a_work_area_source_the_platform_does_not_have_is_reported() {
    let found = run(&ReferenceHarness::new(Mutation::EnforcedReservation));
    assert!(
        tags(&found).contains(&"outputs.work-area-source"),
        "{found:?}"
    );
    assert!(
        !tags(&found).contains(&"outputs.reserved-edge"),
        "{found:?}"
    );
}

#[test]
fn a_declared_operation_without_a_facet_is_reported() {
    let found = run(&ReferenceHarness::new(Mutation::DeclareMissingFacet));
    assert!(
        tags(&found).contains(&"window_move.operation-missing"),
        "{found:?}"
    );
}

#[test]
fn a_missing_profile_operation_is_reported_as_capabilities_profile() {
    let found = run(&ReferenceHarness::new(Mutation::TilingProfile));
    assert!(tags(&found).contains(&"capabilities.profile"), "{found:?}");
}

#[test]
fn an_unsupported_scenario_must_not_keep_its_capability() {
    let found = run(&ReferenceHarness::new(Mutation::UnsupportedButDeclared));
    assert_eq!(
        tags(&found),
        ["scenario.unsupported-but-declared"],
        "{found:?}"
    );
}

#[test]
fn an_unopenable_steady_session_is_a_violation() {
    let found = run(&ReferenceHarness::new(Mutation::SteadyUnsupported));
    assert!(
        tags(&found).contains(&"scenario.steady-unsupported"),
        "{found:?}"
    );
}

#[test]
fn a_failing_check_without_a_waiver_fails_the_run() {
    let found = run(&ReferenceHarness::new(Mutation::ResurrectsWithoutWaiver));
    assert_eq!(
        tags(&found),
        ["tracker.session-removed-window-resurrected"],
        "{found:?}"
    );
}

#[test]
fn a_dated_waiver_holds_a_failing_check_and_the_report_says_so() {
    let found = report(&ReferenceHarness::new(Mutation::ResurrectsUnderWaiver));
    assert_eq!(found.violations, Vec::new());
    assert_eq!(
        found.outcomes.get(&Check::TombstoneResync),
        Some(&Outcome::Waived)
    );
}

#[test]
fn a_waiver_on_a_passing_check_has_expired() {
    let found = run(&ReferenceHarness::new(Mutation::WaivesPassingCheck));
    assert_eq!(tags(&found), ["conformance.waiver-expired"], "{found:?}");
}

#[test]
fn a_waiver_on_an_inapplicable_check_is_rejected() {
    let found = run(&ReferenceHarness::new(Mutation::WaivesInapplicableCheck));
    assert_eq!(
        tags(&found),
        ["conformance.waiver-inapplicable"],
        "{found:?}"
    );
}

#[test]
fn a_waiver_without_a_date_or_a_reason_is_rejected_and_holds_nothing() {
    for mutation in [Mutation::WaivesWithoutDate, Mutation::WaivesWithoutReason] {
        let found = run(&ReferenceHarness::new(mutation));
        assert_eq!(
            tags(&found),
            [
                "conformance.waiver-undated",
                "tracker.session-removed-window-resurrected"
            ],
            "{found:?}"
        );
    }
}

#[test]
fn the_report_records_inapplicable_checks_apart_from_passed_ones() {
    let found = report(&ReferenceHarness::new(Mutation::None));
    assert_eq!(found.outcomes.len(), Check::ALL.len());
    assert_eq!(
        found.outcomes.get(&Check::Confirm),
        Some(&Outcome::Inapplicable)
    );
    assert_eq!(
        found.outcomes.get(&Check::EventsOrder),
        Some(&Outcome::Passed)
    );
    assert_eq!(
        found.outcomes.get(&Check::TombstoneResync),
        Some(&Outcome::Passed)
    );
}

#[test]
fn macos_and_windows_forbid_what_the_platform_lacks() {
    for profile in [SupportProfile::MacOs, SupportProfile::Windows] {
        assert!(!profile.forbidden().is_empty());
        assert!(
            profile
                .forbidden()
                .iter()
                .all(|op| !profile.required().contains(op))
        );
    }
}

/// A backend whose session is costly or exclusive (a bus name, a socket) is opened once for
/// the steady scenario, and again only to check a declared-unsupported capability.
struct CountingHarness {
    opened: Cell<usize>,
    reference: ReferenceHarness,
    inputs: ReferenceInputs,
}

impl ConformanceHarness for CountingHarness {
    fn slug(&self) -> BackendSlug {
        self.reference.slug()
    }
    fn profile(&self) -> SupportProfile {
        self.reference.profile()
    }
    fn open(&self, scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        if scenario == Scenario::Steady {
            self.opened.set(self.opened.get() + 1);
        }
        self.reference.open(scenario)
    }
    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }
    fn inject(&self, fault: Fault) -> Injection {
        self.reference.inject(fault)
    }
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.reference.events()
    }
    reference_inputs!(reserved_edge);
}

#[test]
fn the_steady_session_is_opened_once_when_no_scenario_names_a_capability() {
    let harness = CountingHarness {
        opened: Cell::new(0),
        reference: ReferenceHarness::new(Mutation::None),
        inputs: ReferenceInputs::new(true),
    };
    assert!(run(&harness).is_empty());
    assert_eq!(harness.opened.get(), 1);
}

/// A window-state double: it answers every minimize and maximize request `Applied`, and its
/// inventory shows the change only when it is honest.
struct StateDriver {
    inner: FacetDriver,
    honest: bool,
    maximized: Cell<bool>,
    iconic: Cell<bool>,
}

const STATE_OPERATIONS: [BackendOperation; 6] = [
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowMinimize,
    BackendOperation::WindowMaximize,
    BackendOperation::WindowUnmaximize,
];

impl StateDriver {
    fn answer(
        &self,
        window: WindowId,
        change: impl FnOnce(),
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if self.honest {
            change();
        }
        Ok(OperationResult::Applied {
            observed: WindowStateOutcome {
                window,
                status: RequestStatus::Executed,
            },
            at: std::time::Instant::now(),
        })
    }
}

impl WindowMinimize for StateDriver {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        self.answer(window, || self.iconic.set(true))
    }
}

impl WindowMaximize for StateDriver {
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        self.answer(window, || self.maximized.set(false))
    }

    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        self.answer(window, || self.maximized.set(true))
    }
}

impl SessionDriver for StateDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        let mut snapshot = self.inner.snapshot()?;
        for info in snapshot
            .windows
            .iter_mut()
            .filter(|info| info.window == WINDOW)
        {
            info.state.maximized = Observed::Known(self.maximized.get());
            info.state.iconic = Observed::Known(self.iconic.get());
        }
        Ok(snapshot)
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        self.inner.session_operations()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }

    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        Some(self)
    }

    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        Some(self)
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        None
    }
}

struct StateHarness {
    driver: StateDriver,
    population: Population,
    inputs: ReferenceInputs,
}

impl StateHarness {
    fn new(honest: bool, maximized: bool) -> Self {
        let (snapshot, population) = populated();
        Self {
            population,
            driver: StateDriver {
                inner: FacetDriver::new(OperationSet::from_slice(&STATE_OPERATIONS), snapshot),
                honest,
                maximized: Cell::new(maximized),
                iconic: Cell::new(false),
            },
            inputs: ReferenceInputs::new(true),
        }
    }
}

impl ConformanceHarness for StateHarness {
    fn slug(&self) -> BackendSlug {
        PRIMARY
    }
    fn profile(&self) -> SupportProfile {
        SupportProfile::Reference
    }
    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(&self.driver),
            fixture: fixture(&self.driver.inner),
            declared: CapabilityReport::from_operations(OperationSet::from_slice(
                &STATE_OPERATIONS,
            )),
            population: self.population.clone(),
        })
    }
    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }
    fn inject(&self, fault: Fault) -> Injection {
        self.driver.inner.perform(fault, &self.population);
        Injection::Performed
    }
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.driver.events()
    }
    reference_inputs!(reserved_edge);
}

#[test]
fn a_window_state_change_counts_only_when_the_next_inventory_shows_it() {
    for maximized in [false, true] {
        assert_eq!(run(&StateHarness::new(true, maximized)), Vec::new());
    }
    // A window that stays maximized: the un-maximize answer is not what the inventory shows.
    let found = run(&StateHarness::new(false, true));
    assert_eq!(
        tags(&found),
        [
            "geometry.unmaximize-not-observed",
            "geometry.minimize-not-observed",
        ],
        "{found:#?}"
    );
    // A window that never maximizes.
    let found = run(&StateHarness::new(false, false));
    assert_eq!(
        tags(&found),
        [
            "geometry.maximize-not-observed",
            "geometry.minimize-not-observed",
        ],
        "{found:#?}"
    );
}

#[rstest::rstest]
#[case::a_skipped_fault(Mutation::SkipsFault, "scenario.fault-not-injected")]
#[case::a_dropped_close(Mutation::DropsClose, "events.loss.close-not-delivered")]
#[case::an_undeclared_fact(Mutation::UndeclaredFact, "state.undeclared")]
#[case::an_unread_fact(Mutation::UnreadFact, "state.unread")]
#[case::a_maximized_fullscreen(Mutation::FullscreenMaximized, "state.mismatch")]
#[case::a_divergent_event(Mutation::DivergentStateEvents, "state.events.diverged")]
#[case::a_wrong_output(Mutation::WrongOutput, "outputs.assignment")]
#[case::a_wrong_membership(Mutation::WrongMembership, "workspace.membership")]
#[case::no_population(Mutation::Unpopulated, "fixture.window-missing")]
fn a_wrong_fake_fails_the_case_it_breaks(#[case] mutation: Mutation, #[case] tag: &str) {
    let found = run(&ReferenceHarness::new(mutation));
    assert!(tags(&found).contains(&tag), "{found:#?}");
}

#[test]
fn a_fault_the_harness_cannot_inject_yet_holds_only_under_its_waiver() {
    let found = report(&ReferenceHarness::new(Mutation::WaivesFault));
    assert_eq!(found.violations, Vec::new());
    assert_eq!(found.outcomes.get(&Check::PeerDrop), Some(&Outcome::Waived));
}

#[test]
fn a_fault_the_platform_lacks_is_inapplicable_without_a_waiver() {
    let found = report(&ReferenceHarness::new(Mutation::LacksPeers));
    assert_eq!(found.violations, Vec::new());
    assert_eq!(
        found.outcomes.get(&Check::PeerDrop),
        Some(&Outcome::Inapplicable)
    );
}

#[rstest::rstest]
#[case::without_a_reason(
    Mutation::LacksPeersWithoutReason,
    "conformance.inapplicable-unreasoned"
)]
#[case::under_a_waiver(Mutation::LacksPeersUnderWaiver, "conformance.waiver-inapplicable")]
fn an_inapplicable_fault_is_stated_once_and_with_a_reason(
    #[case] mutation: Mutation,
    #[case] tag: &str,
) {
    let found = run(&ReferenceHarness::new(mutation));
    assert_eq!(tags(&found), [tag], "{found:#?}");
}
