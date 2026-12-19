// SPDX-License-Identifier: GPL-3.0-or-later
//! Driving the preference rows through the shared state: each row operated the way a user
//! would, and the anchors the state builds from it.

use super::super::*;
use super::{Driven, RowOperator};

/// A [`RowOperator`] that drives every row through the state the core owns for its page
/// ([`RowsState`](crate::preferences::pages::state::RowsState), the Layouts and Shortcuts
/// states, the header of the shell), realized under the profile `P`. A library whose peers
/// send what the reader did to those states passes it to [`provider_rows_conform`] and writes
/// no driver of its own. `prefs` is the model the rows are driven over (the overlay channel and
/// the smart margins on, so the controls that need them accept input).
pub fn operate_through_state<P: crate::toolkit::profile::Profile>(
    prefs: &PreferencesModel,
    localizer: &std::rc::Rc<Localizer>,
) -> Box<RowOperator<'static>> {
    let prefs = prefs.clone();
    let localizer = std::rc::Rc::clone(localizer);
    Box::new(move |anchor, input| drive_through_state::<P>(&prefs, &localizer, anchor, input))
}

/// The anchors of the nodes the states under `P` build for the preference window: the rows of
/// every section, the Layouts and Shortcuts pages and the header of the shell — the same trees
/// a provider realizes into its native controls. A provider's test implements [`BuiltAnchors`]
/// over this, so the descriptor check reads what that provider really builds.
pub fn state_built_anchors<P: crate::toolkit::profile::Profile>(
    prefs: &PreferencesModel,
    localizer: &std::rc::Rc<Localizer>,
) -> Vec<String> {
    use std::rc::Rc;

    use crate::preferences::navigation::SectionId;
    use crate::preferences::pages::layouts_state::LayoutsPageState;
    use crate::preferences::pages::shell;
    use crate::preferences::pages::shortcuts::ShortcutsPageState;
    use crate::preferences::pages::state::{RowsState, Snapshot};

    let snapshot_of = || -> Snapshot {
        let prefs = prefs.clone();
        Box::new(move || draft_over(&prefs))
    };
    let mut trees: Vec<crate::toolkit::component::Tree> = Vec::new();
    for section in SectionId::all().iter().copied() {
        if let Ok(state) = RowsState::<P>::new(
            state_content(),
            section,
            Rc::clone(localizer),
            snapshot_of(),
        ) {
            trees.push(state.tree().clone());
        }
    }
    if let Ok(state) =
        LayoutsPageState::<P>::new(state_content(), Rc::clone(localizer), snapshot_of())
    {
        trees.push(state.tree().clone());
    }
    let shortcuts = ShortcutsPageState::new(
        state_content(),
        Rc::clone(localizer),
        Box::new({
            let prefs = prefs.clone();
            move || prefs.clone()
        }),
    );
    trees.push(shortcuts.tree().clone());
    trees.push(shell::shell(
        |_| true,
        SectionId::all()[0],
        Some(prefs.tiling_enabled),
    ));
    trees
        .iter()
        .flat_map(|tree| tree.nodes().filter_map(|node| node.anchor.clone()))
        .collect()
}

/// The changes the effects of a page send to the session.
fn submitted(
    effects: &[crate::preferences::pages::driver::PageEffect],
) -> impl Iterator<Item = PreferencesChange> + '_ {
    effects.iter().filter_map(|effect| match effect {
        crate::preferences::pages::driver::PageEffect::Submit(change) => Some(change.clone()),
        _ => None,
    })
}

fn state_content() -> crate::toolkit::id::NodeId {
    crate::toolkit::id::NodeId::root(crate::toolkit::id::Surface::Preferences)
        .child("window")
        .child("content")
}

fn draft_over(prefs: &PreferencesModel) -> PreferencesDraft {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = prefs.clone();
    PreferencesDraft::from_model(ui)
}

/// The text of the refusal the state declares under `refusal`, when it shows one.
fn shown_refusal(
    tree: &crate::toolkit::component::Tree,
    refusal: &str,
    localizer: &Localizer,
) -> Option<ChangeFailure> {
    tree.nodes()
        .find(|node| node.id.to_string() == refusal)
        .and_then(|node| node.text.as_ref())
        .map(|text| ChangeFailure::Rejected(text.resolve(localizer)))
}

