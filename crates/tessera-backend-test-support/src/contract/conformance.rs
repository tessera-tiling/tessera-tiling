// SPDX-License-Identifier: GPL-3.0-or-later
//! One entry point that says whether a backend passes the whole contract.
//!
//! A backend implements [`ConformanceHarness`] over its own fake and calls [`run`]; the kit
//! applies every [`Check`] of the closed set, the per-profile capability table and the
//! declared-unsupported scenarios, and returns structured [`Violation`]s. A check is
//! inapplicable only when the declaration lacks every operation it exercises; any other
//! check that fails must be named by a dated [`Waiver`], and a waiver whose check passes,
//! cannot apply or carries no date or reason is itself a violation (the ratchet the
//! workspace's dependency rule exceptions follow).
//! Every harness builds the same [`Population`] and injects every [`Fault`] into its fake; a
//! fault it cannot inject yet is a waiver, never a silent skip.
//! Pattern: Template Method (`run`), Abstract Factory (`open` and the input factories),
//! Ratchet (waivers).

mod checks;
mod faults;
mod population;

use std::collections::{BTreeMap, BTreeSet};

use self::checks::{
    POPULATION_CHECKS, model_check, population_check, profile_violations, valid_date,
};
pub use self::faults::{Fault, Injection};
pub use self::population::{Population, Role};

use super::monitors::NativeMonitor;
use super::{self as contract, CASES, ContractCase, ContractFixture, ContractSubject};
use crate::FakeClock;
use tessera_backend::capabilities::{BackendOperation, CapabilityReport, SupportProfile};
use tessera_backend::facets::{OutputGeometry, OutputId, OutputInfo, WorkAreaSource};
use tessera_backend::registry::{BackendError, BackendEvent, BackendSlug, SessionDriver};
use tessera_backend::{OutputHandle, WindowId, timing::BackendTimings};
use tessera_core::geometry::{Rect, Rotation};
use tessera_core::rules::ManageabilityFacts;

/// A platform fault or load the contract is also run under.
#[derive(Clone, Copy, Debug, Eq, PartialEq, strum::VariantArray)]
pub enum Scenario {
    Steady,
    EventFlood,
    PeerDrop,
    WindowVanishesMidRequest,
    PermissionRevoked,
    RestartedSession,
}

impl Scenario {
    /// Every scenario, the steady session first.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

/// Every check the kit applies to every backend; `run` matches it exhaustively, so a new
/// variant reaches every harness without a change in the harness.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, strum::VariantArray)]
pub enum Check {
    /// The inventory lists the fixture window at the frame the platform holds.
    Inventory,
    /// Un-maximizing is answered and the next inventory shows the window not maximized.
    Unmaximize,
    /// A placement is reported honestly and the next inventory shows it.
    Placement,
    /// Two placements back to back are each confirmed by their own outcome.
    PlacementConfirmation,
    /// The focus read names the window the platform focuses.
    FocusRead,
    /// A focus request shows in the focus read and in the next inventory.
    FocusRequest,
    /// Workspaces are listed as the platform holds them, and observed.
    WorkspaceList,
    /// Activating a workspace shows in the next inventory.
    WorkspaceActivate,
    /// Moving a window to a workspace becomes observable.
    WorkspaceMove,
    /// Pinning a window to every workspace becomes observable.
    Sticky,
    /// Keeping a window of this process above is answered.
    Above,
    /// Giving a window of this process a background is answered.
    Background,
    /// The pointer position read is the platform's.
    Pointer,
    /// The size limits read are the ones the window declares to the platform.
    SizeLimits,
    /// Outputs are listed with the platform's frames and stable geometry.
    Outputs,
    /// Output changes are observed.
    OutputWatch,
    /// Shortcuts are registered without stealing an occupied chord.
    Shortcuts,
    /// The inspection groups the listed windows.
    Inspection,
    /// Decorations are set, read back and refused where the window draws its own.
    Decorations,
    /// A pick ends with a window or by itself.
    Picker,
    /// Maximizing is answered and the next inventory shows the window maximized.
    Maximize,
    /// Minimizing is answered and the next inventory shows the window minimized.
    Minimize,
    /// A focus request restores a minimized window and gives it input focus.
    FocusMinimized,
    /// `capabilities.derived`: the declaration is what the session's facets derive.
    DerivedCapabilities,
    /// `errors.classified`: a request on a vanished window is a transient error.
    ClassifiedErrors,
    /// `focus.noop`: focusing the focused window is reported as a no-op.
    FocusNoop,
    /// `events.order`: events leave the pipeline in arrival order, once.
    EventsOrder,
    /// `events.loss`: a gap is reported as a loss.
    EventsLoss,
    /// `session.restart`: a restart announces a new epoch.
    SessionRestart,
    /// `session.permission`: a grant or revocation invalidates the session once.
    SessionPermission,
    /// `confirm.*`: the frame confirmation engine under the backend's timings.
    Confirm,
    /// `confirm.binding`: the adapter's own geometry port refuses a vanished window.
    ConfirmationBinding,
    /// `inventory.eligibility`: every listed window is manageable under its native facts.
    InventoryEligibility,
    /// `outputs.identity`: an output keeps its identity across renumbering and reordering.
    OutputIdentity,
    /// `outputs.monitor-key`: a monitor has the key that every other backend gives it.
    MonitorKeys,
    /// `rotation.*`: the reported rotation is the native one, or unsupported when the native
    /// data carries none.
    OutputRotation,
    /// `outputs.reserved-edge`, `outputs.work-area-source`: the native reserved edge and source.
    ReservedEdge,
    /// `tracker.*`: a window removed during a resync is not resurrected.
    TombstoneResync,
    /// `fixture.*`: the population spans two outputs and, where the platform has them, two
    /// workspaces, and the snapshot lists every window of it.
    Population,
    /// `state.*`: each fixture window reports the state facts the adapter declares it reads, and
    /// every other fact as unsupported.
    StateFacts,
    /// `state.events.*`: the state an event carries for an unchanged window is its snapshot state.
    StateEvents,
    /// `outputs.assignment`: each fixture window names the output it lies on.
    OutputAssignment,
    /// `workspace.membership`: each fixture window names the workspaces it is on.
    WorkspaceMembership,
    /// `session.peer-drop`: losing the peer is reported, never served as a working session.
    PeerDrop,
}

impl Check {
    /// Every check, in the order `run` applies them.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;

