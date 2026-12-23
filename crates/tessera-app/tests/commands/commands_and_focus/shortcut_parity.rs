// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut table has exactly one source of truth: the configuration.
//!
//! `tessera-config` owns the default chords (`Bindings::default()`, which
//! mirrors the reference default bindings); the session turns the configured
//! bindings into the chords the backend registers; the adapter only translates
//! what it is given. This suite pins the upstream v0.24.3 contract end to
//! end, so a second table anywhere in the path fails the build.
//!
//! The test moved here from the adapter: the adapter had its own copy of the
//! default bindings, and it only covered a part of them.

use std::collections::BTreeMap;
use tessera_backend::{KeyBinding, KeyChord, Modifiers, ShortcutAction};
use tessera_backend_x11::xfwm4::keyboard;
use tessera_config::{AppConfig, Bindings};
use tessera_settings::shortcuts::CommandBinding;

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::{Fixture, start_shortcuts};

/// Adapted from Amethyst v0.24.3 (MIT), Amethyst/default.amethyst at
/// 0bc5f6a37db84963baffd0b78815831421980735. The fixture renames fullscreen
/// to maximized in the layout list and selector, changes throw-screen-3 from
/// r to y and throw-space-left/right from left/right to b/f, adds
/// restore-window-positions set to false, and renames relaunch-amethyst
/// to relaunch-controller.
const DEFAULT_BINDINGS_FIXTURE: &str =
    include_str!("../../../../tessera-config/tests/fixtures/default-bindings.txt");

fn fixture(config_text: &str) -> Fixture {
    common::fixture(config_text)
}

/// The chords the backend registered, in the order it received them.
fn registrations(fx: &Fixture) -> Vec<Vec<KeyBinding>> {
    fx.shared.shortcut_registrations.lock().unwrap().clone()
}

/// The chords the configuration asks for, resolved the way the session
/// resolves them: a modifier group plus the key it names.
fn configured_chords(bindings: &Bindings) -> BTreeMap<String, (ShortcutAction, KeyChord)> {
    let mut chords = BTreeMap::new();
    for (name, command) in &bindings.commands {
        let CommandBinding::Key(binding) = command else {
            continue;
        };
        let action = ShortcutAction::from_key(name)
            .unwrap_or_else(|| panic!("{name} has no backend action"));
        chords.insert(
            name.clone(),
            (
                action,
                KeyChord {
                    key: binding.key.clone(),
                    modifiers: group_modifiers(bindings, &binding.modifier),
                },
            ),
        );
    }
    chords
}

/// The real modifiers of one modifier group.
fn group_modifiers(bindings: &Bindings, group: &str) -> Modifiers {
    let names = match group {
        "mod1" => bindings.mod1.as_slice(),
        "mod2" => bindings.mod2.as_slice(),
        "mod3" => bindings.mod3.as_deref().expect("mod3 is defined"),
        "mod4" => bindings.mod4.as_deref().expect("mod4 is defined"),
        other => panic!("unknown modifier group {other}"),
    };
    let mut modifiers = Modifiers::NONE;
    for name in names {
        match name.as_str() {
            "option" => modifiers.alt = true,
            "shift" => modifiers.shift = true,
            "control" => modifiers.control = true,
            "command" => modifiers.super_key = true,
            other => panic!("unknown modifier {other}"),
        }
    }
    modifiers
}

/// The key a spelling names, in the adapter's own keysym namespace.
///
/// The configuration spells a key in its own neutral namespace; the adapter
/// names it as a keysym. Both spellings name the same key, so the parity is
/// about the key, not about the spelling.
fn canonical_key(key: &str) -> String {
    tessera_core::actions::keys::neutral_key(key)
}

