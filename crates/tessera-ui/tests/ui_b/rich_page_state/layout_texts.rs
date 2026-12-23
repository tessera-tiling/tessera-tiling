// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    PreferencesModel, WorkspaceLayoutRow, layout_used_in_text, no_main_pane_note,
};

#[test]
fn a_layout_in_use_names_its_places_and_one_out_of_use_names_none() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![WorkspaceLayoutRow {
        workspace: 0,
        name: "A".into(),
        layout: LayoutId::Tall,
    }];
    let used = layout_used_in_text(&model, &localizer, LayoutId::Tall).unwrap();
    assert!(used.contains('A'), "{used}");
    assert_eq!(
        layout_used_in_text(&model, &localizer, LayoutId::Wide),
        None
    );
}

#[test]
fn only_a_layout_without_a_main_pane_carries_the_note() {
    let localizer = Localizer::with_locale("en");
    assert!(LayoutId::Tall.is_paned());
    assert_eq!(no_main_pane_note(&localizer, LayoutId::Tall), None);
    assert!(!LayoutId::Grid.is_paned());
    assert!(no_main_pane_note(&localizer, LayoutId::Grid).is_some());
}