    /// The semantic case behind a facet check; `None` for a model or adapter check.
    fn case(self) -> Option<&'static ContractCase> {
        CASES.iter().find(|case| case.id == self)
    }

    /// The operations the check exercises: it is inapplicable only when the declaration lacks
    /// every one of them. Empty means it applies to every backend.
    pub fn operations(self) -> Vec<BackendOperation> {
        use BackendOperation as Op;
        if let Some(case) = self.case() {
            return case.covers().collect();
        }
        match self {
            Self::DerivedCapabilities | Self::Population => Vec::new(),
            Self::ClassifiedErrors => {
                vec![Op::WindowFocusRequest, Op::WindowMove, Op::WindowResize]
            }
            Self::EventsOrder
            | Self::EventsLoss
            | Self::SessionRestart
            | Self::SessionPermission
            | Self::StateEvents
            | Self::PeerDrop => {
                vec![Op::WindowObserve]
            }
            Self::StateFacts | Self::OutputAssignment => vec![Op::WindowEnumerate],
            Self::WorkspaceMembership => vec![Op::WorkspaceEnumerate],
            Self::Confirm | Self::ConfirmationBinding => vec![Op::WindowMove, Op::WindowResize],
            Self::InventoryEligibility => vec![Op::WindowEnumerate],
            Self::OutputIdentity | Self::MonitorKeys => vec![Op::OutputEnumerate],
            Self::OutputRotation | Self::ReservedEdge => vec![Op::OutputGeometryRead],
            Self::TombstoneResync => vec![Op::WindowEnumerate, Op::WindowObserve],
            Self::Inventory
            | Self::Unmaximize
            | Self::Placement
            | Self::PlacementConfirmation
            | Self::FocusRead
            | Self::FocusRequest
            | Self::FocusNoop
            | Self::WorkspaceList
            | Self::WorkspaceActivate
            | Self::WorkspaceMove
            | Self::Sticky
            | Self::Above
            | Self::Background
            | Self::Pointer
            | Self::SizeLimits
            | Self::Outputs
            | Self::OutputWatch
            | Self::Shortcuts
            | Self::Inspection
            | Self::Decorations
            | Self::Picker
            | Self::Maximize
            | Self::FocusMinimized
            | Self::Minimize => unreachable!("{self:?} is a facet case listed in CASES"),
        }
    }
}

/// A check a backend fails today, named with the date it was recorded and why. `run` fails once
/// the check passes, so the debt cannot outlive its fix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Waiver {
    pub check: Check,
    /// The ISO date (`YYYY-MM-DD`) the waiver was recorded.
    pub since: &'static str,
    pub reason: &'static str,
}

