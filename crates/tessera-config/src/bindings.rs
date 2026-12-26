// SPDX-License-Identifier: GPL-3.0-or-later
//! Modifier groups and command overrides, independent of XKB mapping.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

use tessera_settings::shortcuts::Bindings as SettingsBindings;

use tessera_core::actions::chord::{ModifierGroup, ParsedChord};

use tessera_settings::shortcuts::{CommandBinding, KeyBinding};

use crate::error::InvalidReason;
use crate::{ConfigDiagnostic, ConfigError, RawValue};
mod shortcuts;

/// The YAML-only fields of one binding that the settings type does not model.
type BindingExtra = BTreeMap<String, RawValue>;

/// Parses a [`KeyBinding`] into modifier groups (split on `+`) and a
/// normalized key name, rejecting empty, unknown, or duplicate parts.
pub fn parse_chord(binding: &KeyBinding) -> Result<ParsedChord, ConfigError> {
    tessera_settings::shortcuts::parse_chord(binding)
        .map_err(|error| InvalidReason::from(error).at("binding"))
}

/// Decodes a command value: YAML `false` disables it, never `true` or null.
/// Unknown nested fields come back beside the binding so saving restores them.
pub(crate) fn command_from_raw(
    value: &RawValue,
    command: &str,
) -> Result<(CommandBinding, BindingExtra), ConfigError> {
    match value {
        RawValue::Bool(false) => Ok((CommandBinding::Disabled, BindingExtra::new())),
        RawValue::Mapping(values) => {
            let modifier = match values.get("mod") {
                Some(RawValue::String(modifier)) => modifier,
                _ => return Err(InvalidReason::ExpectedModAndKey.at(command)),
            };
            let key = match values.get("key") {
                Some(RawValue::String(key)) => key.clone(),
                Some(RawValue::Bool(false)) => "n".to_owned(),
                Some(RawValue::Bool(true)) => "y".to_owned(),
                _ => return Err(InvalidReason::ExpectedModAndKey.at(command)),
            };
            if modifier.is_empty() || key.is_empty() {
                return Err(InvalidReason::ChordEmpty.at(command));
            }
            let extra = values
                .iter()
                .filter(|(key, _)| !matches!(key.as_str(), "mod" | "key"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            Ok((
                CommandBinding::Key(KeyBinding {
                    modifier: modifier.clone(),
                    key,
                }),
                extra,
            ))
        }
        _ => Err(InvalidReason::ExpectedBindingValue.at(command)),
    }
}

fn command_to_raw(
    binding: &CommandBinding,
    extra: Option<&BindingExtra>,
) -> Result<RawValue, ConfigError> {
    match binding {
        CommandBinding::Disabled => Ok(RawValue::Bool(false)),
        CommandBinding::Key(binding) => {
            let mut values = extra.cloned().unwrap_or_default();
            if values.contains_key("mod") || values.contains_key("key") {
                return Err(InvalidReason::ExtensionShadowsChord.at("binding"));
            }
            values.insert("mod".into(), RawValue::String(binding.modifier.clone()));
            values.insert("key".into(), RawValue::String(binding.key.clone()));
            let value = RawValue::Mapping(values);
            command_from_raw(&value, "binding")?;
            Ok(value)
        }
    }
}

/// The settings bindings plus the YAML-only fields of each enabled command,
/// kept beside them so unknown nested fields survive editing and save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bindings {
    settings: SettingsBindings,
    /// Unknown nested fields of a command's binding, by command id.
    pub extra: BTreeMap<String, BindingExtra>,
    /// Commands without a key because the user gave their default to another command. The file
    /// does not name them, and a save must not make this a choice of the user.
    yielded: BTreeSet<String>,
}

impl Deref for Bindings {
    type Target = SettingsBindings;

    fn deref(&self) -> &SettingsBindings {
        &self.settings
    }
}

impl DerefMut for Bindings {
    fn deref_mut(&mut self) -> &mut SettingsBindings {
        &mut self.settings
    }
}

impl From<&Bindings> for SettingsBindings {
    fn from(bindings: &Bindings) -> Self {
        bindings.settings.clone()
    }
}

/// The four user-defined modifier groups, the closed set `mod1`..`mod4`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    Mod1,
    Mod2,
    Mod3,
    Mod4,
}

/// A chord resolved to its real modifiers and neutral key name.
type Chord = (BTreeSet<ModifierGroup>, String);