fn drive_through_state<P: crate::toolkit::profile::Profile>(
    prefs: &PreferencesModel,
    localizer: &std::rc::Rc<Localizer>,
    anchor: &str,
    input: RowInput<'_>,
) -> Driven {
    use std::rc::Rc;

    use crate::preferences::edit::{ControlId, Edit};
    use crate::preferences::navigation::SectionId;
    use crate::preferences::pages::layouts_state::LayoutsPageState;
    use crate::preferences::pages::shortcuts::ShortcutsPageState;
    use crate::preferences::pages::state::{RowsState, Snapshot};
    use crate::preferences::pages::{rows, shell};
    use crate::toolkit::input::control_change;

    let mut sent: Vec<PreferencesChange> = Vec::new();
    let edit = match input {
        RowInput::Toggle(on) => Edit::Toggle(on),
        RowInput::Text(text) | RowInput::Invalid { text, .. } => Edit::Text(text.to_owned()),
    };

    // The organization switch is in the header of the shell, not on a page.
    if anchor == ControlId::Tiling.id() {
        let RowInput::Toggle(on) = input else {
            return None;
        };
        let tree = shell::shell(|_| true, SectionId::all()[0], Some(prefs.tiling_enabled));
        let node = tree
            .nodes()
            .find(|node| node.anchor.as_deref() == Some(anchor))?;
        let change = control_change(node, Edit::Toggle(on), prefs, localizer)?;
        return Some(change.map_err(|_| ChangeFailure::Rejected(String::new())));
    }

    // The recorders of the commands are the Shortcuts page's own.
    if anchor.starts_with("shortcuts.") && anchor != "shortcuts.command" {
        let (RowInput::Text(_) | RowInput::Invalid { .. }) = input else {
            return None;
        };
        let snapshot = prefs.clone();
        let mut state = ShortcutsPageState::new(
            state_content(),
            Rc::clone(localizer),
            Box::new(move || snapshot.clone()),
        );
        let recorder = state
            .tree()
            .nodes()
            .find(|node| node.anchor.as_deref() == Some(anchor))?
            .id
            .clone();
        sent.extend(submitted(&state.on_event(&recorder, edit)));
        let refusal = recorder.to_string().replace("recorder", "refusal");
        if let Some(failure) = shown_refusal(state.tree(), &refusal, localizer) {
            return Some(Err(failure));
        }
        let change = sent.last().cloned();
        return Some(Ok(change?));
    }

    let id = crate::preferences::navigation::control_of_key(anchor)?.id();
    let draft = draft_over(prefs);
    let pages = draft.pages(localizer);
    let page = pages
        .iter()
        .find(|page| page.controls.iter().any(|control| control.id == id))?;
    let control = page.controls.iter().find(|control| control.id == id)?;
    let node = rows::control_id(&state_content(), control);
    let snapshot_of = || -> Snapshot {
        let prefs = prefs.clone();
        Box::new(move || draft_over(&prefs))
    };
    // The Layouts page has a state of its own around the same rows, and its groups put the
    // rows under ids of their own.
    let (tree, node) = if page.section == SectionId::Layouts {
        let mut state =
            LayoutsPageState::<P>::new(state_content(), Rc::clone(localizer), snapshot_of())
                .ok()?;
        let control = state
            .tree()
            .nodes()
            .find(|n| n.anchor.as_deref() == Some(anchor))?
            .id
            .clone();
        sent.extend(submitted(&state.on_event(&control, edit)));
        (state.tree().clone(), control)
    } else {
        let mut state = RowsState::<P>::new(
            state_content(),
            page.section,
            Rc::clone(localizer),
            snapshot_of(),
        )
        .ok()?;
        if let Ok(effects) = state.on_control(&node, edit) {
            sent.extend(submitted(&effects));
        }
        (state.tree().clone(), node)
    };
    let row = node.to_string();
    let refusal = format!("{}/error", row.strip_suffix("/control").unwrap_or(&row));
    if let Some(failure) = shown_refusal(&tree, &refusal, localizer) {
        return Some(Err(failure));
    }
    let change = sent.last().cloned();
    Some(Ok(change?))
}
