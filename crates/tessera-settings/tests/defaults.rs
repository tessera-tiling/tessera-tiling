// SPDX-License-Identifier: GPL-3.0-or-later
//! The default bindings the settings ship.

use tessera_settings::shortcuts::{Bindings, CommandBinding, KeyBinding, parse_chord};

fn chord(bindings: &Bindings, id: &str) -> Option<(String, String)> {
    match bindings.commands.get(id) {
        Some(CommandBinding::Key(KeyBinding { modifier, key })) => {
            Some((modifier.clone(), key.clone()))
        }
        _ => None,
    }
}

#[test]
fn throw_screen_3_is_y_because_mod2_r_is_gnome_screen_recording() {
    let bindings = Bindings::default();
    assert_eq!(
        chord(&bindings, "throw-screen-3"),
        Some(("mod2".into(), "y".into()))
    );
    assert_eq!(
        chord(&bindings, "focus-screen-3"),
        Some(("mod1".into(), "r".into()))
    );
}

#[test]
fn the_other_throw_screen_keys_match_their_focus_keys() {
    let bindings = Bindings::default();
    for (index, key) in [(1, "w"), (2, "e"), (4, "q"), (5, "g")] {
        assert_eq!(
            chord(&bindings, &format!("throw-screen-{index}")),
            Some(("mod2".into(), key.into()))
        );
        assert_eq!(
            chord(&bindings, &format!("focus-screen-{index}")),
            Some(("mod1".into(), key.into()))
        );
    }
}

#[test]
fn throw_space_binds_digits_one_to_nine_then_zero() {
    let bindings = Bindings::default();
    for (index, key) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
        .iter()
        .enumerate()
    {
        assert_eq!(
            chord(&bindings, &format!("throw-space-{}", index + 1)),
            Some(("mod2".into(), (*key).into()))
        );
    }
}

#[test]
fn swap_screen_and_the_tiling_switch_start_disabled() {
    let bindings = Bindings::default();
    for index in 1..=tessera_core::actions::MAX_SCREEN_ACTION {
        assert_eq!(
            bindings.commands.get(&format!("swap-screen-{index}")),
            Some(&CommandBinding::Disabled)
        );
    }
    for id in [
        tessera_core::actions::ids::ENABLE_TILING,
        tessera_core::actions::ids::DISABLE_TILING,
    ] {
        assert_eq!(bindings.commands.get(id), Some(&CommandBinding::Disabled));
    }
}

#[test]
fn the_modifier_groups_default_to_option_shift_and_control() {
    let bindings = Bindings::default();
    assert_eq!(bindings.mod1, ["option", "shift"]);
    assert_eq!(bindings.mod2, ["option", "shift", "control"]);
    assert_eq!((bindings.mod3, bindings.mod4), (None, None));
}

#[test]
fn default_bindings_all_parse() {
    for (name, command) in &Bindings::default().commands {
        if let CommandBinding::Key(key) = command {
            parse_chord(key).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }
}
#[test]
fn mouse_swap_and_resize_default_on_while_focus_follows_mouse_stays_off() {
    let preferences = tessera_settings::Preferences::default();
    assert!(preferences.mouse_swaps_windows);
    assert!(preferences.mouse_resizes_windows);
    assert!(!preferences.focus_follows_mouse);
}
