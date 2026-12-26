// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut accessors of [`AppConfig`]: reading, setting and resetting the
//! binding of one action.

use std::collections::BTreeMap;

use tessera_core::actions::chord::{ModifierGroup, PrimaryModifier, parse_shortcut_accelerator};
use tessera_core::actions::keys::neutral_key;
use tessera_settings::shortcuts::{CommandBinding, KeyBinding};

use crate::error::InvalidReason;
use crate::{AppConfig, ConfigError, RawValue};

use super::{
    Bindings, ShortcutError, Slot, command_from_raw, command_to_raw, is_binding_key, is_command_key,
};

const SESSIONS: &str = "session-shortcuts";

fn session_chord(value: &str, primary: PrimaryModifier) -> Result<super::Chord, ShortcutError> {
    let (key, names) = parse_shortcut_accelerator(value, primary)
        .map_err(|_| ShortcutError::InvalidAccelerator)?;
    let groups: std::collections::BTreeSet<_> = names
        .iter()
        .filter_map(|name| name.parse::<ModifierGroup>().ok())
        .collect();
    if !groups.iter().any(|group| *group != ModifierGroup::Shift) {
        return Err(ShortcutError::InvalidAccelerator);
    }
    Ok((groups, neutral_key(&key)))
}

impl AppConfig {
    /// Stored layout shortcuts that have no corresponding selection command.
    pub fn unknown_layout_shortcuts(&self) -> impl Iterator<Item = &str> {
        use tessera_core::actions::{ids, layout_selection_layout};

        self.extra.keys().map(String::as_str).filter(|key| {
            key.starts_with(ids::SELECT_LAYOUT_PREFIX)
                && key.ends_with(ids::SELECT_LAYOUT_SUFFIX)
                && is_command_key(key)
                && layout_selection_layout(key).is_none()
        })
    }

    /// Transfer an existing chord without releasing it to a yielded default.
    pub fn move_session_shortcut(&mut self, from: &str, to: Option<&str>) {
        if let Some(RawValue::Mapping(slots)) = self.extra.get_mut(SESSIONS)
            && let Some(keys) = slots.remove(from)
            && let Some(to) = to
        {
            slots.insert(to.to_owned(), keys);
        }
    }

