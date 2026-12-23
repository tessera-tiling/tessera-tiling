// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcuts section parity: rebinding, persistence and localized refusal.
//!
//! The neutral model's `SectionId::Shortcuts` section offers one editable
//! accelerator per `ShortcutAction`; each edit is a
//! `PreferencesChange::SetShortcut`. These tests pin, through the session's
//! single preferences entry point:
//!
//! - an accepted rebinding updates the preferences model, re-grabs the keys
//!   with the backend and leaves a configuration file that reloads without
//!   diagnostics and keeps what the user wrote beside the bindings,
//! - a refused rebinding (a malformed accelerator, or a chord no modifier group
//!   can carry without rewriting other bindings) fails with a localized,
//!   distinct `en`/`pt-BR` message and changes neither the model, nor the live
//!   bindings, nor the file,
//! - a chord already bound to another action is refused by the
//!   preferences path with a localized error before saving.

#[allow(unused_imports)]
use crate::commands_and_focus::common;

use common::{CONFIG, Fixture, Input, Silent, apply_change, fixture, start_shortcuts};
use tessera_app::message_ids;
use tessera_app::wiring::preferences_model;
use tessera_backend::{KeyBinding, ShortcutAction};
use tessera_config::load_config;
use tessera_i18n::Localizer;
use tessera_settings::shortcuts::CommandBinding;
use tessera_ui::preferences::{
    PreferencesChange, PreferencesModel, ShortcutAction as UiShortcutAction, ShortcutRow,
};

const WITH_EXTENSION: &str = "layouts:\n  - tall\n  - wide\nfuture-setting: keep-me\n";

/// Every modifier group that could hold a new chord is taken by another
/// command, so `<Super><Alt>x` has nowhere to go.
const NO_FREE_GROUP: &str = "layouts:\n  - tall\n  - wide\n\
     mod3:\n  - command\n\
     mod4:\n  - control\n  - command\n\
     focus-screen-1: {mod: mod3, key: a}\n\
     focus-screen-2: {mod: mod4, key: b}\n";

fn rows(fx: &Fixture) -> Vec<ShortcutRow> {
    preferences_model(&fx.session).shortcuts.rows
}

fn accelerator(rows: &[ShortcutRow], action: UiShortcutAction) -> &str {
    &rows
        .iter()
        .find(|row| row.action == action)
        .expect("every action has a row")
        .accelerator
}

fn registrations(fx: &Fixture) -> Vec<Vec<KeyBinding>> {
    fx.shared.shortcut_registrations.lock().unwrap().clone()
}

fn live(fx: &Fixture) -> Vec<KeyBinding> {
    registrations(fx).pop().expect("the backend grabbed keys")
}

fn without(bindings: &[KeyBinding], action: ShortcutAction) -> Vec<KeyBinding> {
    bindings
        .iter()
        .filter(|binding| binding.action != action)
        .cloned()
        .collect()
}

fn set(action: UiShortcutAction, accelerator: &str) -> PreferencesChange {
    PreferencesChange::SetShortcut {
        shortcut: action,
        accelerator: accelerator.into(),
    }
}

#[test]
fn the_neutral_model_has_a_shortcuts_section_with_one_row_per_action() {
    let fx = fixture(CONFIG);
    let actions: Vec<_> = rows(&fx).iter().map(|row| row.action).collect();
    assert_eq!(actions, UiShortcutAction::ALL);
}

