// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Rules page.

use tessera_i18n::Localizer;
use tessera_i18n::Message;

use crate::preferences::edit::ControlId;
use crate::preferences::length_unit_message_on;
use crate::preferences::{
    RuleEffect, RuleRow, RuleSource, rule_condition_label, rule_effect_label, rule_switch_label,
};
use crate::toolkit::component::{TextArg, TextRef};

use super::super::{
    ControlGroup, ControlKind, ControlOption, PreferencesDraft, SectionControlDescriptor,
};

impl PreferencesDraft {
    /// The rules page: the area rules (only while the session can open a window on an
    /// area), the exceptions to the default, and the default for every other window. Each
    /// list is a read-only table followed by one switch per rule; the switch of a rule is a
    /// control of its own, which the native providers draw like any other toggle.
    pub(in crate::view_model) fn rules_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        let rules = prefs.rules();
        let is_blacklist = prefs.floating.is_blacklist;
        let (areas, exceptions): (Vec<_>, Vec<_>) = rules
            .rows
            .iter()
            .partition(|row| matches!(row.source, RuleSource::Assignment { .. }));
        let table = |id: &str, rows: &[&RuleRow], label: (Message, Message)| {
            let value = rows
                .iter()
                .map(|row| {
                    let mut text = format!(
                        "{}: {}, {}",
                        row.app,
                        rule_condition_label(localizer, &row.condition),
                        rule_effect_label(
                            localizer,
                            row.effect.clone(),
                            is_blacklist,
                            |workspace| { prefs.workspace_name(localizer, workspace) }
                        )
                    );
                    if !row.enabled {
                        text.push_str(&format!(" ({})", localizer.text("ui-rules-card-disabled")));
                    }
                    text
                })
                .collect::<Vec<_>>()
                .join("; ");
            SectionControlDescriptor::catalog(localizer, id, ControlKind::Table, true, label, value)
        };
        let switches = |rows: &[&RuleRow]| {
            let mut seen = Vec::new();
            let mut controls = Vec::new();
            for row in rows {
                if seen.contains(&row.source) {
                    continue;
                }
                seen.push(row.source);
                controls.push(SectionControlDescriptor {
                    id: row.source.enabled_control_id(),
                    kind: ControlKind::Toggle,
                    enabled: true,
                    disabled_reason: None,
                    label_id: None,
                    label: rule_switch_label(localizer, row),
                    description_id: Some(tessera_i18n::ids::UI_RULE_ENABLED),
                    description_args: Vec::new(),
                    description: localizer.text("ui-rule-enabled"),
                    value: row.enabled.to_string(),
                    group: None,
                    diagram: None,
                    unit_message: None,
                    options: Vec::new(),
                    choices: Vec::new(),
                    chosen: None,
                });
            }
            controls
        };
        let group = |id: tessera_i18n::Message| ControlGroup {
            id,
            title: id.text(localizer),
        };
        let mut controls = Vec::new();
        if prefs.general.workspace_assignments_unsupported.is_none() {
            let area = group(tessera_i18n::ids::UI_RULES_AREA_TITLE);
            controls.push(
                table(
                    "rules.areas",
                    &areas,
                    (
                        tessera_i18n::ids::UI_RULES_AREA_TITLE,
                        tessera_i18n::ids::UI_RULES_AREA_HINT,
                    ),
                )
                .in_group(&area),
            );
            controls.extend(switches(&areas).into_iter().map(|c| c.in_group(&area)));
        }
        let exception = group(tessera_i18n::ids::UI_RULES_EXCEPTIONS_TITLE);
        controls.push(
            table(
                "rules.list",
                &exceptions,
                (
                    tessera_i18n::ids::UI_LABEL_RULES_LIST,
                    tessera_i18n::ids::UI_RULES_EXCEPTIONS_HINT,
                ),
            )
            .in_group(&exception),
        );
        controls.extend(
            switches(&exceptions)
                .into_iter()
                .map(|c| c.in_group(&exception)),
        );
        let others = group(tessera_i18n::ids::UI_RULES_OTHERS_TITLE);
        let mode = if is_blacklist {
            "ui-rules-mode-tile-unlisted"
        } else {
            "ui-rules-mode-float-unlisted"
        };
        controls.push(
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::RuleSmallWindows.id(),
                ControlKind::Toggle,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS,
                    tessera_i18n::ids::UI_TOOLTIP_FLOAT_SMALL_WINDOWS,
                ),
                prefs.floating.float_small_windows.to_string(),
            )
            .in_group(&others),
        );
        controls.push(
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::RuleSmallThreshold.id(),
                ControlKind::TextEntry,
                prefs.floating.float_small_windows,
                (
                    tessera_i18n::ids::UI_LABEL_SMALL_WINDOW_THRESHOLD,
                    tessera_i18n::ids::UI_TOOLTIP_SMALL_WINDOW_THRESHOLD,
                ),
                prefs.floating.small_window_threshold.to_string(),
            )
            .with_unit(length_unit_message_on(prefs.general.terms))
            .with_disabled_reason(
                (!prefs.floating.float_small_windows)
                    .then(|| TextRef::new(tessera_i18n::ids::UI_DISABLED_SMALL_WINDOW_THRESHOLD)),
            )
            .in_group(&others),
        );
        // What the choice does to the exceptions; there is nothing to say without any.
        let flips = (!exceptions.is_empty()).then(|| {
            let effect =
                rule_effect_label(localizer, RuleEffect::Float, is_blacklist, |workspace| {
                    prefs.workspace_name(localizer, workspace)
                });
            TextRef::new(tessera_i18n::ids::UI_RULES_DEFAULT_FLIPS)
                .arg(
                    "count",
                    TextArg::Count(i64::try_from(exceptions.len()).unwrap_or(i64::MAX)),
                )
                .arg("effect", TextArg::Data(effect))
        });
        controls.push(
            SectionControlDescriptor {
                description_id: flips
                    .is_some()
                    .then_some(tessera_i18n::ids::UI_RULES_DEFAULT_FLIPS),
                description: flips
                    .as_ref()
                    .map_or_else(String::new, |flips| flips.resolve(localizer)),
                description_args: flips.map(|flips| flips.args).unwrap_or_default(),
                ..SectionControlDescriptor::plain(
                    localizer,
                    ControlId::RuleBlacklist.id(),
                    ControlKind::Radio,
                    true,
                    tessera_i18n::ids::UI_LABEL_FLOATING_IS_BLACKLIST,
                    localizer.text(mode),
                )
            }
            .with_options(
                [
                    (
                        tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED,
                        tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED_HINT,
                    ),
                    (
                        tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED,
                        tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED_HINT,
                    ),
                ]
                .map(|ids| ControlOption::explained(localizer, ids))
                .to_vec(),
            )
            .in_group(&others),
        );
        controls
    }
}
