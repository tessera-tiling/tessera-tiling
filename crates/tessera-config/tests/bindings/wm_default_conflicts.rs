// SPDX-License-Identifier: GPL-3.0-or-later
//! No default chord may equal a default chord of a supported window manager.
//!
//! The fixtures under `fixtures/wm-defaults/` are vendored from pinned
//! upstream releases (see each header). Adding a window manager is one line in
//! `WM_FIXTURES`. There is no allowlist: a collision is fixed by moving the
//! Tessera default.

use std::collections::BTreeSet;

use tessera_config::CommandBinding;
use tessera_config::bindings::Bindings;
use tessera_config::bindings::parse_chord;
use tessera_core::actions::chord::ModifierGroup;

const WM_FIXTURES: &[(&str, &str)] = &[
    (
        "xfwm4 4.20",
        include_str!("../fixtures/wm-defaults/xfwm4-4.20.txt"),
    ),
    (
        "GNOME wm 51.0",
        include_str!("../fixtures/wm-defaults/gnome-wm-51.0.txt"),
    ),
    (
        "GNOME shell/mutter 51.1",
        include_str!("../fixtures/wm-defaults/gnome-shell-51.1.txt"),
    ),
    (
        "KWin 6.8.0",
        include_str!("../fixtures/wm-defaults/kwin-6.8.0.txt"),
    ),
];

/// Modifiers in a fixed order, then the lowercase key: `alt+ctrl+shift+left`.
type Chord = (BTreeSet<&'static str>, String);

fn modifier_name(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "alt" | "option" => "alt",
        "ctrl" | "control" | "primary" => "ctrl",
        "shift" => "shift",
        "super" | "meta" | "command" => "super",
        other => panic!("unknown modifier {other}"),
    }
}

fn group_names(group: ModifierGroup, bindings: &Bindings) -> Vec<&'static str> {
    let named = |list: &[String]| list.iter().map(|name| modifier_name(name)).collect();
    match group {
        ModifierGroup::Mod1 => named(&bindings.mod1),
        ModifierGroup::Mod2 => named(&bindings.mod2),
        ModifierGroup::Shift => vec!["shift"],
        ModifierGroup::Control => vec!["ctrl"],
        ModifierGroup::Alt => vec!["alt"],
        ModifierGroup::Super => vec!["super"],
        other => panic!("default bindings use {other:?}"),
    }
}

fn tessera_defaults() -> Vec<(String, Chord)> {
    let bindings = Bindings::default();
    bindings
        .commands
        .iter()
        .filter_map(|(name, command)| match command {
            CommandBinding::Key(binding) => {
                let chord = parse_chord(binding).unwrap();
                let mods = chord
                    .groups
                    .iter()
                    .flat_map(|group| group_names(*group, &bindings))
                    .collect();
                Some((name.clone(), (mods, chord.key)))
            }
            CommandBinding::Disabled => None,
        })
        .collect()
}

/// `<Primary><Shift><Alt>Left` and `Meta+Ctrl+Shift+Left` to one shape.
fn wm_chord(text: &str) -> Chord {
    let (mods, key): (Vec<&str>, &str) = if text.contains('<') {
        let (head, key) = text.rsplit_once('>').unwrap();
        (
            head.split('>')
                .map(|part| part.trim_start_matches('<'))
                .collect(),
            key,
        )
    } else {
        let (head, key) = text.rsplit_once('+').unwrap();
        (head.split('+').collect(), key)
    };
    (
        mods.into_iter().map(modifier_name).collect(),
        key.to_ascii_lowercase(),
    )
}

#[test]
fn no_default_chord_collides_with_a_window_manager_default() {
    let defaults = tessera_defaults();
    assert!(
        defaults.len() > 40,
        "defaults not parsed: {}",
        defaults.len()
    );
    let mut collisions = Vec::new();
    for (wm, text) in WM_FIXTURES {
        let chords: Vec<(&str, Chord)> = text
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| (line, wm_chord(line.trim())))
            .collect();
        assert!(!chords.is_empty(), "{wm}: empty fixture");
        for (name, chord) in &defaults {
            for (line, wm_chord) in &chords {
                if wm_chord == chord {
                    collisions.push(format!("{name} collides with {wm} `{line}`"));
                }
            }
        }
    }
    assert!(collisions.is_empty(), "{collisions:#?}");
}
