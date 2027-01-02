// SPDX-License-Identifier: GPL-3.0-or-later
//! What the system does not offer is said only on the About page: the Areas page
//! names no reason and draws no move control without a destination. Host-neutral: no Win32
//! type is involved.

mod common;

use common::window;

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas::page_id;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::{
    DiagnosticsState, OpenWindows, PreferencesModel, WorkspaceLayoutRow, destination_unavailable,
    hidden_controls,
};
use tessera_ui::toolkit::id::{NodeId, Surface};

#[test]
fn the_page_states_no_reason_for_a_missing_destination() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    model.monitor_move_targets.clear();
    // Areas the session knows of, so only the missing capability keeps them from being targets.
    model.workspace_layout_rows = (0..2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Tall,
        })
        .collect();
    let content = NodeId::root(Surface::Preferences).child("content");
    let prefs = model.clone();
    let mut state = AreasPageState::new(
        content.clone(),
        Box::new(move || {
            (
                prefs.clone(),
                OpenWindows::Listed(vec![window(1, "Firefox", 0)]),
            )
        }),
    );
    let page = page_id(&content);
    let row = page.child("windows").keyed("row", "1");
    let _ = state.on_event(&row.child("says").child("select"), Edit::Toggle(true));
    // The page still draws the window and the selection bar.
    assert!(state.tree().get(&row).is_some());
    assert!(
        state
            .tree()
            .get(&page.child("selection").child("count"))
            .is_some()
    );
    // The model carries the reason; the page draws the window around it and never says it.
    assert_eq!(destination_unavailable(&model), Some("Cannot move"));
    let shown = format!("{:?}", state.tree().nodes().collect::<Vec<_>>());
    assert!(!shown.contains("Cannot move"), "{shown}");
    // No destination: no row has a move menu and the selection bar has no move button.
    assert!(
        state
            .tree()
            .nodes()
            .all(|node| !node.id.to_string().ends_with("/move"))
    );
}
#[test]
fn diagnostics_lists_what_the_system_does_not_offer() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    let hidden_group = |model: &PreferencesModel| {
        DiagnosticsState::new(model.clone(), Rc::clone(&localizer)).hidden_controls_group()
    };
    let group = hidden_group(&model);
    assert_eq!(group.title, localizer.text("ui-about-hidden-title"));
    assert_eq!(
        group.hint,
        localizer.text_with_pairs(
            "ui-about-hidden-hint",
            &[("command", "tessera --debug-info".to_owned())]
        )
    );
    assert!(group.rows.is_empty());
    assert_eq!(group.none, localizer.text("ui-about-hidden-none"));

    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "No areas".into());
    model
        .general
        .unavailable
        .insert("rules.click-picker".into(), "No picker".into());
    let rows = hidden_controls(&model, &localizer);
    assert_eq!(rows.len(), 2);
    // One row for each capability: the title over its reason.
    assert_eq!(hidden_group(&model).rows, rows);
}

/// Windows keeps no saved window sessions: with no sessions folder the sidebar lists no
/// Window sessions page, even with Pro.
#[test]
fn windows_lists_no_window_sessions_page() {
    use tessera_ui_windows::preferences::pages::navigation_entries;

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let slugs: Vec<_> = navigation_entries(&localizer, &model)
        .into_iter()
        .map(|entry| entry.slug)
        .collect();
    assert!(!slugs.contains(&"window-sessions"), "{slugs:?}");
}
