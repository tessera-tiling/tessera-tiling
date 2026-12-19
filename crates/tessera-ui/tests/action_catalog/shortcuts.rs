// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcuts of the action catalog: the accelerator every action binds, the key names
//! the model renders and the accelerator the editor accepts back.

use std::collections::HashSet;

use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_settings::shortcuts::CommandBinding;
use tessera_ui::{
    PreferencesModel, ShortcutAction, ShortcutActionExt, ShortcutRow, action_names, action_request,
    default_shortcuts, is_command_action, parse_shortcut,
};

use super::test_model;

#[test]
fn shortcuts_follow_config_defaults_and_overrides() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    let defaults = PreferencesModel::from_config(config.clone(), &localizer);
    let row = |model: &PreferencesModel, action| {
        model
            .shortcuts
            .rows
            .iter()
            .find(|row| row.action == action)
            .unwrap()
            .accelerator
            .clone()
    };
    let default_shortcuts = default_shortcuts();
    assert_eq!(
        row(&defaults, ShortcutAction::CycleLayoutForward),
        default_shortcuts
            .iter()
            .find(|row| row.action == ShortcutAction::CycleLayoutForward)
            .unwrap()
            .accelerator
    );
    assert_eq!(
        row(&defaults, ShortcutAction::TileFocused),
        default_shortcuts
            .iter()
            .find(|row| row.action == ShortcutAction::TileFocused)
            .unwrap()
            .accelerator
    );
    let mut bindings = config.bindings.clone();
    bindings.mod1 = vec!["command".into()];
    if let CommandBinding::Key(binding) = bindings.commands.get_mut("cycle-layout").unwrap() {
        binding.key = "v".into();
    }
    config.bindings = bindings.clone();
    let overridden = PreferencesModel::from_config(config, &localizer);
    assert_eq!(
        row(&overridden, ShortcutAction::CycleLayoutForward),
        "<Super>v"
    );
}

#[test]
fn shortcuts_resolve_groups_and_gtk_key_names_without_fallback() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    let mut bindings = config.bindings.clone();
    bindings.mod3 = Some(vec!["option".into(), "control".into()]);
    if let CommandBinding::Key(binding) = bindings.commands.get_mut("focus-main").unwrap() {
        binding.modifier = "mod3+shift".into();
        binding.key = "page_up".into();
    }
    bindings
        .commands
        .insert("swap-cw".into(), CommandBinding::Disabled);
    config.bindings = bindings.clone();
    let model = PreferencesModel::from_config(config.clone(), &localizer);
    let row = |action| {
        &model
            .shortcuts
            .rows
            .iter()
            .find(|row| row.action == action)
            .unwrap()
            .accelerator
    };
    assert_eq!(
        row(ShortcutAction::FocusMain),
        "<Control><Alt><Shift>Page_Up"
    );
    assert_eq!(row(ShortcutAction::SwapFocused), "");

    bindings.mod3 = None;
    config.bindings = bindings.clone();
    let model = PreferencesModel::from_config(config, &localizer);
    assert_eq!(
        model
            .shortcuts
            .rows
            .iter()
            .find(|row| row.action == ShortcutAction::FocusMain)
            .unwrap()
            .accelerator,
        ""
    );
}

/// A key the model renders is one the editor accepts back, and a legacy spelling
/// (`prior`) renders as the canonical key.
#[test]
fn rendered_navigation_keys_round_trip_through_parse_shortcut() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    let mut bindings = config.bindings.clone();
    if let CommandBinding::Key(binding) = bindings.commands.get_mut("focus-main").unwrap() {
        binding.key = "prior".into();
    }
    config.bindings = bindings.clone();
    let model = PreferencesModel::from_config(config, &localizer);
    let rendered = &model
        .shortcuts
        .rows
        .iter()
        .find(|row| row.action == ShortcutAction::FocusMain)
        .unwrap()
        .accelerator;
    assert!(rendered.ends_with("Page_Up"), "{rendered}");
    for key in ["Home", "End", "Insert", "Page_Up", "Page_Down"] {
        let accelerator = format!("<Alt><Shift>{key}");
        assert_eq!(
            parse_shortcut(
                &accelerator,
                tessera_core::actions::chord::PrimaryModifier::Control
            ),
            Ok(accelerator)
        );
    }
}

/// The shared key vocabulary keeps supported keys in the neutral shortcut model.
#[test]
fn core_supported_shortcut_key_remains_in_model() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    if let CommandBinding::Key(binding) = config.bindings.commands.get_mut("focus-main").unwrap() {
        binding.key = "f13".into();
    }
    let model = PreferencesModel::from_config(config, &localizer);
    let row = |model: &PreferencesModel, action| {
        model
            .shortcuts
            .rows
            .iter()
            .find(|row| row.action == action)
            .unwrap()
            .accelerator
            .clone()
    };

    assert!(row(&model, ShortcutAction::FocusMain).ends_with("F13"));
    let expected = default_shortcuts()
        .into_iter()
        .find(|shortcut| shortcut.action == ShortcutAction::CycleLayoutForward)
        .unwrap()
        .accelerator;
    assert_eq!(row(&model, ShortcutAction::CycleLayoutForward), expected);
}

