// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut bindings the preferences window shows and edits, independent of
//! XKB mapping and of how they are stored.

use std::collections::{BTreeMap, BTreeSet};

use tessera_core::actions::chord::{ChordError, ModifierGroup, ParsedChord, parse_binding};
use tessera_core::actions::keys::neutral_key;

/// One enabled binding.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KeyBinding {
    pub modifier: String,
    pub key: String,
}

/// Parses a settings binding into modifier groups and a normalized key name.
pub fn parse_chord(binding: &KeyBinding) -> Result<ParsedChord, ChordError> {
    parse_binding(&binding.modifier, &binding.key)
}

/// A command is explicitly disabled, never by `true` or null.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CommandBinding {
    Disabled,
    Key(KeyBinding),
}

/// Effective defaults plus complete per-command overrides. Missing mod3/mod4
/// stay absent; an explicit empty group is different from absence.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bindings {
    pub mod1: Vec<String>,
    pub mod2: Vec<String>,
    pub mod3: Option<Vec<String>>,
    pub mod4: Option<Vec<String>>,
    pub commands: BTreeMap<String, CommandBinding>,
}

impl Default for Bindings {
    fn default() -> Self {
        let mut commands = BTreeMap::new();
        let mut add = |name: String, modifier: &str, key: &str| {
            commands.insert(
                name,
                CommandBinding::Key(KeyBinding {
                    modifier: modifier.into(),
                    key: key.into(),
                }),
            );
        };
        // The default chords live in one table, in `tessera-core::actions`:
        // the parameterless actions and the layout selection family. This
        // crate never spells a chord of its own, so a chord cannot exist in
        // two tables with two different values.
        for entry in tessera_core::actions::default_chords() {
            let (modifier, key) = entry
                .chord
                .split_once('+')
                .unwrap_or_else(|| panic!("chord `{}` needs a group and a key", entry.chord));
            add(entry.id.to_owned(), modifier, key);
        }
        // throw-screen-3 is `y`, not `r`: mod2+r is GNOME Shell's screen recording.
        let throw_keys = ["w", "e", "y", "q", "g"];
        for (index, key) in ["w", "e", "r", "q", "g"].iter().enumerate() {
            add(format!("focus-screen-{}", index + 1), "mod1", key);
            add(
                format!("throw-screen-{}", index + 1),
                "mod2",
                throw_keys[index],
            );
        }
        for (index, key) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]
            .iter()
            .enumerate()
        {
            add(format!("throw-space-{}", index + 1), "mod2", key);
        }
        // The numbered swap family has no upstream chord: bindable only by the
        // user, so every index starts explicitly disabled.
        for index in 1..=tessera_core::actions::MAX_SCREEN_ACTION {
            commands.insert(format!("swap-screen-{index}"), CommandBinding::Disabled);
        }
        // The tiling switch shares the tiling chord with `toggle-tiling`, so it
        // is disabled by default and the user rebinds it.
        for id in [
            tessera_core::actions::ids::ENABLE_TILING,
            tessera_core::actions::ids::DISABLE_TILING,
            tessera_core::actions::ids::RESTORE_WINDOW_POSITIONS,
        ] {
            commands.insert(id.to_owned(), CommandBinding::Disabled);
        }
        Self {
            mod1: vec!["option".into(), "shift".into()],
            mod2: vec!["option".into(), "shift".into(), "control".into()],
            mod3: None,
            mod4: None,
            commands,
        }
    }
}

impl Bindings {
    /// Returns the resolved canonical modifiers and normalized key for a binding.
    pub fn resolved_chord(
        &self,
        binding: &KeyBinding,
    ) -> Option<(BTreeSet<ModifierGroup>, String)> {
        let parsed = parse_chord(binding).ok()?;
        let mut modifiers = BTreeSet::new();
        for group in parsed.groups {
            let slot = match group {
                ModifierGroup::Mod1 => Some(&self.mod1),
                ModifierGroup::Mod2 => Some(&self.mod2),
                ModifierGroup::Mod3 => self.mod3.as_ref(),
                ModifierGroup::Mod4 => self.mod4.as_ref(),
                other => {
                    modifiers.insert(other);
                    continue;
                }
            };
            let slot = slot?;
            for mod_name in slot {
                let m = mod_name.parse::<ModifierGroup>().ok()?;
                modifiers.insert(m);
            }
        }
        Some((modifiers, neutral_key(&binding.key)))
    }
}
