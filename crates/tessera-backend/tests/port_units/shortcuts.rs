// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_backend::*;

#[test]
fn only_control_alt_or_super_guard_a_text_key() {
    let with = |f: fn(&mut Modifiers)| {
        let mut m = Modifiers::NONE;
        f(&mut m);
        m.guards_text_key()
    };
    assert!(!Modifiers::NONE.guards_text_key());
    assert!(!with(|m| m.shift = true));
    assert!(with(|m| m.control = true));
    assert!(with(|m| m.alt = true));
    assert!(with(|m| m.super_key = true));
}

#[test]
fn binding_collision_display_formatting() {
    let chord = KeyChord {
        key: "a".to_owned(),
        modifiers: Modifiers::default(),
    };
    let binding = KeyBinding {
        chord,
        action: ShortcutAction::FocusClockwise,
    };

    let collision_with_owner = BindingCollision {
        binding: binding.clone(),
        owner: BindingOwner::occupied_command("xfce4-terminal"),
    };
    assert!(collision_with_owner.to_string().contains("xfce4-terminal"));

    let collision_unknown = BindingCollision {
        binding,
        owner: BindingOwner::Occupied { owner: None },
    };
    assert!(collision_unknown.to_string().contains("unknown owner"));
}
