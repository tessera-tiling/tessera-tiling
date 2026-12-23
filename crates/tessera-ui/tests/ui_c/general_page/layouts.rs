// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: where the main pane lives, what the page offers with one monitor
//! and what it never lists.

use tessera_ui::SectionId;
use tessera_ui::view_model::PreferencesDraft;

use super::controls;

/// The Layouts page has no scope or monitor row and no outputs or main pane group:
/// "Where to use" lists every connected monitor.
#[test]
fn the_layouts_page_has_no_scope_monitor_or_destination_groups() {
    let layouts = controls(SectionId::Layouts);
    for id in ["session.scope", "session.output"] {
        assert!(layouts.iter().all(|(_, got)| got != id), "{id} is gone");
    }
    for (group, _) in &layouts {
        assert!(
            !matches!(
                group.as_ref().map(|g| g.as_str()),
                Some("ui-section-general-monitors" | "ui-section-main-pane")
            ),
            "{group:?}"
        );
    }
}

/// One layout per monitor is offered only with more than one monitor connected.
#[test]
fn the_per_monitor_switch_is_offered_only_with_several_monitors() {
    let has = |outputs: &[&str]| {
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        draft.model.preferences.outputs = outputs.iter().map(|name| (*name).to_owned()).collect();
        draft
            .section_controls(SectionId::Layouts)
            .iter()
            .any(|control| control.id == "session.arrangement")
    };
    assert!(!has(&[]) && !has(&["DP-1"]) && has(&["DP-1", "DP-2"]));
}

#[test]
fn the_main_pane_controls_live_on_layouts() {
    let ids =
        |section| -> Vec<String> { controls(section).into_iter().map(|(_, id)| id).collect() };
    let layouts = ids(SectionId::Layouts);
    let session = ids(SectionId::Session);
    for id in ["session.main-pane-count", "session.main-pane-ratio"] {
        assert!(
            layouts.contains(&id.to_owned()),
            "{id} is a Layouts control"
        );
        assert!(
            !session.contains(&id.to_owned()),
            "{id} left the Session page"
        );
    }
}

/// The note under the main pane size says where it is saved: saved while
/// the area memory is on, session-only otherwise.
#[test]
fn the_main_pane_note_agrees_with_where_it_is_saved() {
    let note = |per_area: bool| {
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        draft.model.preferences.per_workspace_layouts = per_area;
        draft
            .section_controls(SectionId::Layouts)
            .into_iter()
            .find(|control| control.id == "session.main-pane-ratio")
            .expect("the main pane size")
            .description_id
    };
    assert_eq!(
        note(true),
        Some(tessera_i18n::ids::UI_DESTINATION_SAVED_HINT)
    );
    assert_eq!(
        note(false),
        Some(tessera_i18n::ids::UI_SECTION_LAYOUTS_SESSION_HINT)
    );
}

/// The Areas card titles its main pane settings from one rule: saved while the area
/// memory is on, for the session otherwise.
#[test]
fn the_main_pane_destination_follows_the_area_memory() {
    use tessera_ui::preferences::sections::{AdjustmentDestination, main_pane_destination};
    for per_area in [true, false] {
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        draft.model.preferences.per_workspace_layouts = per_area;
        assert_eq!(
            main_pane_destination(&draft.model.preferences),
            if per_area {
                AdjustmentDestination::SavedInConfiguration
            } else {
                AdjustmentDestination::SessionOnly
            }
        );
    }
}