impl Slot {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "mod1" => Some(Self::Mod1),
            "mod2" => Some(Self::Mod2),
            "mod3" => Some(Self::Mod3),
            "mod4" => Some(Self::Mod4),
            _ => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Mod1 => "mod1",
            Self::Mod2 => "mod2",
            Self::Mod3 => "mod3",
            Self::Mod4 => "mod4",
        }
    }

    const fn group(self) -> ModifierGroup {
        match self {
            Self::Mod1 => ModifierGroup::Mod1,
            Self::Mod2 => ModifierGroup::Mod2,
            Self::Mod3 => ModifierGroup::Mod3,
            Self::Mod4 => ModifierGroup::Mod4,
        }
    }
}

pub(crate) fn is_binding_key(key: &str) -> bool {
    Slot::from_key(key).is_some() || is_command_key(key)
}

pub(crate) fn is_command_key(key: &str) -> bool {
    // The core owns the action vocabulary; this crate names no id of its own,
    // so a command cannot be spelled here with a spelling the core rejects.
    //
    // `toggle-sticky` is the one core action the configuration does not accept
    // yet: the action exists in the core and the backend, but upstream binds
    // it through the window menu, not through a chord, so no document ships a
    // key for it. Until the shortcut surface exposes it, a document that
    // names it stays an unsupported extension instead of becoming a binding.
    const NOT_CONFIGURABLE: &[&str] = &[tessera_core::actions::ids::TOGGLE_STICKY];

    tessera_core::actions::ids::ALL
        .iter()
        .any(|id| *id == key && !NOT_CONFIGURABLE.contains(id))
        || key.parse::<tessera_core::actions::CustomCommand>().is_ok()
        || key
            .strip_prefix(tessera_core::actions::ids::SELECT_LAYOUT_PREFIX)
            .and_then(|key| key.strip_suffix(tessera_core::actions::ids::SELECT_LAYOUT_SUFFIX))
            .is_some_and(|key| !key.is_empty())
        || [
            ("focus-screen-", tessera_core::actions::MAX_SCREEN_ACTION),
            ("throw-screen-", tessera_core::actions::MAX_SCREEN_ACTION),
            ("swap-screen-", tessera_core::actions::MAX_SCREEN_ACTION),
            ("throw-space-", tessera_core::actions::MAX_SPACE_ACTION),
        ]
        .iter()
        .any(|(prefix, max)| {
            key.strip_prefix(prefix)
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| (1..=*max).contains(&n) && key == format!("{prefix}{n}"))
        })
}