/// A session in a known state, ready for the cases.
pub struct OpenedSession<'a> {
    pub subject: ContractSubject<'a>,
    pub fixture: ContractFixture,
    pub declared: CapabilityReport,
    pub population: Population,
}

/// A scenario the backend cannot produce, with why; `capability` is the operation that
/// could not work without it and MUST then be absent from the declaration.
#[derive(Clone, Copy, Debug)]
pub struct Unsupported {
    pub reason: &'static str,
    pub capability: Option<BackendOperation>,
}

/// The same displays listed by the adapter before and after the platform renumbered or reordered
/// them, and one output whose rotation the native data states.
pub struct OutputTransition<'a> {
    pub before: Vec<OutputInfo>,
    pub after: Vec<OutputInfo>,
    /// The adapter's geometry over the native outputs.
    pub geometry: &'a dyn OutputGeometry,
    pub output: OutputId,
    /// The rotation the native data of `output` carries; `None` when it carries none.
    pub native_rotation: Option<Rotation>,
}

/// One output whose native data reserves an edge (a panel, a menu bar, a taskbar), read
/// through the adapter's geometry.
pub struct ReservedEdge<'a> {
    pub geometry: &'a dyn OutputGeometry,
    pub output: OutputId,
    /// The work area the native data of `output` states: its frame less the reserved edge.
    pub native_work_area: Rect,
    /// Who the platform leaves to keep frames out of the reserved edge.
    pub native_source: WorkAreaSource,
}

/// A session over a window the platform can remove while a resync is in flight.
pub struct TombstoneSession<'a> {
    /// A session driven by the clock the kit handed to the factory.
    pub session: &'a dyn SessionDriver,
    pub window: WindowId,
    /// Removes `window` from the platform and reports it the way the platform does.
    pub remove: Box<dyn FnMut() + 'a>,
}

/// The native facts of an ordinary application window: visible, titled, of the normal type and
/// owned by nobody. A harness whose fixture lists only such windows answers
/// [`ConformanceHarness::listing_facts`] with it.
pub fn ordinary_window_facts() -> ManageabilityFacts {
    ManageabilityFacts {
        visible: true,
        title: tessera_core::rules::TitleKnowledge::Present,
        window_type: Some(tessera_core::rules::WindowType::Normal),
        ..ManageabilityFacts::default()
    }
}

/// What a backend supplies to the kit. Every input has no default: a harness that cannot
/// supply one does not compile, and a check it fails needs a [`Waiver`].
pub trait ConformanceHarness {
    fn slug(&self) -> BackendSlug;
    fn profile(&self) -> SupportProfile;
    fn open(&self, scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported>;
    /// The checks this backend fails today; empty when it passes them all.
    fn waivers(&self) -> Vec<Waiver>;
    /// The clock the tombstone session and the confirmation engine are driven by.
    fn clock(&self) -> FakeClock;
    /// Performs `fault` on the fake behind the session `open` returned last.
    fn inject(&self, fault: Fault) -> Injection;
    /// The adapter's own event stream since the last call, pumping the fake as the platform would.
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError>;
    /// The backend timings in force for the adapter.
    fn timings(&self) -> BackendTimings;
    /// The native facts of `window`, one the steady session lists.
    fn listing_facts(&self, window: WindowId) -> ManageabilityFacts;
    fn output_transition(&self) -> OutputTransition<'_>;
    /// The outputs the adapter lists while exactly `connected` is connected, fed at the lowest
    /// source the adapter reads monitors from. `monitors::listed_monitors` reads them from a
    /// session.
    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)>;
    fn reserved_edge(&self) -> ReservedEdge<'_>;
    fn tombstone_session(&self, clock: &FakeClock) -> TombstoneSession<'_>;
}

/// One broken rule. `tag` is the stable `facet.rule` prefix of the contract's message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Violation {
    pub scenario: Scenario,
    pub tag: String,
    pub detail: String,
}

/// What became of one check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Passed,
    Failed,
    /// The declaration lacks every operation the check exercises, or the platform lacks its fault.
    Inapplicable,
    /// The check failed under a valid waiver.
    Waived,
}

/// The result of a run: every violation, and the outcome of every check.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Report {
    pub violations: Vec<Violation>,
    pub outcomes: BTreeMap<Check, Outcome>,
}