#[test]
fn default_bindings_fixture_is_the_configuration_default() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, DEFAULT_BINDINGS_FIXTURE).unwrap();
    let (upstream, _) = tessera_config::load_config(&path).unwrap();

    let defaults = AppConfig::default();
    assert_eq!(upstream.bindings().unwrap(), defaults.bindings().unwrap());

    // Default bindings: mod1 = option+shift, mod2 = option+shift+control.
    let bindings = defaults.bindings().unwrap();
    assert_eq!(bindings.mod1, vec!["option".to_owned(), "shift".to_owned()]);
    assert_eq!(
        bindings.mod2,
        vec![
            "option".to_owned(),
            "shift".to_owned(),
            "control".to_owned()
        ]
    );
}

#[test]
fn the_session_registers_exactly_the_configured_default_chords() {
    let mut fx = fixture(DEFAULT_BINDINGS_FIXTURE);

    let collisions = start_shortcuts(&mut fx.session).unwrap();
    assert!(collisions.is_empty(), "{collisions:?}");

    let registered = registrations(&fx)
        .last()
        .cloned()
        .expect("the session registered its shortcuts");
    let expected = configured_chords(&AppConfig::default().bindings().unwrap());

    // The adapter's own table used to be a second source of truth: the
    // session must register the configured chords and nothing else.
    assert_eq!(registered.len(), expected.len());

    let mut actions: Vec<ShortcutAction> = expected.values().map(|(action, _)| *action).collect();
    actions.sort_by_key(|action| action.as_str());
    let before = actions.len();
    actions.dedup();
    assert_eq!(actions.len(), before, "two commands share one action");

    for (name, (action, chord)) in &expected {
        let found = registered
            .iter()
            .find(|binding| binding.action == *action)
            .unwrap_or_else(|| panic!("{name} has no registered binding"));
        assert_eq!(found.chord.modifiers, chord.modifiers, "{name}");
        assert_eq!(
            canonical_key(&found.chord.key),
            canonical_key(&chord.key),
            "{name}"
        );
    }

    // Every default binding is a distinct chord.
    let mut chords: Vec<String> = registered
        .iter()
        .map(|binding| {
            format!(
                "{}|{}",
                binding.chord.modifiers.as_str(),
                canonical_key(&binding.chord.key)
            )
        })
        .collect();
    chords.sort();
    let before = chords.len();
    chords.dedup();
    assert_eq!(chords.len(), before, "default bindings must not collide");
}

/// A server keymap that carries every keysym the default chords name: the
/// printable ASCII range plus `Return`, `Left` and `Right`.
fn full_keymap() -> keyboard::Keymap {
    let keysyms: Vec<u32> = (0x20..=0x7e).chain([0xff0d, 0xff51, 0xff53]).collect();
    keyboard::Keymap::new(8, 1, keysyms).expect("one keysym per keycode row")
}

#[test]
fn every_default_shortcut_becomes_a_grab_end_to_end() {
    // config -> session registration -> adapter grab plan: the neutral key the
    // config spells (`enter`, `left`, `right`) must reach a keycode, not the
    // `unresolved` list.
    let mut fx = fixture(DEFAULT_BINDINGS_FIXTURE);
    start_shortcuts(&mut fx.session).unwrap();
    let registered = registrations(&fx)
        .last()
        .cloned()
        .expect("the session registered its shortcuts");

    let plan = keyboard::plan_keycode_grabs(&registered, &full_keymap(), &[]);

    assert!(
        plan.unresolved.is_empty(),
        "default shortcuts that never become a grab: {:?}",
        plan.unresolved
            .iter()
            .map(|entry| (entry.binding.action, entry.binding.chord.key.clone()))
            .collect::<Vec<_>>()
    );
    assert!(plan.collisions.is_empty(), "{:?}", plan.collisions);
    assert_eq!(plan.grabs.len(), registered.len());

    for name in ["swap-main", "throw-space-left", "throw-space-right"] {
        let action = ShortcutAction::from_key(name).expect("the backend knows the action");
        assert!(
            plan.grabs.iter().any(|grab| grab.action == action),
            "{name} never became a grab"
        );
    }
}