#[test]
fn rebinding_updates_the_model_regrabs_the_keys_and_persists_cleanly() {
    let mut fx = fixture(WITH_EXTENSION);
    start_shortcuts(&mut fx.session).unwrap();
    let rows_before = rows(&fx);
    let registrations_before = registrations(&fx).len();
    let live_before = live(&fx);
    let old = accelerator(&rows_before, UiShortcutAction::CycleLayoutForward).to_owned();
    assert_ne!(old, "<Control><Shift>q");

    apply_change(
        &mut fx.session,
        set(UiShortcutAction::CycleLayoutForward, "<Control><Shift>q"),
    )
    .unwrap();

    // The model shows the new accelerator and moved nothing else.
    let rows_after = rows(&fx);
    assert_eq!(
        accelerator(&rows_after, UiShortcutAction::CycleLayoutForward),
        "<Control><Shift>q"
    );
    let others = |rows: &[ShortcutRow]| -> Vec<ShortcutRow> {
        rows.iter()
            .filter(|row| row.action != UiShortcutAction::CycleLayoutForward)
            .cloned()
            .collect()
    };
    assert_eq!(others(&rows_after), others(&rows_before));

    // The backend was asked to grab again: once, with the new chord only.
    assert_eq!(registrations(&fx).len(), registrations_before + 1);
    let live_after = live(&fx);
    let rebound: Vec<_> = live_after
        .iter()
        .filter(|binding| binding.action == ShortcutAction::CycleLayoutForward)
        .collect();
    assert_eq!(rebound.len(), 1);
    assert_eq!(rebound[0].chord.key, "q");
    assert!(rebound[0].chord.modifiers.control && rebound[0].chord.modifiers.shift);
    assert!(!rebound[0].chord.modifiers.alt);
    assert_eq!(
        without(&live_after, ShortcutAction::CycleLayoutForward),
        without(&live_before, ShortcutAction::CycleLayoutForward)
    );

    // The file reloads successfully, keeps the extension and the other
    // bindings, and a relaunch reflects the same section.
    let (reloaded, diagnostics) = load_config(&fx.config).unwrap();
    // The unrecognized top-level key produces a diagnostic (as expected for unknown extensions),
    // but does not fail load or discard the key.
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() == Some("future-setting")),
        "{diagnostics:?}"
    );
    let saved = std::fs::read_to_string(&fx.config).unwrap();
    assert!(saved.contains("future-setting: keep-me"), "{saved}");
    match &reloaded.bindings().unwrap().commands["cycle-layout"] {
        CommandBinding::Key(binding) => assert_eq!(binding.key, "q"),
        CommandBinding::Disabled => panic!("the rebound shortcut must stay enabled"),
    }
    let relaunched = PreferencesModel::from_config(&reloaded, fx.session.localizer());
    assert_eq!(relaunched.shortcuts.rows, rows_after);
}

#[test]
fn refused_rebindings_speak_both_locales_and_change_nothing() {
    let mut fx = fixture(NO_FREE_GROUP);
    start_shortcuts(&mut fx.session).unwrap();

    // The detail the refusal carries, by accelerator.
    let cases = [
        (
            "<Super><Alt>x",
            "error-config-shortcut-no-free-modifier-group",
        ),
        (
            "<Control><Alt>",
            "error-config-shortcut-accelerator-invalid",
        ),
        (
            "<BogusModifier>a",
            "error-config-shortcut-accelerator-invalid",
        ),
        (
            "<Control><Alt>invalid_key_name",
            "error-config-shortcut-accelerator-invalid",
        ),
    ];
    let locales = ["en", "pt-BR"];
    let mut rendered = vec![Vec::new(); cases.len()];
    for locale in locales {
        // The running app's language listener does this: the session renders in it.
        fx.session
            .handle(Input::Language(locale.into()))
            .result
            .unwrap();
        let localizer = Localizer::with_locale(locale);

        for (index, (accelerator, detail_id)) in cases.iter().enumerate() {
            let config_before = fx.session.config().clone();
            let rows_before = rows(&fx);
            let registrations_before = registrations(&fx);
            let file_before = std::fs::read(&fx.config).ok();

            let error = apply_change(
                &mut fx.session,
                set(UiShortcutAction::FocusMain, accelerator),
            )
            .expect_err("the rebinding is refused");

            assert_eq!(error.message_id(), message_ids::PREFERENCES_CHANGE);
            let detail = localizer.text(detail_id);
            assert_ne!(detail, *detail_id, "{detail_id} has no {locale} text");
            assert_eq!(
                error.render_cause(&localizer).as_deref(),
                Some(detail.as_str()),
                "{locale} {accelerator}"
            );

            // Prose, not catalog keys, reaches the user.
            let text = error.render(&localizer);
            assert!(text.contains(&detail), "{locale}: {text}");
            assert!(!text.contains(detail_id), "{locale}: {text}");
            assert!(
                !text.contains(message_ids::PREFERENCES_CHANGE.as_str()),
                "{locale}: {text}"
            );
            rendered[index].push(text);

            // Nothing moved: configuration, model, live grabs and file.
            assert_eq!(
                fx.session.config(),
                &config_before,
                "{locale} {accelerator}"
            );
            assert_eq!(rows(&fx), rows_before, "{locale} {accelerator}");
            assert_eq!(
                registrations(&fx),
                registrations_before,
                "{locale} {accelerator}"
            );
            assert_eq!(
                std::fs::read(&fx.config).ok(),
                file_before,
                "{locale} {accelerator}"
            );
        }
    }

    for (index, texts) in rendered.iter().enumerate() {
        assert_ne!(
            texts[0], texts[1],
            "{} reads the same in both locales",
            cases[index].0
        );
    }
}