impl Bindings {
    pub(crate) fn from_raw(raw: &BTreeMap<String, RawValue>) -> Result<Self, ConfigError> {
        let mut result = Self::default();
        for (key, value) in raw {
            if let Some(slot) = Slot::from_key(key) {
                let RawValue::Sequence(values) = value else {
                    return Err(InvalidReason::ExpectedModifierList.at(key));
                };
                let strings = values
                    .iter()
                    .map(|value| match value {
                        RawValue::String(value) => Ok(value.clone()),
                        _ => Err(InvalidReason::ExpectedModifierStrings.at(key)),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                result.set_slot(slot, strings);
            } else if is_command_key(key) {
                result.extra.remove(key);
                match command_from_raw(value, key) {
                    Ok((binding, extra)) => {
                        result.commands.insert(key.clone(), binding);
                        if !extra.is_empty() {
                            result.extra.insert(key.clone(), extra);
                        }
                    }
                    Err(_) => {
                        result.commands.remove(key);
                    }
                }
            }
        }
        result.yield_defaults(raw);
        Ok(result)
    }

    /// Turns off each default whose chord a command named in `raw` holds: what the user
    /// configured wins over a default, also over one that a later version adds.
    fn yield_defaults(&mut self, raw: &BTreeMap<String, RawValue>) {
        let (configured, defaults): (Vec<_>, Vec<_>) = self
            .commands
            .iter()
            .filter_map(|(command, binding)| match binding {
                CommandBinding::Key(binding) => Some((command, self.resolved_chord(binding)?)),
                CommandBinding::Disabled => None,
            })
            .partition(|(command, _)| raw.contains_key(*command));
        let taken: BTreeSet<Chord> = configured.into_iter().map(|(_, chord)| chord).collect();
        self.yielded = defaults
            .into_iter()
            .filter(|(_, chord)| taken.contains(chord))
            .map(|(command, _)| command.clone())
            .collect();
        for command in &self.yielded {
            self.settings
                .commands
                .insert(command.clone(), CommandBinding::Disabled);
        }
    }

    /// The four modifier groups in order; `mod3` and `mod4` are optional.
    fn modifier_groups(&self) -> [(Slot, Option<&Vec<String>>); 4] {
        [
            (Slot::Mod1, Some(&self.mod1)),
            (Slot::Mod2, Some(&self.mod2)),
            (Slot::Mod3, self.mod3.as_ref()),
            (Slot::Mod4, self.mod4.as_ref()),
        ]
    }

    fn set_slot(&mut self, slot: Slot, modifiers: Vec<String>) {
        match slot {
            Slot::Mod1 => self.mod1 = modifiers,
            Slot::Mod2 => self.mod2 = modifiers,
            Slot::Mod3 => self.mod3 = Some(modifiers),
            Slot::Mod4 => self.mod4 = Some(modifiers),
        }
    }

    /// Unsupported names are preserved and reported; never mapped silently.
    pub fn diagnostics(&self) -> Vec<ConfigDiagnostic> {
        let mut diagnostics = Vec::new();
        for (slot, modifiers) in self.modifier_groups() {
            let group = slot.name();
            if let Some(modifiers) = modifiers {
                for modifier in modifiers {
                    let parsed = modifier.parse::<ModifierGroup>();
                    if !matches!(
                        parsed,
                        Ok(ModifierGroup::Shift
                            | ModifierGroup::Control
                            | ModifierGroup::Alt
                            | ModifierGroup::Super)
                    ) {
                        diagnostics.push(ConfigDiagnostic::unsupported(group, modifier));
                    }
                }
                if modifiers.is_empty() && matches!(slot, Slot::Mod1 | Slot::Mod2) {
                    diagnostics.push(ConfigDiagnostic::unsupported(group, group));
                }
            }
        }
        for (command, binding) in &self.commands {
            if let CommandBinding::Key(binding) = binding {
                let defined = if let Ok(parsed) = parse_chord(binding) {
                    parsed.groups.iter().all(|g| match g {
                        ModifierGroup::Mod1 | ModifierGroup::Mod2 => true,
                        ModifierGroup::Mod3 => self.mod3.is_some(),
                        ModifierGroup::Mod4 => self.mod4.is_some(),
                        ModifierGroup::Shift
                        | ModifierGroup::Control
                        | ModifierGroup::Alt
                        | ModifierGroup::Super => true,
                    })
                } else {
                    false
                };
                if !defined {
                    diagnostics.push(ConfigDiagnostic::unsupported(command, &binding.modifier));
                }
            }
        }
        diagnostics
    }

    /// The enabled commands whose chord resolves to `chord`, in command order.
    fn commands_holding<'a>(&'a self, chord: &'a Chord) -> impl Iterator<Item = &'a String> + 'a {
        self.commands
            .iter()
            .filter_map(move |(command, binding)| match binding {
                CommandBinding::Key(binding)
                    if self.resolved_chord(binding).as_ref() == Some(chord) =>
                {
                    Some(command)
                }
                _ => None,
            })
    }

    /// The group that holds a chord with these modifiers for `command`: a group
    /// already spelled the same way, else an unused one (`mod3` or `mod4`).
    fn modifier_group_for_shortcut(
        &self,
        command: &str,
        requested: &[String],
    ) -> Result<Slot, ShortcutError> {
        if let Some((slot, _)) = self.modifier_groups().into_iter().find(|(_, values)| {
            values.is_some_and(|values| {
                values.len() == requested.len() && requested.iter().all(|r| values.contains(r))
            })
        }) {
            return Ok(slot);
        }

        for slot in [Slot::Mod3, Slot::Mod4] {
            let group_id = slot.group();
            let used_by_another_command = self.commands.iter().any(|(other, binding)| {
                if other == command {
                    return false;
                }
                let CommandBinding::Key(binding) = binding else {
                    return false;
                };
                parse_chord(binding).map_or_else(
                    |_| {
                        binding.modifier.split('+').any(|part| {
                            part.trim()
                                .parse::<ModifierGroup>()
                                .is_ok_and(|parsed| parsed == group_id)
                        })
                    },
                    |parsed| parsed.groups.contains(&group_id),
                )
            });
            if !used_by_another_command {
                return Ok(slot);
            }
        }
        Err(ShortcutError::NoFreeModifierGroup)
    }
}

/// Why a shortcut accelerator cannot become a binding. The variants carry no
/// prose: the presentation layer words each one.
#[derive(Debug, thiserror::Error)]
pub enum ShortcutError {
    /// The accelerator is not a list of `<Modifier>` parts followed by one key,
    /// in the spelling the preferences use.
    #[error("shortcut accelerator is not a list of modifiers followed by one key")]
    InvalidAccelerator,
    /// Every modifier group that could hold the chord is used by other commands.
    #[error("every modifier group that could hold the chord is used by other commands")]
    NoFreeModifierGroup,
    /// The chord is already assigned to another enabled command, named here
    /// by its canonical action id.
    #[error("shortcut chord is already assigned to command {command}")]
    DuplicateChord {
        /// The command that already holds the chord.
        command: String,
    },
    /// The bindings could not be read or written.
    #[error(transparent)]
    Config(ConfigError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppConfig;
    use tessera_core::actions::chord::PrimaryModifier;
    use tessera_core::actions::{MAX_SCREEN_ACTION, MAX_SPACE_ACTION};

    #[test]
    fn numbered_family_boundaries_and_default_commands() {
        let screen_families = ["focus-screen-", "throw-screen-", "swap-screen-"];
        for prefix in screen_families {
            assert!(
                is_command_key(&format!("{prefix}{MAX_SCREEN_ACTION}")),
                "{prefix}{MAX_SCREEN_ACTION} must be recognized as a command key"
            );
            assert!(
                !is_command_key(&format!("{prefix}{}", MAX_SCREEN_ACTION + 1)),
                "{prefix}{} must not be recognized as a command key",
                MAX_SCREEN_ACTION + 1
            );
            assert!(
                !is_command_key(&format!("{prefix}0")),
                "{prefix}0 must not be recognized as a command key"
            );
        }

        assert!(
            is_command_key(&format!("throw-space-{MAX_SPACE_ACTION}")),
            "throw-space-{MAX_SPACE_ACTION} must be recognized as a command key"
        );
        assert!(
            !is_command_key(&format!("throw-space-{}", MAX_SPACE_ACTION + 1)),
            "throw-space-{} must not be recognized as a command key",
            MAX_SPACE_ACTION + 1
        );
        assert!(
            !is_command_key("throw-space-0"),
            "throw-space-0 must not be recognized as a command key"
        );

        let default_bindings = Bindings::default();
        for command in default_bindings.commands.keys() {
            assert!(
                is_command_key(command),
                "default binding command `{command}` must satisfy is_command_key"
            );
        }
    }

    #[test]
    fn modifier_aliases_and_mod_fields_are_accepted_in_diagnostics() {
        let mut bindings = Bindings {
            settings: SettingsBindings {
                mod1: vec!["alt".into(), "ctrl".into(), "super".into(), "shift".into()],
                ..SettingsBindings::default()
            },
            ..Bindings::default()
        };
        bindings.commands.insert(
            "focus-cw".to_string(),
            CommandBinding::Key(KeyBinding {
                modifier: "Mod1".to_string(),
                key: "k".to_string(),
            }),
        );
        bindings.commands.insert(
            "focus-ccw".to_string(),
            CommandBinding::Key(KeyBinding {
                modifier: "super".to_string(),
                key: "j".to_string(),
            }),
        );
        bindings.commands.insert(
            "toggle-float".to_string(),
            CommandBinding::Key(KeyBinding {
                modifier: "mod1+shift".to_string(),
                key: "space".to_string(),
            }),
        );
        let diags = bindings.diagnostics();
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
    }

    #[test]
    fn a_modifier_key_outside_the_four_groups_is_no_binding() {
        let raw = BTreeMap::from([("mod5".to_owned(), RawValue::Sequence(Vec::new()))]);

        let bindings = Bindings::from_raw(&raw).expect("an unknown key is not an error");

        assert!(!is_binding_key("mod5"));
        assert_eq!(bindings, Bindings::default());
    }

    /// Saving `<Primary>k` on macOS stores `command`: the file names the platform's own
    /// modifier, so a restart rebinds the same chord instead of an unbound `<Primary>`.
    #[test]
    fn saving_primary_k_stores_command_on_macos() {
        let dir = tempfile::tempdir().expect("a temporary config tree");
        let path = dir.path().join("tessera.yml");
        let mut config = AppConfig::default();
        config
            .set_shortcut("focus-cw", "<Primary>k", PrimaryModifier::Command)
            .expect("the accelerator saves");
        crate::save_config(&path, &config).expect("the save writes the file");

        let (saved, diagnostics) = crate::load_config(&path).expect("the saved file reads back");
        assert!(
            diagnostics.is_empty(),
            "the saved file is clean: {diagnostics:?}"
        );
        let bindings = saved.bindings().expect("the bindings decode");
        let held = [bindings.mod3.clone(), bindings.mod4.clone()];
        assert!(
            held.contains(&Some(vec!["command".to_owned()])),
            "`<Primary>k` stores `command` in one flexible group: {held:?}"
        );
    }
}
