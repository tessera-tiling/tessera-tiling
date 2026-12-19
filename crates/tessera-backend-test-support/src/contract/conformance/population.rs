// SPDX-License-Identifier: GPL-3.0-or-later
//! The fixture every harness builds: two outputs side by side, two workspaces and one window of
//! each [`Role`], judged against the window-state facts the adapter declares it reads.

use tessera_backend::facets::OutputId;
use tessera_backend::inspection::{
    InspectionFacet, InspectionRequest, InspectionScope, TitleVisibility, WindowDebugInfo,
};
use tessera_backend::{BackendEvent, Snapshot, WindowFact, WindowFactSet, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::observed::{Observed, Unobserved, WindowMembership};
use tessera_core::rules::{UnmanagedReason, WindowRuleSet};

/// What the kit expects of one fixture window.
#[derive(Clone, Copy, Debug, Eq, PartialEq, strum::VariantArray)]
pub enum Role {
    /// Shown on the first workspace and the first output, in no special state.
    Ordinary,
    Minimized,
    Fullscreen,
    /// Maximized on the second output.
    Maximized,
    /// On the second workspace while the first one is active.
    OtherWorkspace,
    /// On every workspace.
    Sticky,
    /// A modal dialog transient for the ordinary window.
    Transient,
}

impl Role {
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;

    /// The fact this window is the one known-true example of; every other fact is false for it.
    pub const fn exercises(self) -> Option<WindowFact> {
        match self {
            Self::Ordinary => None,
            Self::Minimized => Some(WindowFact::Iconic),
            Self::Fullscreen => Some(WindowFact::Fullscreen),
            Self::Maximized => Some(WindowFact::Maximized),
            Self::OtherWorkspace => Some(WindowFact::OffSpace),
            Self::Sticky => Some(WindowFact::Sticky),
            Self::Transient => Some(WindowFact::Modal),
        }
    }

    /// The index of the fixture output the window lies on.
    pub const fn output(self) -> usize {
        match self {
            Self::Maximized => 1,
            _ => 0,
        }
    }

    /// Whether the window only exists on a platform with workspaces.
    pub const fn needs_workspaces(self) -> bool {
        matches!(self, Self::OtherWorkspace | Self::Sticky)
    }
}

/// The fixture as the harness built it: the adapter's ids for the two outputs, the two
/// workspaces (the first one active) and the window of each role.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Population {
    /// Left, then right.
    pub outputs: Vec<OutputId>,
    /// Empty when the platform has no workspaces Tessera can name: the windows of the roles that
    /// need them are then omitted, and only those.
    pub workspaces: Vec<WorkspaceId>,
    pub windows: Vec<(Role, WindowId)>,
}

impl Population {
    pub fn window(&self, role: Role) -> Option<WindowId> {
        self.windows
            .iter()
            .find(|(listed, _)| *listed == role)
            .map(|(_, window)| *window)
    }

    fn role(&self, window: WindowId) -> Option<Role> {
        self.windows
            .iter()
            .find(|(_, listed)| *listed == window)
            .map(|(role, _)| *role)
    }
}

/// Every window the inspection facet lists, managed or not; empty without the facet or when the
/// dump fails (the inspection case reports that failure).
pub(super) fn inspected(inspection: Option<&dyn InspectionFacet>) -> Vec<WindowDebugInfo> {
    inspection
        .and_then(|facet| {
            facet
                .windows(
                    InspectionRequest {
                        scope: InspectionScope::All,
                        titles: TitleVisibility::Visible,
                    },
                    &WindowRuleSet::default(),
                )
                .ok()
        })
        .unwrap_or_default()
}

/// The inspected window `window` when the core verdict leaves it unmanaged.
fn unmanaged(dump: &[WindowDebugInfo], window: WindowId) -> Option<&WindowDebugInfo> {
    dump.iter()
        .find(|info| info.id == window.raw() && !info.is_managed)
}