#[test]
fn a_refusal_keeps_an_earlier_accepted_rebinding() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    apply_change(
        &mut fx.session,
        set(UiShortcutAction::CycleLayoutForward, "<Control><Shift>q"),
    )
    .unwrap();
    let rows_before = rows(&fx);
    let live_before = live(&fx);

    apply_change(
        &mut fx.session,
        set(UiShortcutAction::FocusMain, "<Control><Alt>"),
    )
    .expect_err("a malformed accelerator is refused");

    assert_eq!(rows(&fx), rows_before);
    assert_eq!(live(&fx), live_before);
    let (saved, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    match &saved.bindings().unwrap().commands["cycle-layout"] {
        CommandBinding::Key(binding) => assert_eq!(binding.key, "q"),
        CommandBinding::Disabled => panic!("the earlier rebinding must stay enabled"),
    }
}

#[test]
fn a_chord_bound_to_another_action_is_refused() {
    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    let cycle = accelerator(&rows(&fx), UiShortcutAction::CycleLayoutForward).to_owned();
    assert!(!cycle.is_empty());

    let error =
        apply_change(&mut fx.session, set(UiShortcutAction::FocusMain, &cycle)).unwrap_err();
    assert_eq!(error.message_id(), message_ids::PREFERENCES_CHANGE);
    // The refusal says who holds the combination, by the name the reader knows.
    let localizer = Localizer::with_locale("en");
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("owner", localizer.text("ui-command-cycle-layout"));
    assert_eq!(
        error.render_cause(&localizer),
        Some(localizer.text_with("error-ui-shortcut-in-use", &args)),
        "the refusal names the holder lazily"
    );
}

/// What the window shows under the row of a refused combination is the
/// refusal alone: the generic "could not apply the change" prefix names no
/// action and only pushes the useful words out of a narrow row.
#[test]
fn the_window_shows_a_taken_combination_without_the_generic_prefix() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use tessera_app::wiring::preferences_on_change;
    use tessera_settings::NotificationStyle;
    use tessera_ui::notification::Notifier;

    let mut fx = fixture(CONFIG);
    start_shortcuts(&mut fx.session).unwrap();
    let cycle = accelerator(&rows(&fx), UiShortcutAction::CycleLayoutForward).to_owned();
    let session = Rc::new(RefCell::new(fx.session));

    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        Rc::new(RefCell::new(Notifier::with_strategies(
            NotificationStyle::Hud,
            Rc::new(Silent),
            Rc::new(Silent),
        ))),
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::default(),
    );
    let failure = on_change(set(UiShortcutAction::FocusMain, &cycle))
        .expect_err("a combination in use is refused");

    let localizer = Localizer::with_locale("en");
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("owner", localizer.text("ui-command-cycle-layout"));
    assert_eq!(
        failure.rejection(),
        Some(
            localizer
                .text_with("error-ui-shortcut-in-use", &args)
                .as_str()
        )
    );
}

/// The four "use <layout>" commands of the Shortcuts page: each applies its
/// layout, ships its default combination, and records a new one under its
/// own key without losing what the user wrote beside the bindings.
#[test]
fn a_layout_selection_command_applies_its_layout_and_records_its_combination() {
    use tessera_core::layout::LayoutId;

    let mut fx = fixture(WITH_EXTENSION);
    start_shortcuts(&mut fx.session).unwrap();
    for (id, layout) in [
        ("select-wide-layout", LayoutId::Wide),
        ("select-maximized-layout", LayoutId::Maximized),
        ("select-column-layout", LayoutId::Column),
        ("select-tall-layout", LayoutId::Tall),
    ] {
        assert!(
            !preferences_model(&fx.session)
                .shortcuts
                .command_accelerators[id]
                .is_empty(),
            "`{id}` ships its combination"
        );
        fx.session.handle(Input::Action(id.into())).result.unwrap();
        assert_eq!(
            fx.session.state().effective(None).layout(),
            layout,
            "`{id}`"
        );
    }

    let record = |accelerator: &str| PreferencesChange::SetCommandShortcut {
        command: "select-maximized-layout".into(),
        accelerator: accelerator.into(),
    };
    apply_change(&mut fx.session, record("<Control><Shift>u")).unwrap();
    assert_eq!(
        preferences_model(&fx.session)
            .shortcuts
            .command_accelerators["select-maximized-layout"],
        "<Control><Shift>u"
    );
    let saved = std::fs::read_to_string(&fx.config).unwrap();
    assert!(saved.contains("future-setting: keep-me"), "{saved}");
    let (reloaded, _) = load_config(&fx.config).unwrap();
    match &reloaded.bindings().unwrap().commands["select-maximized-layout"] {
        CommandBinding::Key(binding) => assert_eq!(binding.key, "u"),
        CommandBinding::Disabled => panic!("the recorded combination must stay enabled"),
    }

    apply_change(&mut fx.session, record("")).unwrap();
    let (reloaded, _) = load_config(&fx.config).unwrap();
    assert_eq!(
        reloaded.bindings().unwrap().commands["select-maximized-layout"],
        CommandBinding::Disabled
    );
}
