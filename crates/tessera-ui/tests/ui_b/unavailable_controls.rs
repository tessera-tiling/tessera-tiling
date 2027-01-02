// SPDX-License-Identifier: GPL-3.0-or-later
//! A control the session cannot back is left out of the page, never shown as a switch that
//! saves and does nothing; a section with nothing that
//! works is left out whole. One rule for every provider: `GeneralPaneModel::control_offered`.

use tessera_ui::SectionId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

fn draft_with(unavailable: &[&str]) -> PreferencesDraft {
    let mut draft = PreferencesDraft::from_model(UiModel::for_locale("en"));
    for id in unavailable {
        draft
            .model
            .preferences
            .general
            .unavailable
            .insert((*id).to_owned(), String::new());
    }
    draft
}

fn ids(draft: &PreferencesDraft, section: SectionId) -> Vec<String> {
    draft
        .section_controls(section)
        .into_iter()
        .map(|control| control.id)
        .collect()
}

#[test]
fn an_unavailable_row_is_left_out_with_no_reason_beside_it() {
    let draft = draft_with(&[ControlId::DisablePadding.id()]);
    let ids = ids(&draft, SectionId::Spacing);
    assert!(
        !ids.iter()
            .any(|id| id.starts_with("spacing.disable-padding"))
    );
    assert!(
        ids.iter().any(|id| id == ControlId::TilingPadding.id()),
        "its neighbour stays"
    );
    assert!(
        !draft
            .model
            .preferences
            .general
            .control_offered(ControlId::DisablePadding.id())
    );
}

#[test]
fn a_section_whose_only_control_is_unavailable_is_left_out_whole() {
    let controls = draft_with(&["spacing.ignore-menu-bar"]).section_controls(SectionId::Spacing);
    assert!(!controls.iter().any(|control| {
        control.id.starts_with("spacing.ignore-menu-bar")
            || control
                .group
                .as_ref()
                .is_some_and(|group| group.id == tessera_i18n::ids::UI_SECTION_SPACING_USABLE_AREA)
    }));
}

#[test]
fn a_row_that_works_is_left_alone() {
    let ids = ids(
        &draft_with(&["spacing.ignore-menu-bar"]),
        SectionId::Spacing,
    );
    assert!(ids.iter().any(|id| id == "spacing.disable-padding"));
}

#[test]
fn the_workspace_assignment_table_is_left_out_when_windows_cannot_change_workspace() {
    let ids = ids(&draft_with(&["workspaces.assignments"]), SectionId::Rules);
    assert!(!ids.iter().any(|id| id == "workspaces.assignments"));
}

#[test]
fn without_workspaces_the_follow_row_and_the_layout_memory_rows_are_left_out() {
    let draft = draft_with(&[
        "workspaces.follow-thrown",
        "workspaces.per-workspace-layouts",
    ]);
    let session = ids(&draft, SectionId::Session);
    assert!(!session.iter().any(|id| id == "workspaces.follow-thrown"));
    let layouts = ids(&draft, SectionId::Layouts);
    assert!(!layouts.iter().any(|id| id.starts_with("workspaces.")));
    assert!(layouts.iter().any(|id| id == "general.restore-layouts"));
}

#[test]
fn every_hidden_control_is_declared_with_a_reason() {
    let mut draft = draft_with(&[ControlId::DisablePadding.id()]);
    let localizer = draft.model.localizer();
    let general = &mut draft.model.preferences.general;
    general
        .unavailable
        .insert("workspaces.follow-thrown".into(), "No workspaces".into());
    general.unavailable.insert(
        "workspaces.per-workspace-layouts".into(),
        "No workspaces".into(),
    );
    let rows = tessera_ui::preferences::hidden_controls(&draft.model.preferences, &localizer);
    // Uma linha por capacidade: as duas áreas com o mesmo motivo; o controle que não é
    // capacidade não tem linha.
    assert_eq!(rows.len(), 1);
    let declared: Vec<&String> = rows.iter().flat_map(|row| &row.ids).collect();
    for id in draft.model.preferences.general.unavailable.keys() {
        assert_eq!(
            declared.contains(&id),
            id != "spacing.disable-padding",
            "{id}"
        );
    }
    assert!(
        rows.iter()
            .all(|row| !row.reason.trim().is_empty() && !row.title.trim().is_empty())
    );
    let merged = rows
        .iter()
        .find(|row| row.reason == "No workspaces")
        .expect("merged row");
    assert_eq!(merged.ids.len(), 2);
}

#[test]
fn only_the_rules_without_effect_are_counted_where_areas_are_missing() {
    let mut draft = draft_with(&[]);
    let row = tessera_ui::preferences::WorkspaceAssignmentRow {
        id: "firefox".into(),
        window_titles: Vec::new(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        ),
        enabled: true,
    };
    let monitor = tessera_ui::preferences::WorkspaceAssignmentRow {
        id: "slack".into(),
        destination: tessera_core::rules::RuleDestination::current_on(
            tessera_core::rules::StableMonitor::new("two", "Two").expect("a monitor"),
        ),
        ..row.clone()
    };
    draft.model.preferences.workspace_assignment_rows = vec![row, monitor];
    assert_eq!(
        tessera_ui::preferences::area_rules_without_effect(&draft.model.preferences),
        0
    );
    draft
        .model
        .preferences
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());
    assert_eq!(
        tessera_ui::preferences::area_rules_without_effect(&draft.model.preferences),
        1
    );
}

/// MCP controls the session cannot back share one line among the hidden controls.
#[test]
fn unavailable_mcp_controls_share_one_hidden_line() {
    let mut draft = draft_with(&[]);
    for id in [ControlId::McpEnabled, ControlId::McpMode] {
        draft
            .model
            .preferences
            .general
            .unavailable
            .insert(id.id().to_owned(), "No bridge".to_owned());
    }
    let localizer = draft.model.localizer();
    let rows = tessera_ui::preferences::hidden_controls(&draft.model.preferences, &localizer);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].reason, "No bridge");
    assert_eq!(rows[0].ids.len(), 2);
    assert!(
        !rows[0].title.contains("application.mcp"),
        "{}",
        rows[0].title
    );
}

/// Every control id (and the two hideable rows without one) is hidden at once: only a capability
/// has a line, and the controls that are not one stay out.
#[test]
fn only_a_capability_has_a_line_among_the_hidden_controls() {
    let ids: Vec<&str> = ControlId::ALL
        .iter()
        .map(|control| control.id())
        .chain(["workspaces.assignments", "rules.click-picker"])
        .collect();
    let mut draft = draft_with(&[]);
    for id in &ids {
        // One reason per id; controls of one capability still share a row.
        draft
            .model
            .preferences
            .general
            .unavailable
            .insert((*id).to_owned(), (*id).to_owned());
    }
    let localizer = draft.model.localizer();
    let rows = tessera_ui::preferences::hidden_controls(&draft.model.preferences, &localizer);
    let declared: Vec<&str> = rows
        .iter()
        .flat_map(|row| &row.ids)
        .map(String::as_str)
        .collect();
    assert_eq!(declared.len(), 10, "{declared:?}");
}