fn violation(scenario: Scenario, detail: String) -> Violation {
    let end = detail.find([':', ' ']).unwrap_or(detail.len());
    Violation {
        scenario,
        tag: detail[..end].to_owned(),
        detail,
    }
}

/// Runs every check that applies to the harness's declaration; empty means conformant.
pub fn run(harness: &dyn ConformanceHarness) -> Vec<Violation> {
    report(harness).violations
}

/// [`run`], with the outcome of every check.
pub fn report(harness: &dyn ConformanceHarness) -> Report {
    let mut violations = Vec::new();
    let mut failures: BTreeMap<Check, Vec<Violation>> = BTreeMap::new();
    let mut steady_declared = None;
    let mut waivers = harness.waivers();
    let mut inapplicable = BTreeSet::<Check>::new();
    let profile = harness.profile();
    for scenario in Scenario::ALL.iter().copied() {
        let session = match harness.open(scenario) {
            Ok(session) => session,
            Err(Unsupported { reason, capability }) => {
                let detail = match (scenario, capability) {
                    (Scenario::Steady, _) => format!("scenario.steady-unsupported: {reason}"),
                    (_, None) => format!("scenario.fault-not-injected: {scenario:?} ({reason})"),
                    (_, Some(operation))
                        if steady_declared.as_ref().is_some_and(
                            |declared: &CapabilityReport| declared.is_available(operation),
                        ) =>
                    {
                        format!(
                            "scenario.unsupported-but-declared: {} ({reason})",
                            operation.as_str()
                        )
                    }
                    (_, Some(_)) => continue,
                };
                violations.push(violation(scenario, detail));
                continue;
            }
        };
        if scenario == Scenario::Steady {
            violations.extend(profile_violations(profile, &session.declared));
            violations.extend(
                contract::operation_violations(&session.subject, &session.declared)
                    .into_iter()
                    .map(|detail| violation(scenario, detail)),
            );
        }
        if let Some(driver) = session.subject.driver {
            violations.extend(
                contract::session_violations(driver)
                    .into_iter()
                    .map(|detail| violation(scenario, detail)),
            );
        }
        let Some(fault) = Fault::of(scenario) else {
            steady(harness, &session, &mut failures);
            steady_declared = Some(session.declared);
            continue;
        };
        if !fault
            .checks()
            .iter()
            .any(|check| applies(*check, &session.declared))
        {
            continue;
        }
        let before = match session.subject.driver.map(|driver| driver.snapshot()) {
            Some(Ok(snapshot)) => snapshot,
            Some(Err(error)) => {
                violations.push(violation(
                    scenario,
                    format!("scenario.snapshot-failed: {error}"),
                ));
                continue;
            }
            None => {
                violations.push(violation(
                    scenario,
                    "scenario.no-session: the session has no driver".to_owned(),
                ));
                continue;
            }
        };
        match harness.inject(fault) {
            Injection::Performed => {
                let events = [harness.events(), harness.events()];
                for check in fault.checks() {
                    failures.entry(*check).or_default().extend(
                        faults::fault_violations(*check, &session, &before, &events)
                            .into_iter()
                            .map(|detail| violation(scenario, detail)),
                    );
                }
            }
            Injection::Inapplicable { reason } => {
                if reason.trim().is_empty() {
                    let tag = format!("conformance.inapplicable-unreasoned: {scenario:?}");
                    violations.push(violation(scenario, tag));
                }
                inapplicable.extend(fault.checks());
            }
            Injection::Waived(waiver) => {
                if !fault.checks().contains(&waiver.check) {
                    violations.push(violation(
                        scenario,
                        format!(
                            "conformance.waiver-misplaced: {:?} does not judge {scenario:?}",
                            waiver.check
                        ),
                    ));
                }
                for check in fault.checks() {
                    failures.entry(*check).or_default().push(violation(
                        scenario,
                        format!("scenario.fault-waived: {scenario:?} ({})", waiver.reason),
                    ));
                    waivers.push(Waiver {
                        check: *check,
                        ..waiver
                    });
                }
            }
        }
    }
    let Some(declared) = steady_declared else {
        return Report {
            violations,
            outcomes: BTreeMap::new(),
        };
    };
    let slug = harness.slug();
    let mut outcomes = BTreeMap::new();
    for check in Check::ALL.iter().copied() {
        let found = failures.remove(&check).unwrap_or_default();
        let applicable = applies(check, &declared) && !inapplicable.contains(&check);
        let waiver = waivers.iter().find(|waiver| waiver.check == check);
        let honoured = match waiver {
            Some(waiver) if !valid_date(waiver.since) || waiver.reason.trim().is_empty() => {
                violations.push(violation(
                    Scenario::Steady,
                    format!(
                        "conformance.waiver-undated: {slug}: {check:?} (since {:?}, reason {:?})",
                        waiver.since, waiver.reason
                    ),
                ));
                false
            }
            Some(_) if !applicable => {
                violations.push(violation(
                    Scenario::Steady,
                    format!("conformance.waiver-inapplicable: {slug}: {check:?}"),
                ));
                false
            }
            Some(_) if found.is_empty() => {
                violations.push(violation(
                    Scenario::Steady,
                    format!("conformance.waiver-expired: {slug}: {check:?} passes"),
                ));
                false
            }
            Some(_) => true,
            None => false,
        };
        let outcome = if !applicable {
            Outcome::Inapplicable
        } else if found.is_empty() {
            Outcome::Passed
        } else if honoured {
            Outcome::Waived
        } else {
            violations.extend(found);
            Outcome::Failed
        };
        outcomes.insert(check, outcome);
    }
    Report {
        violations,
        outcomes,
    }
}

