// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows and Layouts sections of the preferences model: what an edit does to
//! the model and the file, and how a refused edit is reported in `en` and
//! `pt-BR` without losing what was already valid.
//!
//! Headless: the session talks to the fake backend of `common`, never to GTK.

#[allow(unused_imports)]
use crate::common;

use std::path::PathBuf;
use std::sync::Arc;

use common::{Factory, Shared, apply_change, assignment_row, block_saves, reopen};
use tessera_app::wiring::{App, preferences_model};
use tessera_app::{AppError, message_ids};
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::{RuleFields, layout_label, parse_rule_list};

const SEED: &str = "layouts:\n  - tall\n  - wide\nfloating:\n  - Calculator\n";

struct Fx {
    session: App,
    config: PathBuf,
    shared: Arc<Shared>,
    _dir: tempfile::TempDir,
}

/// A session over `yaml` in `locale`, on the fake backend.
fn open(locale: &str, yaml: &str) -> Fx {
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; one tiny leaked fake per test.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let fixture = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        yaml,
        None,
        shared,
        factory,
        locale,
    );
    Fx {
        session: fixture.session,
        config: fixture.config,
        shared: fixture.shared,
        _dir: fixture._dir,
    }
}

fn rules(float_rules: &str, small_window_threshold: u32) -> RuleFields {
    RuleFields {
        float_rules: float_rules.into(),
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: Some(small_window_threshold),
    }
}

fn floating_ids(session: &App) -> Vec<String> {
    preferences_model(session)
        .floating
        .applications
        .iter()
        .map(|bundle| bundle.bundle_id.clone())
        .collect()
}

fn disk(config: &std::path::Path) -> tessera_config::AppConfig {
    tessera_config::load_config(config).unwrap().0
}

/// The refusal as the preferences window shows it: the localized prefix first.
fn assert_localized(error: &AppError, id: tessera_i18n::Message) {
    assert_eq!(error.message_id(), id);
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let text = error.render(&localizer);
        assert!(text.starts_with(&localizer.text(id)), "{locale}: {text}");
    }
}

#[test]
fn windows_rule_edits_update_the_model_and_persist() {
    let mut fx = open("en", SEED);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetRules(rules("Calculator, Gimp", 300)),
    )
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetFloatingIsBlacklist(true),
    )
    .unwrap();
    let assignments = vec![
        assignment_row("Browser", &["Invoice .*"], 2),
        assignment_row("Terminal", &[], 1),
    ];
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(assignments.clone()),
    )
    .unwrap();

    let model = preferences_model(&fx.session);
    assert_eq!(floating_ids(&fx.session), ["Calculator", "Gimp"]);
    assert!(model.floating.is_blacklist);
    assert!(model.floating.float_small_windows);
    assert_eq!(model.floating.small_window_threshold, 300);
    assert_eq!(model.workspace_assignment_rows, assignments);

    let saved = disk(&fx.config);
    let saved_ids: Vec<_> = saved
        .floating
        .iter()
        .map(|b| b.bundle_id.as_str())
        .collect();
    assert_eq!(saved_ids, ["Calculator", "Gimp"]);
    assert!(saved.floating_is_blacklist);
    assert_eq!(saved.small_window_size, 300);

    let restarted = reopen(&fx.config, &fx.shared);
    let reloaded = preferences_model(&restarted);
    assert_eq!(floating_ids(&restarted), ["Calculator", "Gimp"]);
    assert_eq!(reloaded.workspace_assignment_rows, assignments);
}

#[test]
fn layout_cycle_and_default_edits_update_the_model_and_persist() {
    for locale in shipped_locales() {
        let mut fx = open(locale, "layouts:\n  - tall\n  - wide\n  - column\n");

        apply_change(
            &mut fx.session,
            PreferencesChange::SetLayoutCycle(vec![LayoutId::Wide, LayoutId::Column]),
        )
        .unwrap();
        let announcement = apply_change(
            &mut fx.session,
            PreferencesChange::SelectLayout(LayoutId::Wide),
        )
        .unwrap();

        let model = preferences_model(&fx.session);
        assert_eq!(
            model.layouts.active_cycle,
            [LayoutId::Wide, LayoutId::Column]
        );
        assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
        assert_eq!(model.selected_layout, LayoutId::Wide);
        assert!(
            announcement.is_some(),
            "{locale}: the default layout is announced"
        );
        assert_eq!(disk(&fx.config).layouts, [LayoutId::Wide, LayoutId::Column]);

        // The cycle shortcut walks the saved cycle, not the one before the edit.
        apply_change(
            &mut fx.session,
            PreferencesChange::CycleLayout { forward: true },
        )
        .unwrap();
        assert_eq!(
            fx.session.state().effective(None).layout(),
            LayoutId::Column,
            "{locale}"
        );

        let restarted = reopen(&fx.config, &fx.shared);
        // The layout in use is saved apart from the cycle: Column became active
        // on the cycle shortcut, and the cycle keeps its order.
        assert_eq!(
            preferences_model(&restarted).layouts.active_cycle,
            [LayoutId::Wide, LayoutId::Column]
        );
        assert_eq!(
            restarted.state().effective(None).layout(),
            LayoutId::Column,
            "{locale}"
        );
    }
    let en = layout_label(LayoutId::Tall, &Localizer::with_locale("en"));
    let pt = layout_label(LayoutId::Tall, &Localizer::with_locale("pt-BR"));
    assert_ne!(en, pt);
}