#[test]
fn default_shortcuts_accelerators_validity_and_uniqueness() {
    let model = test_model(vec!["DP-1"]);
    let shortcuts = default_shortcuts();

    assert_eq!(shortcuts.len(), ShortcutAction::ALL.len());

    let mut actions = HashSet::new();
    let mut accelerators = HashSet::new();

    for ShortcutRow {
        action,
        accelerator,
    } in &shortcuts
    {
        assert!(actions.insert(*action), "duplicate action {action:?}");
        assert!(
            accelerators.insert(accelerator.clone()),
            "duplicate accelerator {accelerator}"
        );

        // Accelerator must be valid GTK accelerator syntax
        let validated = parse_shortcut(
            accelerator,
            tessera_core::actions::chord::PrimaryModifier::Control,
        );
        assert_eq!(
            validated,
            Ok(accelerator.clone()),
            "accelerator {accelerator} must parse as valid"
        );

        // Each shortcut action is either a preference change listed in
        // action_names, or a command the action registry dispatches.
        let action_id = action.action_id();
        if is_command_action(action_id) {
            assert!(
                !action_names(&model).contains(&action_id.to_string()),
                "command action_id {action_id} must not be a preference action"
            );
        } else {
            assert!(
                action_names(&model).contains(&action_id.to_string()),
                "action_id {action_id} not in action_names"
            );
            assert!(
                action_request(action_id, &model).is_some(),
                "action_id {action_id} must have a change request"
            );
        }

        // Shortcut message IDs must start with ui-shortcut- or ui-command-
        assert!(
            action.message_id().as_str().starts_with("ui-shortcut-")
                || action.message_id().as_str().starts_with("ui-command-"),
            "message_id {} should start with ui-shortcut- or ui-command-",
            action.message_id().as_str()
        );
    }
}

#[test]
fn shortcut_accelerator_validation_rules() {
    let localizer = Localizer::with_locale("en");
    let pt_localizer = Localizer::with_locale("pt-BR");

    let valid_cases = [
        ("<Alt>space", "<Alt>space"),
        ("  <Control><Alt>t  ", "<Control><Alt>t"),
        ("<Shift><Super>Return", "<Shift><Super>Return"),
        ("<Primary>q", "<Control>q"),
        ("<Alt><Shift>1", "<Alt><Shift>1"),
        ("<Control>F12", "<Control>F12"),
    ];

    for (raw, expected) in valid_cases {
        assert_eq!(
            parse_shortcut(raw, tessera_core::actions::chord::PrimaryModifier::Control),
            Ok(expected.to_owned()),
            "expected {raw} to parse to {expected}"
        );
    }

    // The normalized `<Primary>` result still parses for the tray and the key labels.
    let normalized = parse_shortcut(
        "<Primary>t",
        tessera_core::actions::chord::PrimaryModifier::Control,
    )
    .expect("<Primary>t valid");
    assert!(!normalized.contains("Primary"));
    assert!(tessera_ui::combination_keys(&normalized, &localizer).is_some());

    // `<Primary>` is the modifier the caller names.
    assert_eq!(
        parse_shortcut(
            "<Primary>q",
            tessera_core::actions::chord::PrimaryModifier::Command
        ),
        Ok("<Super>q".to_owned())
    );

    let invalid_cases = [
        "",
        "   ",
        "space",
        "Return",
        "Alt+space",
        "Control-Alt-t",
        "<Alt>",
        "<Alt><Shift>",
        "<>",
        "<Alt> space",
        "<Alt>a b",
        "<Alt><Control",
        "<Alt>key<invalid>",
        "<Alt>banana",
        "<Control>invalid_key",
        "<Shift>a",
        "<Shift>A",
    ];

    for invalid in invalid_cases {
        let err = parse_shortcut(
            invalid,
            tessera_core::actions::chord::PrimaryModifier::Control,
        )
        .expect_err(&format!("{invalid:?} must be rejected"));
        assert_eq!(
            err.text(&localizer),
            localizer.text("error-ui-shortcut-accelerator-invalid")
        );

        let pt_err = parse_shortcut(
            invalid,
            tessera_core::actions::chord::PrimaryModifier::Control,
        )
        .expect_err(&format!("{invalid:?} must be rejected in pt-BR"));
        assert_eq!(
            pt_err.text(&pt_localizer),
            pt_localizer.text("error-ui-shortcut-accelerator-invalid")
        );
    }
}

#[test]
fn shortcut_rows_are_localized() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");

    for action in ShortcutAction::ALL {
        let id = action.message_id();
        assert_ne!(id.text(&english), id.as_str());
        assert_ne!(id.text(&portuguese), id.as_str());
        assert_ne!(
            id.text(&english),
            id.text(&portuguese),
            "{action:?} must be translated"
        );
    }
}