/// The facet cases, the model checks and the population of the steady session.
fn steady(
    harness: &dyn ConformanceHarness,
    session: &OpenedSession<'_>,
    failures: &mut BTreeMap<Check, Vec<Violation>>,
) {
    let scenario = Scenario::Steady;
    let found = |details: Vec<String>| {
        details
            .into_iter()
            .map(|detail| violation(scenario, detail))
    };
    // Judged first: the facet cases move windows and activate workspaces.
    let before = session.subject.driver.map(|driver| driver.snapshot());
    for check in POPULATION_CHECKS {
        if applies(check, &session.declared) {
            let details = population_check(check, session, before.as_ref());
            failures.entry(check).or_default().extend(found(details));
        }
    }
    let subject = ContractSubject {
        minimized_window: session.population.window(Role::Minimized),
        ..session.subject
    };
    for case in CASES {
        if case_selected(case, &session.subject, &session.declared) {
            failures
                .entry(case.id)
                .or_default()
                .extend(found((case.check)(&subject, &session.fixture)));
        }
    }
    for check in Check::ALL.iter().filter(|check| {
        check.case().is_none()
            && !POPULATION_CHECKS.contains(check)
            && !Fault::ALL
                .iter()
                .any(|fault| fault.checks().contains(check))
    }) {
        if applies(*check, &session.declared) {
            failures
                .entry(*check)
                .or_default()
                .extend(found(model_check(*check, harness, session)));
        }
    }
}

/// Whether the declaration names any operation `check` exercises.
fn applies(check: Check, declared: &CapabilityReport) -> bool {
    let operations = check.operations();
    operations.is_empty()
        || operations
            .into_iter()
            .any(|operation| declared.is_available(operation))
}

/// A facet case runs when the session both declares and serves one of its operations; a declared
/// operation it does not serve is `<operation>.operation-missing`.
fn case_selected(
    case: &ContractCase,
    subject: &ContractSubject<'_>,
    declared: &CapabilityReport,
) -> bool {
    case.covers()
        .any(|operation| declared.is_available(operation) && subject.implements(operation))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_facet_case_names_its_own_check() {
        for check in Check::ALL {
            let cases = CASES.iter().filter(|case| case.id == *check).count();
            assert!(cases <= 1, "{check:?} names {cases} cases");
            assert!(!check.operations().is_empty() || cases == 0, "{check:?}");
        }
        for case in CASES {
            assert_eq!(case.id.case().map(|found| found.rule), Some(case.rule));
        }
    }

    #[test]
    fn the_focus_is_judged_before_a_window_is_kept_above() {
        let at = |check| CASES.iter().position(|case| case.id == check);
        let above = at(Check::Above).expect("the case of a window kept above");
        for check in [Check::FocusRequest, Check::FocusNoop] {
            assert!(
                at(check).is_some_and(|focus| focus < above),
                "{check:?} asks the focus for a window that may refuse it by then"
            );
        }
    }

    #[test]
    fn a_waiver_date_is_an_iso_calendar_date() {
        assert!(valid_date("2026-12-12"));
        for bad in [
            "",
            "2026-13-01",
            "2026-12-32",
            "26-12-12",
            "2026/12/12",
            "2026-1-01",
        ] {
            assert!(!valid_date(bad), "{bad}");
        }
    }
}