#[test]
fn an_empty_window_rule_is_refused_in_both_locales_and_keeps_the_valid_rules() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut fx = open(locale, SEED);
        let before = fx.session.config().clone();
        let text_before = std::fs::read_to_string(&fx.config).unwrap();

        // The field the window validates: an empty entry carries the catalog
        // message of the locale.
        for field in ["Calculator,,Gimp", "Calculator, ", ",", " , Gimp"] {
            assert_eq!(
                parse_rule_list(field).map_err(|error| error.text(&localizer)),
                Err(localizer.text("error-ui-window-rule-invalid")),
                "{locale}: {field:?}"
            );
        }

        // The session refuses the same submissions, and the refusal is
        // localized, whether the selector is empty or sits in a list that
        // the configuration has no field for.
        for submitted in [
            rules("Calculator,,Gimp", 0),
            rules(",", 0),
            RuleFields {
                include_rules: "Gimp".into(),
                ..rules("Calculator", 0)
            },
        ] {
            let error = apply_change(&mut fx.session, PreferencesChange::SetRules(submitted))
                .expect_err("the submission must be refused");
            assert_localized(&error, message_ids::PREFERENCES_CHANGE);
            assert_eq!(fx.session.config(), &before, "{locale}: model kept");
            assert_eq!(
                std::fs::read_to_string(&fx.config).unwrap(),
                text_before,
                "{locale}: file untouched"
            );
        }
        assert_eq!(floating_ids(&fx.session), ["Calculator"]);

        // A valid edit still goes through afterwards.
        apply_change(
            &mut fx.session,
            PreferencesChange::SetRules(rules("Calculator, Gimp", 0)),
        )
        .unwrap();
        assert_eq!(floating_ids(&fx.session), ["Calculator", "Gimp"]);
    }
}

#[test]
fn an_empty_window_identity_selector_is_dropped_and_the_valid_rows_are_kept() {
    for locale in shipped_locales() {
        let mut fx = open(locale, SEED);
        let valid = assignment_row("Browser", &["Inbox"], 1);
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceAssignments(vec![valid.clone()]),
        )
        .unwrap();

        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceAssignments(vec![
                valid.clone(),
                assignment_row("  ", &["ignored"], 0),
            ]),
        )
        .unwrap();

        assert_eq!(
            preferences_model(&fx.session)
                .workspace_assignment_rows
                .as_slice(),
            std::slice::from_ref(&valid)
        );
        let text = std::fs::read_to_string(&fx.config).unwrap();
        assert!(
            text.contains("Browser") && !text.contains("ignored"),
            "{locale}: {text}"
        );
    }
}

#[test]
fn a_failed_save_of_the_windows_rules_is_localized_and_rolls_the_rules_back() {
    for locale in shipped_locales() {
        let mut fx = open(locale, SEED);
        let before = fx.session.config().clone();
        block_saves(&fx.config);

        let error = apply_change(
            &mut fx.session,
            PreferencesChange::SetRules(rules("Calculator, Gimp", 300)),
        )
        .expect_err("the save must fail");

        assert_localized(&error, message_ids::CONFIG_SAVE);
        assert_eq!(fx.session.config(), &before, "{locale}: edit rolled back");
        assert_eq!(floating_ids(&fx.session), ["Calculator"]);
    }
}

#[test]
fn a_failed_save_of_the_layout_cycle_is_localized_and_keeps_the_saved_cycle() {
    for locale in shipped_locales() {
        let mut fx = open(locale, SEED);
        block_saves(&fx.config);

        let error = apply_change(
            &mut fx.session,
            PreferencesChange::SetLayoutCycle(vec![LayoutId::Column]),
        )
        .expect_err("the save must fail");

        assert_localized(&error, message_ids::CONFIG_SAVE);
        assert_eq!(
            preferences_model(&fx.session).layouts.active_cycle,
            [LayoutId::Tall, LayoutId::Wide],
            "{locale}: the cycle the user saved stays"
        );
    }
}

#[test]
fn disabling_every_layout_falls_back_to_the_default_cycle_instead_of_stranding_the_shortcut() {
    for locale in shipped_locales() {
        let mut fx = open(locale, SEED);

        apply_change(
            &mut fx.session,
            PreferencesChange::SetLayoutCycle(Vec::new()),
        )
        .unwrap();

        // The core walks the default cycle, as at startup, so the shortcut
        // still lands on a layout.
        apply_change(
            &mut fx.session,
            PreferencesChange::CycleLayout { forward: true },
        )
        .unwrap();
        let defaults = tessera_config::AppConfig::default().layouts;
        assert!(
            defaults.contains(&fx.session.state().effective(None).layout()),
            "{locale}"
        );
    }
}
