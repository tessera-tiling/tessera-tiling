// SPDX-License-Identifier: GPL-3.0-or-later
//! The checks a steady session is judged by outside the facet cases: the harness's model inputs,
//! the declared profile and the fixture population.

use tessera_backend::WindowFactSet;
use tessera_backend::capabilities::{CapabilityReport, SupportProfile};
use tessera_backend::facets::Snapshot;
use tessera_backend::registry::BackendError;

use super::population::{
    fixture_violations, inspected, membership_violations, output_violations, state_violations,
};
use super::{Check, ConformanceHarness, OpenedSession, Scenario, Violation, violation};
use crate::contract;

/// The checks that read the harness's inputs instead of a facet.
pub(super) fn model_check(
    check: Check,
    harness: &dyn ConformanceHarness,
    session: &OpenedSession<'_>,
) -> Vec<String> {
    let subject = &session.subject;
    match check {
        Check::DerivedCapabilities => match subject.driver {
            Some(driver) => {
                contract::derived_capability_violations_of(session.declared.operations(), driver)
            }
            None => vec!["capabilities.derived: no-session".to_owned()],
        },
        Check::ClassifiedErrors => contract::classified_error_violations(
            subject.window_focus_request,
            subject.geometry_request,
            &session.fixture,
        ),
        Check::FocusNoop => match (subject.window_focus_request, subject.window_focus_read) {
            (Some(request), Some(read)) => contract::model::focus_noop_violations_on(
                subject.timeline(),
                request,
                read,
                &session.fixture,
            ),
            _ => vec!["focus.noop.focus-not-observed: no focus read".to_owned()],
        },
        Check::Confirm => contract::confirm_violations(&harness.clock(), harness.timings()),
        Check::ConfirmationBinding => {
            contract::confirmation_violations(subject, &session.fixture, &session.declared)
        }
        Check::InventoryEligibility => match subject.driver.map(|driver| driver.snapshot()) {
            Some(Ok(snapshot)) => contract::inventory_eligibility_violations(&snapshot, |window| {
                harness.listing_facts(window)
            }),
            Some(Err(error)) => vec![format!("inventory.eligibility: snapshot failed: {error}")],
            None => vec!["inventory.eligibility: no-session".to_owned()],
        },
        Check::OutputIdentity => {
            let transition = harness.output_transition();
            contract::output_identity_violations(&transition.before, &transition.after)
        }
        Check::MonitorKeys => contract::monitors::monitor_key_violations(|connected| {
            harness.listed_monitors(connected)
        }),
        Check::OutputRotation => {
            let transition = harness.output_transition();
            contract::rotation_violations(
                transition.geometry,
                transition.output,
                transition.native_rotation,
            )
        }
        Check::ReservedEdge => {
            let edge = harness.reserved_edge();
            contract::reserved_edge_violations(
                edge.geometry,
                edge.output,
                edge.native_work_area,
                edge.native_source,
            )
        }
        Check::TombstoneResync => {
            let clock = harness.clock();
            let mut session = harness.tombstone_session(&clock);
            contract::tombstone_resync_violations(
                &clock,
                session.session,
                session.window,
                &mut session.remove,
            )
        }
        Check::Inventory
        | Check::Unmaximize
        | Check::Placement
        | Check::PlacementConfirmation
        | Check::FocusRead
        | Check::FocusRequest
        | Check::WorkspaceList
        | Check::WorkspaceActivate
        | Check::WorkspaceMove
        | Check::Sticky
        | Check::Above
        | Check::Background
        | Check::Pointer
        | Check::SizeLimits
        | Check::Outputs
        | Check::OutputWatch
        | Check::Shortcuts
        | Check::Inspection
        | Check::Decorations
        | Check::Picker
        | Check::Maximize
        | Check::Minimize => unreachable!("{check:?} is a facet case run per scenario"),
        Check::EventsOrder
        | Check::EventsLoss
        | Check::SessionRestart
        | Check::SessionPermission
        | Check::StateEvents
        | Check::PeerDrop => unreachable!("{check:?} is judged after a fault"),
        Check::Population
        | Check::StateFacts
        | Check::OutputAssignment
        | Check::WorkspaceMembership => {
            unreachable!("{check:?} is judged on the population before the facet cases")
        }
    }
}

/// The checks judged on the populated session before the facet cases change it.
pub(super) const POPULATION_CHECKS: [Check; 4] = [
    Check::Population,
    Check::StateFacts,
    Check::OutputAssignment,
    Check::WorkspaceMembership,
];

/// A population check judged on `before`, the snapshot taken before the facet cases moved
/// windows and activated workspaces: on a later one, a window on the first workspace is
/// rightly off-space.
pub(super) fn population_check(
    check: Check,
    session: &OpenedSession<'_>,
    before: Option<&Result<Snapshot, BackendError>>,
) -> Vec<String> {
    let driver = session.subject.driver;
    match before {
        Some(Ok(snapshot)) => match check {
            Check::Population => fixture_violations(&session.population, snapshot),
            Check::StateFacts => state_violations(
                &session.population,
                snapshot,
                driver.map_or(WindowFactSet::empty(), |driver| driver.observable_facts()),
                &inspected(session.subject.inspection),
            ),
            Check::OutputAssignment => output_violations(&session.population, snapshot),
            _ => membership_violations(&session.population, snapshot),
        },
        // The population itself is judged only on a snapshot it can read.
        _ if check == Check::Population => Vec::new(),
        Some(Err(error)) => vec![format!("state.snapshot-failed: {error}")],
        None => vec!["state.no-session: the session has no driver".to_owned()],
    }
}

pub(super) fn profile_violations(
    profile: SupportProfile,
    declared: &CapabilityReport,
) -> Vec<Violation> {
    let required = profile
        .required()
        .iter()
        .filter(|op| !declared.is_available(**op));
    let forbidden = profile
        .forbidden()
        .iter()
        .filter(|op| declared.is_available(**op));
    required
        .map(|op| format!("capabilities.profile: {} is required", op.as_str()))
        .chain(forbidden.map(|op| format!("capabilities.profile: {} is forbidden", op.as_str())))
        .map(|detail| violation(Scenario::Steady, detail))
        .collect()
}

/// `YYYY-MM-DD` with a plausible month and day.
pub(super) fn valid_date(date: &str) -> bool {
    let parts: Vec<&str> = date.split('-').collect();
    let number = |part: &str, len: usize| {
        (part.len() == len && part.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    match parts.as_slice() {
        [year, month, day] => {
            number(year, 4).is_some()
                && number(month, 2).is_some_and(|month| (1..=12).contains(&month))
                && number(day, 2).is_some_and(|day| (1..=31).contains(&day))
        }
        _ => false,
    }
}