/// `fixture.*`: the population spans two outputs and, where the platform has them, two
/// workspaces, and the snapshot lists every window of it the core verdict manages. The inventory
/// is a projection of the managed verdict, so a window the inspection `dump` shows unmanaged (the
/// modal transient one, on an adapter that reads the modal fact or the parent) may be left out;
/// without that evidence every window is listed.
pub(super) fn fixture_violations(
    population: &Population,
    snapshot: &Snapshot,
    dump: &[WindowDebugInfo],
) -> Vec<String> {
    let mut found = Vec::new();
    if population.outputs.len() != 2
        || population.outputs.iter().any(|output| {
            !snapshot
                .outputs
                .iter()
                .any(|listed| listed.output == *output)
        })
    {
        found.push(format!(
            "fixture.outputs: {:?} are not two listed outputs",
            population.outputs
        ));
    }
    let workspaces = !population.workspaces.is_empty();
    if workspaces
        && (population.workspaces.len() != 2
            || population
                .workspaces
                .iter()
                .any(|workspace| !snapshot.workspaces.contains(workspace))
            || snapshot.workspace != population.workspaces[0])
    {
        found.push(format!(
            "fixture.workspaces: {:?} are not two listed workspaces, the first one active",
            population.workspaces
        ));
    }
    for role in Role::ALL {
        if role.needs_workspaces() && !workspaces {
            continue;
        }
        match population.window(*role) {
            None => found.push(format!("fixture.window-missing: {role:?}")),
            Some(window)
                if snapshot.window(window).is_none() && unmanaged(dump, window).is_none() =>
            {
                found.push(format!("fixture.window-unlisted: {role:?} {window:?}"));
            }
            Some(_) => {}
        }
    }
    found
}

/// `state.facts`: a fact the adapter declares is known for the window that exercises it and
/// never contradicts the fixture; a fact it does not declare is unknown as unsupported. The modal
/// window the inventory leaves out is judged by the reason the inspection `dump` gives for it.
pub(super) fn state_violations(
    population: &Population,
    snapshot: &Snapshot,
    observable: WindowFactSet,
    dump: &[WindowDebugInfo],
) -> Vec<String> {
    let mut found = Vec::new();
    if observable.contains(WindowFact::Modal)
        && let Some(window) = population.window(Role::Transient)
        && snapshot.window(window).is_none()
        && let Some(info) = unmanaged(dump, window)
        && info.unmanaged_reason != Some(UnmanagedReason::Modal)
    {
        found.push(format!(
            "state.unread: Transient Modal is unmanaged as {:?}, the fixture holds a modal",
            info.unmanaged_reason
        ));
    }
    for (role, info) in listed(population, snapshot) {
        for fact in WindowFactSet::all().iter() {
            let value = fact.read(&info.state);
            let expected = role.exercises() == Some(fact);
            if !observable.contains(fact) {
                // The port itself knows a fullscreen window is not maximized.
                let derived = fact == WindowFact::Maximized
                    && WindowFact::Fullscreen.read(&info.state).is_known_true()
                    && value == Observed::Known(false);
                if value != Observed::Unknown(Unobserved::Unsupported) && !derived {
                    found.push(format!(
                        "state.undeclared: {role:?} {fact:?} is {value:?}, not unsupported"
                    ));
                }
                continue;
            }
            match value {
                Observed::Known(known) if known != expected => found.push(format!(
                    "state.mismatch: {role:?} {fact:?} is {known}, the fixture holds {expected}"
                )),
                Observed::Unknown(reason) if expected => found.push(format!(
                    "state.unread: {role:?} {fact:?} is {reason:?}, the fixture holds true"
                )),
                Observed::Known(_) | Observed::Unknown(_) => {}
            }
        }
    }
    found
}

/// `outputs.assignment`: each window names the output the fixture placed it on. A minimized
/// window or one on another workspace may name none.
pub(super) fn output_violations(population: &Population, snapshot: &Snapshot) -> Vec<String> {
    listed(population, snapshot)
        .filter_map(|(role, info)| {
            let expected = population.outputs.get(role.output()).copied();
            let hidden = matches!(role, Role::Minimized | Role::OtherWorkspace);
            (info.output != expected && !(hidden && info.output.is_none())).then(|| {
                format!(
                    "outputs.assignment: {role:?} is on {:?}, the fixture placed it on {expected:?}",
                    info.output
                )
            })
        })
        .collect()
}

