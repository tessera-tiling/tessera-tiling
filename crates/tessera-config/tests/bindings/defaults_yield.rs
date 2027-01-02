// SPDX-License-Identifier: GPL-3.0-or-later
//! A default shortcut never takes a key that the configuration gives to another command.
//! The table of defaults is walked, so a default added later is held to the same rule.

use crate::support::load_text as load;

use tessera_config::{Bindings, CommandBinding};

fn defaults() -> Vec<(String, String, String)> {
    Bindings::default()
        .commands
        .iter()
        .filter_map(|(id, binding)| match binding {
            CommandBinding::Key(key) => Some((id.clone(), key.modifier.clone(), key.key.clone())),
            CommandBinding::Disabled => None,
        })
        .collect()
}

#[test]
fn every_default_yields_its_key_to_the_command_the_user_gave_it_to() {
    let defaults = defaults();
    for (default, modifier, key) in &defaults {
        for (chosen, ..) in defaults.iter().filter(|(id, ..)| id != default) {
            let bindings = load(&format!("{chosen}: {{mod: {modifier}, key: \"{key}\"}}\n"))
                .unwrap()
                .bindings()
                .unwrap();
            assert_eq!(
                bindings.commands[default],
                CommandBinding::Disabled,
                "{default} takes {modifier}+{key} from {chosen}"
            );
            assert!(
                matches!(&bindings.commands[chosen], CommandBinding::Key(kept) if kept.key == *key),
                "{chosen} loses {modifier}+{key} to {default}"
            );
        }
    }
}

/// The keys are compared as the user presses them, not as the file spells them.
#[test]
fn a_default_yields_to_the_same_keys_in_another_spelling() {
    let config = load("mod3: [shift, alt]\ntoggle-float: {mod: mod3, key: slash}\n").unwrap();
    assert_eq!(
        config.bindings().unwrap().commands["show-shortcuts"],
        CommandBinding::Disabled
    );
}

/// Two commands the user gave the same key are both the user's choice.
#[test]
fn a_command_the_user_configured_never_yields() {
    let config =
        load("show-shortcuts: {mod: mod1, key: \"/\"}\ntoggle-float: {mod: mod1, key: \"/\"}\n")
            .unwrap();
    let bindings = config.bindings().unwrap();
    for command in ["show-shortcuts", "toggle-float"] {
        assert!(matches!(bindings.commands[command], CommandBinding::Key(_)));
    }
}

/// Saving another shortcut must not turn the yielded default into "off by the user".
#[test]
fn a_yielded_default_is_not_saved_and_returns_with_its_key() {
    let mut config = load("toggle-float: {mod: mod1, key: \"/\"}\n").unwrap();
    let primary = tessera_core::actions::chord::PrimaryModifier::Control;

    config.set_shortcut("swap-main", "", primary).unwrap();
    assert!(!config.extra.contains_key("show-shortcuts"));

    config.set_shortcut("toggle-float", "", primary).unwrap();
    assert_eq!(
        config.bindings().unwrap().commands["show-shortcuts"],
        Bindings::default().commands["show-shortcuts"]
    );
}

#[test]
fn a_yielded_default_the_user_turns_off_stays_off() {
    let mut config = load("toggle-float: {mod: mod1, key: \"/\"}\n").unwrap();
    let primary = tessera_core::actions::chord::PrimaryModifier::Control;

    config.set_shortcut("show-shortcuts", "", primary).unwrap();
    config.set_shortcut("toggle-float", "", primary).unwrap();
    assert_eq!(
        config.bindings().unwrap().commands["show-shortcuts"],
        CommandBinding::Disabled
    );
}
