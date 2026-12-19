// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform faults every harness injects into its fake, and the rules the adapter's own event
//! stream must follow after each one.

use tessera_backend::events::SessionInvalidation;
use tessera_backend::registry::BackendError;
use tessera_backend::{BackendEvent, Snapshot};

use super::population::{Population, Role, state_event_violations};
use super::{Check, OpenedSession, Scenario, Waiver};

/// A fault the harness performs on the fake behind the session it opened last.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    /// The platform announces the unchanged state of every fixture window, many times over.
    EventFlood,
    /// The peer the adapter talks to goes away.
    PeerDrop,
    /// The fixture's ordinary window is destroyed.
    WindowVanishesMidRequest,
    /// The permission the adapter works under is withdrawn.
    PermissionRevoked,
    /// The window manager or the integration restarts.
    RestartedSession,
}

impl Fault {
    pub const ALL: [Self; 5] = [
        Self::EventFlood,
        Self::PeerDrop,
        Self::WindowVanishesMidRequest,
        Self::PermissionRevoked,
        Self::RestartedSession,
    ];

    /// The fault a scenario stands for; `None` for the steady session.
    pub const fn of(scenario: Scenario) -> Option<Self> {
        match scenario {
            Scenario::Steady => None,
            Scenario::EventFlood => Some(Self::EventFlood),
            Scenario::PeerDrop => Some(Self::PeerDrop),
            Scenario::WindowVanishesMidRequest => Some(Self::WindowVanishesMidRequest),
            Scenario::PermissionRevoked => Some(Self::PermissionRevoked),
            Scenario::RestartedSession => Some(Self::RestartedSession),
        }
    }

    /// The checks judged on the adapter's stream after this fault.
    pub const fn checks(self) -> &'static [Check] {
        match self {
            Self::EventFlood => &[Check::EventsOrder, Check::StateEvents],
            Self::PeerDrop => &[Check::PeerDrop],
            Self::WindowVanishesMidRequest => &[Check::EventsLoss],
            Self::PermissionRevoked => &[Check::SessionPermission],
            Self::RestartedSession => &[Check::SessionRestart],
        }
    }
}

/// What the harness did with a fault: performed it on its fake, names the dated waiver of the
/// check it cannot yet be judged by, or states why the platform cannot have the fault at all.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Injection {
    Performed,
    Waived(Waiver),
    Inapplicable { reason: &'static str },
}

/// The violations of `check` after `fault`. `before` is the snapshot read before the fault,
/// `events` the adapter's stream after it.
pub(super) fn fault_violations(
    check: Check,
    session: &OpenedSession<'_>,
    before: &Snapshot,
    events: &[Result<Vec<BackendEvent>, BackendError>; 2],
) -> Vec<String> {
    let first = events[0].as_deref().unwrap_or_default();
    let invalidated = |reasons: &[SessionInvalidation]| {
        first.iter().any(|event| {
            matches!(event, BackendEvent::SessionInvalidated { reason, .. } if reasons.contains(reason))
        })
    };
    match check {
        Check::EventsOrder => match events {
            [Ok(first), Ok(second)] => (!second.is_empty() && first == second)
                .then(|| format!("events.order.redelivered: the second drain repeats {second:?}"))
                .into_iter()
                .collect(),
            [Err(error), _] | [_, Err(error)] => {
                vec![format!("events.order.drain-failed: {error}")]
            }
        },
        Check::StateEvents => state_event_violations(&session.population, before, first),
        Check::EventsLoss => vanish_violations(&session.population, &events[0]),
        Check::PeerDrop => (events[0].is_ok()
            && !invalidated(&[SessionInvalidation::IntegrationLost]))
        .then(|| "session.peer-drop.not-reported: no error and no integration loss".to_owned())
        .into_iter()
        .collect(),
        Check::SessionPermission => (events[0].is_ok()
            && !invalidated(&[SessionInvalidation::PermissionRevoked]))
        .then(|| "session.permission.revocation-not-reported".to_owned())
        .into_iter()
        .collect(),
        Check::SessionRestart => (!invalidated(&[
            SessionInvalidation::SessionRestarted,
            SessionInvalidation::IntegrationLost,
        ]))
        .then(|| "session.restart.not-announced".to_owned())
        .into_iter()
        .collect(),
        other => unreachable!("{other:?} is not judged after a fault"),
    }
}

/// `events.loss`: the vanished window is reported closed, or the session resynchronised.
fn vanish_violations(
    population: &Population,
    events: &Result<Vec<BackendEvent>, BackendError>,
) -> Vec<String> {
    let Some(window) = population.window(Role::Ordinary) else {
        return vec!["events.loss.no-window: the fixture has no ordinary window".to_owned()];
    };
    let reported = events.as_ref().is_ok_and(|events| {
        events.iter().any(|event| {
            matches!(event, BackendEvent::WindowDisappeared(gone) if *gone == window)
                || matches!(event, BackendEvent::SessionInvalidated { .. })
        })
    });
    (!reported)
        .then(|| {
            format!(
                "events.loss.close-not-delivered: {window:?} vanished with no close and no resync \
                 ({events:?})"
            )
        })
        .into_iter()
        .collect()
}