    pub fn session_shortcuts(&self) -> BTreeMap<String, String> {
        let Some(RawValue::Mapping(values)) = self.extra.get(SESSIONS) else {
            return BTreeMap::new();
        };
        values
            .iter()
            .filter_map(|(name, value)| match value {
                RawValue::String(s)
                    if tessera_core::saved_session::SessionName::new(name.as_str()).is_ok() =>
                {
                    Some((name.clone(), s.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn check_session_owner(
        &self,
        except: Option<&str>,
        chord: &super::Chord,
        primary: PrimaryModifier,
    ) -> Result<(), ShortcutError> {
        if let Some((name, _)) = self.session_shortcuts().into_iter().find(|(name, s)| {
            Some(name.as_str()) != except && session_chord(s, primary).ok().as_ref() == Some(chord)
        }) {
            return Err(ShortcutError::DuplicateChord {
                command: format!("session:{name}"),
            });
        }
        Ok(())
    }

    /// # Errors
    /// An invalid combination or a chord already held by a session or command.
    pub fn set_session_shortcut(
        &mut self,
        name: &str,
        value: &str,
        primary: PrimaryModifier,
    ) -> Result<(), ShortcutError> {
        let mut slots = self.session_shortcuts();
        if value.is_empty() {
            slots.remove(name);
        } else {
            let chord = session_chord(value, primary)?;
            let bindings = self.bindings().map_err(ShortcutError::Config)?;
            if let Some(command) = bindings.commands_holding(&chord).next() {
                return Err(ShortcutError::DuplicateChord {
                    command: command.clone(),
                });
            }
            self.check_session_owner(Some(name), &chord, primary)?;
            let value = value.replace("<Primary>", &format!("<{}>", primary.name()));
            slots.insert(name.into(), value);
        }
        self.extra.insert(
            SESSIONS.into(),
            RawValue::Mapping(
                slots
                    .into_iter()
                    .map(|(k, v)| (k, RawValue::String(v)))
                    .collect(),
            ),
        );
        Ok(())
    }

    /// Effective bindings. A command override replaces the entire default;
    /// missing fields are not filled from the default command.
    pub fn bindings(&self) -> Result<Bindings, ConfigError> {
        let mut bindings = Bindings::from_raw(&self.extra)?;
        // A shortcut saved before an upgrade owns its chord ahead of a new default.
        let held = self
            .session_shortcuts()
            .into_values()
            .filter_map(|value| session_chord(&value, PrimaryModifier::Control).ok())
            .collect::<Vec<_>>();
        for chord in held {
            let defaults = bindings
                .commands_holding(&chord)
                .filter(|id| !self.extra.contains_key(*id))
                .cloned()
                .collect::<Vec<_>>();
            for id in defaults {
                bindings.yielded.insert(id.clone());
                bindings.commands.insert(id, CommandBinding::Disabled);
            }
        }
        Ok(bindings)
    }

    /// Transactional binding update that preserves unrelated extensions.
    pub fn set_bindings(&mut self, bindings: &Bindings) -> Result<(), ConfigError> {
        // A stored value the typed view cannot decode is not a removed binding.
        let undecodable = |key: &str, extra: &BTreeMap<String, RawValue>| {
            extra
                .get(key)
                .is_some_and(|value| command_from_raw(value, key).is_err())
        };
        if let Some(command) = Bindings::default().commands.keys().find(|command| {
            !bindings.commands.contains_key(*command) && !undecodable(command, &self.extra)
        }) {
            return Err(InvalidReason::DefaultBindingRemoved.at(command));
        }
        let mut values = BTreeMap::new();
        for (slot, modifiers) in bindings.modifier_groups() {
            if let Some(modifiers) = modifiers {
                values.insert(
                    slot.name().into(),
                    RawValue::Sequence(modifiers.iter().cloned().map(RawValue::String).collect()),
                );
            }
        }
        for (command, binding) in &bindings.commands {
            if !is_command_key(command) {
                return Err(InvalidReason::UnknownCommand.at(command));
            }
            if bindings.yielded.contains(command) && *binding == CommandBinding::Disabled {
                continue;
            }
            values.insert(
                command.clone(),
                command_to_raw(binding, bindings.extra.get(command))?,
            );
        }
        let proposed = Bindings::from_raw(&values)?;
        let previous = Bindings::from_raw(&self.extra).ok();
        let chord_for = |bindings: &Bindings, command: &str| match bindings.commands.get(command) {
            Some(CommandBinding::Key(binding)) => bindings.resolved_chord(binding),
            Some(CommandBinding::Disabled) | None => None,
        };
        for (first_command, first_binding) in &proposed.commands {
            let CommandBinding::Key(first_binding) = first_binding else {
                continue;
            };
            let Some(first_chord) = proposed.resolved_chord(first_binding) else {
                continue;
            };
            for second_command in proposed
                .commands_holding(&first_chord)
                .filter(|command| *command > first_command)
            {
                let was_already_duplicated = previous.as_ref().is_some_and(|previous| {
                    chord_for(previous, first_command).as_ref() == Some(&first_chord)
                        && chord_for(previous, second_command).as_ref() == Some(&first_chord)
                });
                if !was_already_duplicated {
                    return Err(InvalidReason::DuplicateChord.at(second_command));
                }
            }
        }
        // Undecodable command entries the caller did not replace are kept verbatim.
        let extra = &self.extra;
        let keep: Vec<String> = extra
            .keys()
            .filter(|key| {
                is_command_key(key) && !values.contains_key(*key) && undecodable(key, extra)
            })
            .cloned()
            .collect();
        self.extra
            .retain(|key, _| !is_binding_key(key) || keep.contains(key));
        self.extra.extend(values);
        Ok(())
    }

    /// Binds `command` to `accelerator` (`<Control><Alt>k`), or disables it when
    /// the accelerator is blank. Other bindings and extensions are kept.
    pub fn set_shortcut(
        &mut self,
        command: &str,
        accelerator: &str,
        primary: PrimaryModifier,
    ) -> Result<(), ShortcutError> {
        let mut bindings = self.bindings().map_err(ShortcutError::Config)?;
        let replacement = if accelerator.trim().is_empty() {
            CommandBinding::Disabled
        } else {
            let (key, modifier_names) = parse_shortcut_accelerator(accelerator, primary)
                .map_err(|_| ShortcutError::InvalidAccelerator)?;
            let requested_modifiers = modifier_names
                .iter()
                .filter_map(|name| name.parse::<ModifierGroup>().ok())
                .collect();
            let chord = (requested_modifiers, neutral_key(&key));
            self.check_session_owner(None, &chord, primary)?;
            if let Some(holder) = bindings
                .commands_holding(&chord)
                .find(|holder| *holder != command)
            {
                return Err(ShortcutError::DuplicateChord {
                    command: holder.clone(),
                });
            }
            let mut file_modifiers = modifier_names;
            for name in &mut file_modifiers {
                let file_name = tessera_core::actions::keys::BaseModifier::from_alias(name)
                    .expect("accelerator modifier is a base modifier")
                    .name();
                name.clear();
                name.push_str(file_name);
            }
            let slot = bindings.modifier_group_for_shortcut(command, &file_modifiers)?;
            if matches!(slot, Slot::Mod3 | Slot::Mod4) {
                bindings.set_slot(slot, file_modifiers);
            }
            CommandBinding::Key(KeyBinding {
                modifier: slot.name().to_owned(),
                key,
            })
        };
        bindings.yielded.remove(command);
        bindings.commands.insert(command.to_owned(), replacement);
        self.set_bindings(&bindings).map_err(ShortcutError::Config)
    }
}
