// SPDX-License-Identifier: GPL-3.0-or-later
//! Restart proof for the workspace controls of the Layouts tab: what the
//! controls emit is applied by `apply_change`, written to the YAML on disk and
//! rehydrated by `preferences_model` in a fresh session over that file.

use tessera_app::wiring::preferences_model;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::PreferencesChange;

use crate::workspace_layouts::common::*;

#[test]
fn workspace_assignment_rows_are_written_to_disk_and_rehydrate_after_restart() {
    let mut fx = fixture("");
    let rows = vec![
        assignment_row("Browser", &["Invoice .*", "Inbox"], 2),
        assignment_row("Terminal", &[], 1),
    ];
    // An empty id is dropped by the handler, never persisted.
    let mut submitted = rows.clone();
    submitted.push(assignment_row("   ", &["ignored"], 0));
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(submitted),
    )
    .unwrap();

    let yaml = std::fs::read_to_string(&fx.config).unwrap();
    assert!(yaml.contains("Browser"), "{yaml}");
    assert!(yaml.contains("Invoice .*"), "{yaml}");
    assert!(yaml.contains("Terminal"), "{yaml}");
    assert!(!yaml.contains("ignored"), "{yaml}");

    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        preferences_model(&restarted).workspace_assignment_rows,
        rows
    );
}

#[test]
fn removing_every_assignment_row_survives_a_restart() {
    let mut fx = fixture("");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(vec![assignment_row("Browser", &[], 1)]),
    )
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(vec![]),
    )
    .unwrap();
    let restarted = reopen(&fx.config, &fx.shared);
    assert!(
        preferences_model(&restarted)
            .workspace_assignment_rows
            .is_empty()
    );
}

#[test]
fn per_workspace_layout_choice_is_persisted_applied_and_rehydrated_after_restart() {
    let mut fx = fixture("");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(true),
    )
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Wide,
        },
    )
    .unwrap();

    let model = preferences_model(&fx.session);
    assert!(model.per_workspace_layouts);
    assert_eq!(model.workspace_layout_rows[1].layout, LayoutId::Wide);

    // The reducer keeps the choice for the workspace it was made for.
    assert_eq!(
        fx.session
            .state()
            .workspace_layout(tessera_core::WorkspaceId::new(1))
            .expect("the reducer remembers the workspace")
            .shared
            .layout,
        LayoutId::Wide,
    );

    let (loaded, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(loaded.workspace_layouts().get(&1), Some(&LayoutId::Wide));

    let restarted = reopen(&fx.config, &fx.shared);
    let after = preferences_model(&restarted);
    assert!(after.per_workspace_layouts);
    assert_eq!(after.workspace_layout_rows[1].layout, LayoutId::Wide);
}

#[test]
fn disabling_per_workspace_layouts_survives_a_restart() {
    let mut fx = fixture("");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(true),
    )
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(false),
    )
    .unwrap();
    let restarted = reopen(&fx.config, &fx.shared);
    assert!(!preferences_model(&restarted).per_workspace_layouts);
}

#[test]
fn the_workspace_rows_carry_the_window_manager_names_with_a_localized_fallback() {
    // The window manager names the first workspace, leaves the second blank
    // and does not name the third at all.
    let mut inventory = snapshot();
    inventory.workspace_names = vec!["Web".into(), "  ".into()];
    let fx = fixture_with("", Some(inventory));

    let names = preferences_model(&fx.session)
        .workspace_layout_rows
        .into_iter()
        .map(|row| row.name)
        .collect::<Vec<_>>();
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        names,
        vec![
            "Web".to_owned(),
            tessera_i18n::workspace_name(&localizer, 2),
            tessera_i18n::workspace_name(&localizer, 3),
        ]
    );
}

/// The adapter leaves a name the window manager did not give empty, and the
/// controller words it in the language in force: with `LANG=en` and
/// `language: pt-BR`, the Portuguese fallback, not the English one.
#[test]
fn a_missing_workspace_name_follows_the_chosen_language_not_the_environment() {
    let mut inventory = snapshot();
    inventory.workspace_names = vec!["Web".into(), String::new(), String::new()];
    let mut fx = fixture_with("language: pt-BR\n", Some(inventory));
    // What the startup does: `language` outranks `LANG`.
    let locale = tessera_i18n::requested_locale_from(tessera_i18n::LocaleSources {
        tessera_lang: None,
        language: fx.session.config().language().locale(),
        system: &["en_US.UTF-8".into()],
    });
    fx.session
        .handle(Input::Language(locale.into()))
        .result
        .unwrap();
    assert_eq!(fx.session.localizer().locale(), "pt-BR");

    let names = preferences_model(&fx.session)
        .workspace_layout_rows
        .into_iter()
        .map(|row| row.name)
        .collect::<Vec<_>>();
    let portuguese = tessera_i18n::Localizer::with_locale("pt-BR");
    let english = tessera_i18n::Localizer::with_locale("en");
    assert_ne!(
        tessera_i18n::workspace_name(&portuguese, 2),
        tessera_i18n::workspace_name(&english, 2),
        "the two catalogs word the fallback differently"
    );
    assert_eq!(
        names,
        vec![
            "Web".to_owned(),
            tessera_i18n::workspace_name(&portuguese, 2),
            tessera_i18n::workspace_name(&portuguese, 3),
        ]
    );
}

/// KWin and GNOME report no names at all (an empty list, not blank entries): every row takes
/// the fallback in the language in force.
#[test]
fn an_adapter_that_names_no_workspace_gets_the_localized_labels() {
    let mut inventory = snapshot();
    inventory.workspace_names = Vec::new();
    let mut fx = fixture_with("", Some(inventory));
    fx.session
        .handle(Input::Language("pt-BR".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.localizer().locale(), "pt-BR");

    let names = preferences_model(&fx.session)
        .workspace_layout_rows
        .into_iter()
        .map(|row| row.name)
        .collect::<Vec<_>>();
    let portuguese = tessera_i18n::Localizer::with_locale("pt-BR");
    assert_eq!(
        names,
        (1..=3)
            .map(|n| tessera_i18n::workspace_name(&portuguese, n))
            .collect::<Vec<_>>()
    );
}
