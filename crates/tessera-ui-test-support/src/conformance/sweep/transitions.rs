// SPDX-License-Identifier: GPL-3.0-or-later
//! Patched equals fresh: a provider realizes each of a closed list of page changes in one
//! window, then realizes the page it ends on from nothing, and the two native trees must show
//! the same. Each change is a change of the session the core builds the page from, never an
//! edited tree, and the list makes the realizer create, update, move and remove peers.

use std::fmt::Debug;

use tessera_settings::NotificationStyle;

use crate::preferences::navigation::SectionId;
use crate::preferences::{ArrangementChoice, PreferencesModel};
use crate::toolkit::component::Tree;
use crate::toolkit::names::ColorScheme;
use crate::toolkit::profile::Profile;

use super::{
    PeerInventory, SWEPT_WIDTHS, SessionState, SweptPage, floating_rule, swept_session, viewport,
    window_tree,
};

/// One change of the page: the page before it and the page after it.
#[derive(Clone, Debug)]
pub struct Transition {
    pub name: &'static str,
    pub before: SweptPage,
    pub after: SweptPage,
}

/// The changes every provider realizes, each to be run both ways: a switch revealing rows,
/// another area selected, a rule added, per-monitor layouts turned off, a cycle row moved and
/// the window narrowed to its compact form.
pub fn transitions<P: Profile>() -> Vec<Transition> {
    let [narrow, wide] = SWEPT_WIDTHS;
    let page = |section, state, width, edit: &dyn Fn(&mut PreferencesModel)| {
        // Each change is about patching, not wording: the session that offers every control.
        let (mut model, windows) = swept_session(state, crate::Platform::Linux);
        edit(&mut model);
        SweptPage {
            section,
            state,
            scheme: ColorScheme::Light,
            viewport: viewport(width),
            tree: window_tree::<P>(section, state, (model, windows)),
        }
    };
    let same = |_: &mut PreferencesModel| {};
    let edited = |name, section, state, edit: &dyn Fn(&mut PreferencesModel)| Transition {
        name,
        before: page(section, state, wide, &same),
        after: page(section, state, wide, edit),
    };
    vec![
        edited(
            "a choice hides rows",
            SectionId::Application,
            SessionState::Fresh,
            &|model| model.general.notification_style = NotificationStyle::System,
        ),
        Transition {
            name: "another area is selected",
            before: page(SectionId::Session, SessionState::Populated, wide, &same),
            after: page(
                SectionId::Session,
                SessionState::PopulatedEmptyArea,
                wide,
                &same,
            ),
        },
        edited(
            "a rule is added",
            SectionId::Rules,
            SessionState::Populated,
            &|model| {
                model
                    .floating
                    .applications
                    .push(floating_rule("kitty", &["Scratchpad"], true));
            },
        ),
        edited(
            "per-monitor layouts turn off",
            SectionId::Layouts,
            SessionState::Populated,
            &|model| model.arrangement = ArrangementChoice::Shared,
        ),
        edited(
            "a cycle row moves",
            SectionId::Layouts,
            SessionState::Fresh,
            &|model| model.layouts.active_cycle.rotate_left(1),
        ),
        Transition {
            name: "the window narrows to its compact form",
            before: page(SectionId::Application, SessionState::Fresh, wide, &same),
            after: page(SectionId::Application, SessionState::Fresh, narrow, &same),
        },
    ]
}

/// Every way `patched`, the peers a library patched to show `tree`, differs from `fresh`, the
/// peers it built for `tree` from nothing: a node with a peer on one side only, or a peer whose
/// role, accessible name, state, selection or enabled flag differs, or whose frame drifts
/// further than the fresh inventory's tolerance. Empty when the two agree.
pub fn patched_violations<R: PartialEq + Debug>(
    tree: &Tree,
    patched: &impl PeerInventory<Role = R>,
    fresh: &impl PeerInventory<Role = R>,
) -> Vec<String> {
    let tolerance = fresh.tolerance();
    let mut violations = Vec::new();
    for node in tree.nodes() {
        let id = &node.id;
        let (patched, fresh) = match (patched.peer(id), fresh.peer(id)) {
            (None, None) => continue,
            (Some(_), None) => {
                violations.push(format!(
                    "{id:?}: a patched peer a fresh realization has not"
                ));
                continue;
            }
            (None, Some(_)) => {
                violations.push(format!(
                    "{id:?}: no patched peer, a fresh realization has one"
                ));
                continue;
            }
            (Some(patched), Some(fresh)) => (patched, fresh),
        };
        let mut differs = |field: &str, patched: &dyn Debug, fresh: &dyn Debug, same: bool| {
            if !same {
                violations.push(format!(
                    "{id:?}: patched {field} {patched:?}, fresh {fresh:?}"
                ));
            }
        };
        differs(
            "role",
            &patched.role,
            &fresh.role,
            patched.role == fresh.role,
        );
        differs(
            "accessible name",
            &patched.accessible_name,
            &fresh.accessible_name,
            patched.accessible_name == fresh.accessible_name,
        );
        differs(
            "state",
            &patched.state,
            &fresh.state,
            patched.state == fresh.state,
        );
        differs(
            "selection",
            &patched.selected,
            &fresh.selected,
            patched.selected == fresh.selected,
        );
        differs(
            "enabled",
            &patched.enabled,
            &fresh.enabled,
            patched.enabled == fresh.enabled,
        );
        let (p, f) = (patched.rect, fresh.rect);
        let near = [
            (p.x, f.x),
            (p.y, f.y),
            (p.width, f.width),
            (p.height, f.height),
        ]
        .into_iter()
        .all(|(a, b)| a.abs_diff(b) <= tolerance);
        differs("frame", &p, &f, near);
    }
    violations
}

/// Panics unless every transition, run both ways, leaves the peers `realize` patched equal to
/// the peers it builds fresh. `realize` realizes the pages it is given in order, in one window,
/// and returns the inventory of the last one.
pub fn assert_patched_equals_fresh<I>(
    transitions: &[Transition],
    mut realize: impl FnMut(&[&SweptPage]) -> I,
) where
    I: PeerInventory,
    I::Role: PartialEq + Debug,
{
    let mut failures = Vec::new();
    for transition in transitions {
        for (from, to, way) in [
            (&transition.before, &transition.after, "forth"),
            (&transition.after, &transition.before, "back"),
        ] {
            let patched = realize(&[from, to]);
            let fresh = realize(&[to]);
            let found = patched_violations(&to.tree, &patched, &fresh);
            if !found.is_empty() {
                failures.push(format!(
                    "{} ({way}):\n  {}",
                    transition.name,
                    found.join("\n  ")
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "patched peers differ from fresh ones:\n{}",
        failures.join("\n")
    );
}