/// `workspace.membership`: the sticky window is on every workspace, the other-workspace window
/// on the second one, every other window on the first one.
pub(super) fn membership_violations(population: &Population, snapshot: &Snapshot) -> Vec<String> {
    let [first, second] = population.workspaces[..] else {
        return Vec::new();
    };
    listed(population, snapshot)
        .filter_map(|(role, info)| {
            let expected = match role {
                Role::Sticky => WindowMembership::All,
                Role::OtherWorkspace => WindowMembership::One(second),
                _ => WindowMembership::One(first),
            };
            (info.membership != expected).then(|| {
                format!(
                    "workspace.membership: {role:?} is {:?}, the fixture holds {expected:?}",
                    info.membership
                )
            })
        })
        .collect()
}

/// `state.events`: every state the adapter's events carry for an unchanged fixture window is the
/// one its snapshot reported, and at least one does unless the adapter reported a loss.
pub(super) fn state_event_violations(
    population: &Population,
    snapshot: &Snapshot,
    events: &[BackendEvent],
) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = false;
    for event in events {
        if let BackendEvent::WindowStateChanged { window, state } = event
            && let Some(role) = population.role(*window)
            && let Some(info) = snapshot.window(*window)
        {
            seen = true;
            if info.state != *state {
                found.push(format!(
                    "state.events.diverged: {role:?} snapshot {:?} event {state:?}",
                    info.state
                ));
            }
        }
    }
    let lost = events.iter().any(|event| {
        matches!(
            event,
            BackendEvent::SessionInvalidated {
                reason: tessera_backend::events::SessionInvalidation::EventLoss,
                ..
            }
        )
    });
    if !seen && !lost {
        found.push("state.events.unexercised: no state event for a fixture window".to_owned());
    }
    found
}

fn listed<'a>(
    population: &'a Population,
    snapshot: &'a Snapshot,
) -> impl Iterator<Item = (Role, &'a tessera_backend::facets::WindowInfo)> + 'a {
    population
        .windows
        .iter()
        .filter_map(|(role, window)| snapshot.window(*window).map(|info| (*role, info)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::fakes::populated;
    use tessera_core::geometry::Rect;
    use tessera_core::rules::WindowPlacementClass;

    /// The populated session with its modal window left out of the inventory.
    fn without_modal() -> (Snapshot, Population, WindowId) {
        let (mut snapshot, population) = populated();
        let modal = population.window(Role::Transient).expect("modal window");
        snapshot.windows.retain(|info| info.window != modal);
        (snapshot, population, modal)
    }

    fn inspected_as(window: WindowId, reason: Option<UnmanagedReason>) -> Vec<WindowDebugInfo> {
        vec![WindowDebugInfo {
            id: window.raw(),
            title: String::new(),
            app_name: String::new(),
            application_instance: String::new(),
            frame: Rect::new(0, 0, 1, 1).expect("rect"),
            frame_extents: None,
            is_managed: reason.is_none(),
            unmanaged_reason: reason,
            placement: WindowPlacementClass::Excluded,
            pid: None,
        }]
    }

    #[test]
    fn an_unlisted_window_needs_an_unmanaged_verdict() {
        let (snapshot, population, modal) = without_modal();
        let unlisted = vec![format!("fixture.window-unlisted: Transient {modal:?}")];
        assert_eq!(fixture_violations(&population, &snapshot, &[]), unlisted);
        assert_eq!(
            fixture_violations(&population, &snapshot, &inspected_as(modal, None)),
            unlisted
        );
        assert!(
            fixture_violations(
                &population,
                &snapshot,
                &inspected_as(modal, Some(UnmanagedReason::Modal))
            )
            .is_empty()
        );
    }

    #[test]
    fn an_unlisted_modal_window_is_unmanaged_as_modal() {
        let (snapshot, population, modal) = without_modal();
        let state = |reason| {
            state_violations(
                &population,
                &snapshot,
                WindowFactSet::all(),
                &inspected_as(modal, Some(reason)),
            )
        };
        assert!(state(UnmanagedReason::Modal).is_empty());
        assert_eq!(
            state(UnmanagedReason::Transient),
            vec![
                "state.unread: Transient Modal is unmanaged as Some(Transient), the fixture holds \
                 a modal"
                    .to_owned()
            ]
        );
    }
}
