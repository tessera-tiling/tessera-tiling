// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Layouts page.

use tessera_i18n::Localizer;

use crate::preferences::edit::{ControlId, WORKSPACE_ROW, choice_options};
use crate::preferences::length_unit_message_on;
use crate::preferences::sections::{AdjustmentDestination, main_pane_destination};
use crate::preferences::{
    ArrangementChoice, layout_label, overflow_policy_option_id, workspace_display_name,
};
use crate::toolkit::component::TextRef;

use super::super::{
    ControlGroup, ControlKind, LAYOUTS_WHERE_TITLE, PreferencesDraft, SectionControlDescriptor,
    toggle_row,
};

impl PreferencesDraft {
    /// Where to use: one layout per monitor, offered only with more than one monitor
    /// connected (the matrix lists them all).
    fn monitor_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        if !prefs.per_monitor_switch_offered() {
            return Vec::new();
        }
        vec![SectionControlDescriptor::catalog(
            localizer,
            ControlId::Arrangement.id(),
            ControlKind::Toggle,
            true,
            (
                tessera_i18n::ids::UI_LABEL_INDEPENDENT_PER_OUTPUT,
                tessera_i18n::ids::UI_TOOLTIP_INDEPENDENT_PER_OUTPUT,
            ),
            (prefs.arrangement == ArrangementChoice::IndependentPerOutput).to_string(),
        )]
    }

    /// New windows and adjustments: where a new window goes and how far a
    /// resize shortcut moves the main pane.
    fn new_window_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        vec![
            toggle_row(
                localizer,
                ControlId::NewWindowsToMain.id(),
                (
                    tessera_i18n::ids::UI_LABEL_NEW_WINDOWS_TO_MAIN,
                    tessera_i18n::ids::UI_TOOLTIP_NEW_WINDOWS_TO_MAIN,
                ),
                prefs.general.new_windows_to_main,
            ),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::ResizeInterval.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_WINDOW_RESIZE_INTERVAL,
                    tessera_i18n::ids::UI_TOOLTIP_WINDOW_RESIZE_INTERVAL,
                ),
                prefs.layouts.window_resize_step.to_string(),
            )
            .with_unit(tessera_i18n::ids::UI_UNIT_PERCENT),
        ]
    }

    /// When the windows do not fit: the limits and what happens past them.
    fn capacity_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        vec![
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::MinWidth.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_WIDTH,
                    tessera_i18n::ids::UI_TOOLTIP_WINDOW_MINIMUM_WIDTH,
                ),
                general.window_minimum_width.to_string(),
            )
            .with_unit(length_unit_message_on(general.terms)),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::MinHeight.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_HEIGHT,
                    tessera_i18n::ids::UI_TOOLTIP_WINDOW_MINIMUM_HEIGHT,
                ),
                general.window_minimum_height.to_string(),
            )
            .with_unit(length_unit_message_on(general.terms)),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::MaxCount.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_WINDOW_MAX_COUNT,
                    tessera_i18n::ids::UI_TOOLTIP_WINDOW_MAX_COUNT,
                ),
                general.window_max_count.to_string(),
            )
            .with_unit(tessera_i18n::ids::UI_UNIT_WINDOWS),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::OverflowPolicy.id(),
                ControlKind::Choice,
                true,
                (
                    tessera_i18n::ids::UI_OVERFLOW_POLICY_LABEL,
                    tessera_i18n::ids::UI_OVERFLOW_POLICY_HELP,
                ),
                localizer.text(overflow_policy_option_id(general.overflow_policy).as_str()),
            )
            .with_choices(choice_options(
                ControlId::OverflowPolicy.id(),
                &self.model.preferences,
            )),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::OverflowHudWarning.id(),
                ControlKind::Toggle,
                true,
                (
                    tessera_i18n::ids::UI_OVERFLOW_HUD_WARNING_LABEL,
                    tessera_i18n::ids::UI_OVERFLOW_HUD_WARNING_HELP,
                ),
                general.overflow_hud_warning.to_string(),
            ),
        ]
    }

    /// The layout suggestions: the switch and the widths the two wide layouts keep.
    fn suggestion_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        vec![
            toggle_row(
                localizer,
                ControlId::LayoutSuggestions.id(),
                (
                    tessera_i18n::ids::UI_LAYOUTS_SUGGESTIONS_SWITCH,
                    tessera_i18n::ids::UI_LAYOUTS_SUGGESTIONS_SWITCH_HELP,
                ),
                general.layout_suggestions,
            ),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::CenteredMaxWidth.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LAYOUTS_CENTERED_MAX_WIDTH,
                    tessera_i18n::ids::UI_LAYOUTS_CENTERED_MAX_WIDTH_HELP,
                ),
                general.centered_max_width_percent.to_string(),
            )
            .with_unit(tessera_i18n::ids::UI_UNIT_PERCENT),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::AdaptiveMinColumn.id(),
                ControlKind::Slider,
                true,
                (
                    tessera_i18n::ids::UI_LAYOUTS_ADAPTIVE_MIN_COLUMN,
                    tessera_i18n::ids::UI_LAYOUTS_ADAPTIVE_MIN_COLUMN_HELP,
                ),
                general.adaptive_column_min_width_mm.to_string(),
            )
            .with_unit(tessera_i18n::ids::UI_UNIT_MILLIMETERS),
        ]
    }

    fn tiling_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        vec![
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::TilingLayout.id(),
                ControlKind::Choice,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_INITIAL_LAYOUT,
                    tessera_i18n::ids::UI_TOOLTIP_INITIAL_LAYOUT,
                ),
                layout_label(prefs.selected_layout, localizer),
            )
            .with_choices(choice_options(ControlId::TilingLayout.id(), prefs)),
        ]
    }

    /// Layout memory: the switch and one layout per workspace.
    fn memory_controls(
        &self,
        localizer: &Localizer,
    ) -> (SectionControlDescriptor, Vec<SectionControlDescriptor>) {
        let prefs = &self.model.preferences;
        // One layout per workspace needs workspaces to tell apart.
        let per_workspace = prefs
            .general
            .control_offered(ControlId::PerWorkspaceLayouts.id());
        let switch = SectionControlDescriptor::catalog(
            localizer,
            ControlId::PerWorkspaceLayouts.id(),
            ControlKind::Toggle,
            true,
            (
                tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS,
                tessera_i18n::ids::UI_HELP_WORKSPACE_LAYOUTS,
            ),
            prefs.per_workspace_layouts.to_string(),
        );
        let rows = prefs
            .workspace_layout_rows
            .iter()
            .filter(|_| per_workspace)
            .map(|row| SectionControlDescriptor {
                id: format!("{WORKSPACE_ROW}{}", row.workspace),
                kind: ControlKind::Choice,
                enabled: prefs.per_workspace_layouts,
                disabled_reason: (!prefs.per_workspace_layouts)
                    .then(|| TextRef::new(tessera_i18n::ids::UI_DISABLED_PER_WORKSPACE_LAYOUTS)),
                // The title is the workspace's own name, not a catalog entry.
                label_id: None,
                label: workspace_display_name(
                    localizer,
                    row.workspace,
                    (!row.name.is_empty()).then_some(row.name.as_str()),
                ),
                description_id: Some(tessera_i18n::ids::UI_HELP_WORKSPACE_LAYOUTS),
                description_args: Vec::new(),
                description: localizer.text("ui-help-workspace-layouts"),
                value: layout_label(row.layout, localizer),
                group: None,
                diagram: None,
                unit_message: None,
                options: Vec::new(),
                choices: Vec::new(),
                chosen: None,
            })
            .map(|control| {
                let choices = choice_options(&control.id, prefs);
                control.with_choices(choices)
            })
            .collect();
        (switch, rows)
    }

    /// The Layouts page as the toolkit tab builds it: the initial choice and the
    /// memory, new windows and adjustments, and the limits.
    pub(in crate::view_model) fn layouts_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let group = |id: tessera_i18n::Message| ControlGroup {
            id,
            title: id.text(localizer),
        };
        let prefs = &self.model.preferences;
        // There is no group for the main pane (the layout card holds it) and no
        // scope or monitor row: "Where to use" covers every connected monitor.
        let main_note = match main_pane_destination(prefs) {
            AdjustmentDestination::SessionOnly => {
                tessera_i18n::ids::UI_SECTION_LAYOUTS_SESSION_HINT
            }
            saved => saved.hint_id(),
        };
        let mut controls = vec![
            SectionControlDescriptor::plain(
                localizer,
                ControlId::MainPaneCount.id(),
                ControlKind::Slider,
                true,
                tessera_i18n::ids::UI_LABEL_MAIN_PANE_COUNT,
                prefs.main_pane_count.to_string(),
            ),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::MainPaneRatio.id(),
                ControlKind::Slider,
                true,
                (tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO, main_note),
                prefs.main_pane_ratio_percent.to_string(),
            ),
        ];
        let initial = [
            self.tiling_controls(localizer),
            vec![toggle_row(
                localizer,
                ControlId::RestoreLayouts.id(),
                (
                    tessera_i18n::ids::UI_LABEL_RESTORE_LAYOUTS_ON_LAUNCH,
                    tessera_i18n::ids::UI_TOOLTIP_RESTORE_LAYOUTS_ON_LAUNCH,
                ),
                prefs.general.restore_layouts_on_launch,
            )],
            self.suggestion_controls(localizer),
        ]
        .concat();
        // The memory switch sits right before the per-monitor one; the area rows follow both.
        let (memory_switch, memory_rows) = self.memory_controls(localizer);
        let where_to_use = [
            vec![memory_switch],
            self.monitor_controls(localizer),
            memory_rows,
        ]
        .concat();
        controls.extend(
            [
                (group(LAYOUTS_WHERE_TITLE), where_to_use),
                (
                    group(tessera_i18n::ids::UI_SECTION_LAYOUTS_INITIAL),
                    initial,
                ),
                (
                    group(tessera_i18n::ids::UI_SECTION_LAYOUTS_NEW_WINDOWS),
                    self.new_window_controls(localizer),
                ),
                (
                    group(tessera_i18n::ids::UI_SECTION_LAYOUTS_CAPACITY),
                    self.capacity_controls(localizer),
                ),
            ]
            .into_iter()
            .flat_map(|(group, controls)| {
                controls
                    .into_iter()
                    .map(move |control| control.in_group(&group))
            }),
        );
        controls
    }
}
