// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-state model setups the capture table shares, and the entries built from them.

use super::*;

pub(super) const IGNORED_ADJUSTMENTS: State = with(
    about_problems,
    sheet(
        "ui-problem-file",
        on(
            "sobre-ajustes-ignorados",
            SectionId::About,
            Mode::Reject,
            &[press("ui-problem-file"), Step::Wait(1000)],
        ),
    ),
);

pub(super) const REMOVE_INTEGRATION: State = with(
    integration_outdated,
    sheet(
        "ui-integration-script-question-remove",
        on(
            "sobre-remover-integracao",
            SectionId::About,
            Mode::Reject,
            &[press("ui-integration-action-remove"), Step::Wait(1000)],
        ),
    ),
);

/// Every shortcut has other keys than the default, with the longest names.
pub(super) fn own_shortcuts(model: &mut PreferencesModel) {
    use crate::preferences::ShortcutsPaneModel;
    use tessera_settings::shortcuts::{Bindings, CommandBinding, KeyBinding};
    let mut own = Bindings {
        mod3: Some(
            tessera_i18n::BASE_KEYS
                .map(|(name, _)| name.to_owned())
                .into(),
        ),
        ..Bindings::default()
    };
    for command in own.commands.values_mut() {
        *command = CommandBinding::Key(KeyBinding {
            modifier: "mod3".to_owned(),
            key: "backspace".to_owned(),
        });
    }
    let session = std::mem::replace(
        &mut model.shortcuts,
        ShortcutsPaneModel::from_bindings(&own),
    );
    model.shortcuts.registration = session.registration;
    model.shortcuts.primary = session.primary;
    model.bindings = Some(own);
}

pub(super) fn new_version_available(model: &mut PreferencesModel) {
    model.general.updates.checked = true;
    model.general.updates.available = Some("1.1".into());
}

pub(super) fn contact_lost(model: &mut PreferencesModel) {
    model.stopped = true;
}

pub(super) fn integration_outdated(model: &mut PreferencesModel) {
    model.debug.backend = Some(crate::preferences::BackendFacts::default());
    integration(model, crate::IntegrationState::Outdated);
}

pub(super) fn integration_disabled(model: &mut PreferencesModel) {
    model.debug.backend = Some(crate::preferences::BackendFacts::default());
    integration(model, crate::IntegrationState::Installed);
}

pub(super) fn layouts_full(model: &mut PreferencesModel) {
    capacity_limits(model);
    model.general.window_max_count = 1;
}

pub(super) fn no_rules(model: &mut PreferencesModel) {
    model.floating.applications.clear();
    model.floating.selected_app_index = None;
    model.floating.window_titles.clear();
    model.workspace_assignment_rows.clear();
}

pub(super) fn own_margins(model: &mut PreferencesModel) {
    model.general.window_margin_size = 18;
    model.general.screen_padding = Margins {
        top: 16,
        right: 16,
        bottom: 16,
        left: 16,
    };
}

pub(super) fn about_problems(model: &mut PreferencesModel) {
    model.debug.file_warnings = ["1  not-a-setting", "3  padding"]
        .map(|row| crate::preferences::FileWarning {
            row: row.to_owned(),
            ..Default::default()
        })
        .into();
    model.debug.last_write_failure = Some("disk full".to_owned());
    model.debug.first_arrangement_failure = Some("timeout".to_owned());
    shortcut_conflict(model);
}

pub(super) fn about_sizes_unsaved(model: &mut PreferencesModel) {
    model.debug.last_write_failure = Some("disk full".to_owned());
    model.debug.window_sizes_unsaved = true;
}
