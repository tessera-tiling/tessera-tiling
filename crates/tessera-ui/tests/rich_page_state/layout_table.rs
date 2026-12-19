// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::{
    ArrangementChoice, PreferencesModel, WorkspaceLayoutRow, layout_table, layout_used_in,
};

fn model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.workspace_layout_rows = [
        (0, "A", LayoutId::Tall),
        (1, "B", LayoutId::Wide),
        (2, "C", LayoutId::Tall),
    ]
    .into_iter()
    .map(|(workspace, name, layout)| WorkspaceLayoutRow {
        workspace,
        name: name.into(),
        layout,
    })
    .collect();
    model
}

#[test]
fn the_table_has_one_row_per_area_and_one_column_per_monitor() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.per_workspace_layouts = true;
    model.outputs = vec!["DP-1".into(), "DP-2".into()];
    model.arrangement = ArrangementChoice::IndependentPerOutput;
    model.workspace_output_layouts = vec![(1, "DP-2".into(), LayoutId::Column)];
    let table = layout_table(&model, &localizer);
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.columns.len(), 2);
    assert!(table.rows.iter().all(|row| row.cells.len() == 2));
    assert_eq!(table.rows[1].cells, [LayoutId::Wide, LayoutId::Column]);
}

#[test]
fn without_layout_memory_the_table_has_one_row() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.per_workspace_layouts = false;
    let table = layout_table(&model, &localizer);
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.rows[0].workspace, None);
}

#[test]
fn without_areas_the_memory_switch_is_gone_and_the_table_has_one_row() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.per_workspace_layouts = true;
    model
        .general
        .unavailable
        .insert(ControlId::PerWorkspaceLayouts.id().to_owned(), "x".into());
    assert_eq!(layout_table(&model, &localizer).rows.len(), 1);
}

#[test]
fn with_a_shared_layout_the_table_has_one_column() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.outputs = vec!["DP-1".into(), "DP-2".into()];
    model.arrangement = ArrangementChoice::Shared;
    assert_eq!(
        layout_table(&model, &localizer).columns,
        vec![(None, localizer.text("ui-layouts-all-monitors"))]
    );
}

#[test]
fn a_layout_names_every_area_it_is_in_use_on() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.per_workspace_layouts = true;
    assert_eq!(
        layout_used_in(&model, &localizer, LayoutId::Tall),
        ["A", "C"]
    );
}
