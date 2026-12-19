// SPDX-License-Identifier: GPL-3.0-or-later
//! The one chord grammar: modifier groups, `modifier+key` and `<Primary>` accelerator parsing.
//!
//! Preferences, the configuration and every backend read chords through this module and the key
//! table in [`keys`], so a chord accepted in one place has one canonical spelling in all of them.

use std::str::FromStr;

use super::keys::{self, BaseModifier, neutral_key, types_text};

/// One modifier group of a configured chord, in protocol-neutral spelling.
///
/// `Mod1`..`Mod4` are the user-defined groups; the resolution to
/// real modifiers is done by the consumer.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ModifierGroup {
    Mod1,
    Mod2,
    Mod3,
    Mod4,
    Shift,
    Control,
    Alt,
    Super,
}

impl ModifierGroup {
    /// The base modifier the group stands for: `mod1` is Alt and `mod4` is Super under the
    /// default keymap. `mod2` and `mod3` stand for no base modifier.
    #[must_use]
    pub const fn base(self) -> Option<BaseModifier> {
        match self {
            Self::Shift => Some(BaseModifier::Shift),
            Self::Control => Some(BaseModifier::Control),
            Self::Alt | Self::Mod1 => Some(BaseModifier::Alt),
            Self::Super | Self::Mod4 => Some(BaseModifier::Super),
            Self::Mod2 | Self::Mod3 => None,
        }
    }
}

/// The text names none of the modifier groups.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("unknown modifier group")]
pub struct UnknownModifierGroup;

impl FromStr for ModifierGroup {
    type Err = UnknownModifierGroup;

    /// Reads a base modifier by any alias (`ctrl`, `option`, `super`, `meta`) or a user-defined
    /// group (`mod1`..`mod4`), whatever the case.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        if name.eq_ignore_ascii_case("meta") {
            return Ok(Self::Super);
        }
        if let Some(base) = BaseModifier::from_alias(name) {
            return Ok(match base {
                BaseModifier::Shift => Self::Shift,
                BaseModifier::Control => Self::Control,
                BaseModifier::Alt => Self::Alt,
                BaseModifier::Super => Self::Super,
            });
        }
        [Self::Mod1, Self::Mod2, Self::Mod3, Self::Mod4]
            .into_iter()
            .zip(["mod1", "mod2", "mod3", "mod4"])
            .find_map(|(group, spelling)| spelling.eq_ignore_ascii_case(name).then_some(group))
            .ok_or(UnknownModifierGroup)
    }
}

/// A configured chord split into modifier groups and a neutral key name.
///
/// The key name is lowercase and neutral (`return`, `escape`, `comma`), not
/// an X11 keysym: backends translate it into their protocol spelling.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedChord {
    pub groups: Vec<ModifierGroup>,
    pub key: String,
}

/// A shortcut chord is malformed or names a value outside the shared vocabulary.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChordError {
    #[error("missing modifier: {0}")]
    MissingModifier(String),
    #[error("unknown modifier: {0}")]
    UnknownModifier(String),
    #[error("duplicate modifier: {0}")]
    DuplicateModifier(String),
    #[error("unknown key: {0}")]
    UnknownKey(String),
}

/// Parses a stored binding (`modifier` groups joined by `+`, and a `key`) into modifier groups
/// and a normalized key name. An unmodified key is refused.
///
/// # Errors
/// Returns the [`ChordError`] naming the part that failed.
pub fn parse_binding(modifier: &str, key: &str) -> Result<ParsedChord, ChordError> {
    parse_chord_parts(modifier, key, false, false)
}

/// Parses the shared `modifier+key` spelling. Unmodified non-text keys are valid.
///
/// # Errors
/// Returns the [`ChordError`] naming the part that failed.
pub fn parse_shortcut_chord(value: &str) -> Result<ParsedChord, ChordError> {
    if value.trim().is_empty() {
        return Err(ChordError::MissingModifier(String::new()));
    }
    let (modifier, key) = value.rsplit_once('+').unwrap_or(("", value));
    parse_chord_parts(modifier, key, true, true)
}

fn parse_chord_parts(
    modifier: &str,
    key: &str,
    allow_unmodified: bool,
    require_canonical_key: bool,
) -> Result<ParsedChord, ChordError> {
    let key = key.trim();
    if key.is_empty() {
        return Err(ChordError::UnknownKey(String::new()));
    }
    if require_canonical_key && ModifierGroup::from_str(key).is_ok() {
        return Err(ChordError::UnknownKey(String::new()));
    }
    let normalized_key = if require_canonical_key {
        keys::accelerator_key(key)
            .map(|_| neutral_key(key))
            .ok_or_else(|| ChordError::UnknownKey(key.to_ascii_lowercase()))?
    } else {
        neutral_key(key)
    };
    if modifier.trim().is_empty() {
        if allow_unmodified && !types_text(&normalized_key) {
            return Ok(ParsedChord {
                groups: Vec::new(),
                key: normalized_key,
            });
        }
        return Err(ChordError::MissingModifier(normalized_key));
    }

    let mut groups = Vec::new();
    for part in modifier.split('+') {
        let part = part.trim();
        if part.is_empty() {
            return Err(ChordError::UnknownModifier(String::new()));
        }
        let group = part
            .parse::<ModifierGroup>()
            .map_err(|_| ChordError::UnknownModifier(part.to_ascii_lowercase()))?;
        if groups.contains(&group) {
            return Err(ChordError::DuplicateModifier(
                modifier_name(group).to_owned(),
            ));
        }
        groups.push(group);
    }
    Ok(ParsedChord {
        groups,
        key: normalized_key,
    })
}

const fn modifier_name(group: ModifierGroup) -> &'static str {
    match group {
        ModifierGroup::Mod1 => "mod1",
        ModifierGroup::Mod2 => "mod2",
        ModifierGroup::Mod3 => "mod3",
        ModifierGroup::Mod4 => "mod4",
        ModifierGroup::Shift => "shift",
        ModifierGroup::Control => "control",
        ModifierGroup::Alt => "alt",
        ModifierGroup::Super => "super",
    }
}

/// The modifier `<Primary>` stands for: the main shortcut key of the platform that
/// runs Tessera. The caller names it; this crate knows no platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PrimaryModifier {
    /// Control: every platform but macOS.
    Control,
    /// Command: macOS, where every GTK `<Primary>` accelerator reads as Cmd.
    Command,
}

impl PrimaryModifier {
    /// The configuration's name of the modifier group.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Control => BaseModifier::Control.name(),
            Self::Command => BaseModifier::Super.name(),
        }
    }
}

/// The accelerator is not a list of `<Modifier>` parts followed by one key,
/// in the spelling the preferences use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("shortcut accelerator is not a list of modifiers followed by one key")]
pub struct InvalidAccelerator;

/// Splits an accelerator such as `<Control><Alt>k` into the configuration's
/// modifier group names and the neutral key name. The one validator of the
/// accelerator syntax: the preferences check typed text with it too.
///
/// # Errors
/// [`InvalidAccelerator`] when the text is not modifiers followed by one key.
pub fn parse_shortcut_accelerator(
    accelerator: &str,
    primary: PrimaryModifier,
) -> Result<(String, Vec<String>), InvalidAccelerator> {
    let invalid = || InvalidAccelerator;
    let mut remainder = accelerator;
    let mut modifiers = Vec::new();
    while let Some(after_open) = remainder.strip_prefix('<') {
        let (modifier, after_close) = after_open.split_once('>').ok_or_else(invalid)?;
        let name = accelerator_modifier(modifier, primary)
            .ok_or_else(invalid)?
            .name();
        if modifiers.iter().any(|present| present == name) {
            return Err(invalid());
        }
        modifiers.push(name.to_owned());
        remainder = after_close;
    }
    if modifiers.is_empty() || remainder.is_empty() || remainder.contains(['<', '>', ' ']) {
        return Err(invalid());
    }
    let key = keys::accelerator_key(remainder).ok_or_else(invalid)?;
    if modifiers.len() == 1 && modifiers[0] == BaseModifier::Shift.name() && types_text(&key) {
        return Err(invalid());
    }
    Ok((key, modifiers))
}

/// The base modifier one `<Modifier>` part of an accelerator names.
fn accelerator_modifier(part: &str, primary: PrimaryModifier) -> Option<BaseModifier> {
    if part.eq_ignore_ascii_case("primary") {
        return Some(match primary {
            PrimaryModifier::Control => BaseModifier::Control,
            PrimaryModifier::Command => BaseModifier::Super,
        });
    }
    part.parse::<ModifierGroup>().ok()?.base()
}

/// How [`ChordError`] spells a base modifier: `alt` and `super`, not the platform names.
#[must_use]
pub const fn chord_modifier_name(modifier: BaseModifier) -> &'static str {
    match modifier {
        BaseModifier::Shift => "shift",
        BaseModifier::Control => "control",
        BaseModifier::Alt => "alt",
        BaseModifier::Super => "super",
    }
}

/// Names the token of a refused accelerator that failed, in the chord grammar's error type.
///
/// Call it for an accelerator [`parse_shortcut_accelerator`] refused.
#[must_use]
pub fn accelerator_error(accelerator: &str, primary: PrimaryModifier) -> ChordError {
    let mut remainder = accelerator;
    let mut seen = Vec::new();
    while let Some(after_open) = remainder.strip_prefix('<') {
        let Some((part, after_close)) = after_open.split_once('>') else {
            return ChordError::UnknownModifier(format!("<{after_open}"));
        };
        let Some(base) = accelerator_modifier(part, primary) else {
            return ChordError::UnknownModifier(part.to_ascii_lowercase());
        };
        if seen.contains(&base) {
            return ChordError::DuplicateModifier(chord_modifier_name(base).to_owned());
        }
        seen.push(base);
        remainder = after_close;
    }
    ChordError::UnknownKey(remainder.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_key_agrees_with_accelerator_key_for_aliases() {
        for alias in [
            "enter", "return", "esc", "escape", "comma", "period", "minus", "pageup",
        ] {
            assert_eq!(
                neutral_key(alias),
                keys::accelerator_key(alias).unwrap().to_ascii_lowercase(),
                "{alias}"
            );
        }
        assert_eq!(neutral_key("ENTER"), "return");
        assert_eq!(neutral_key(" , "), "comma");
        assert_eq!(neutral_key("pageup"), "page_up");
    }

    #[test]
    fn primary_is_the_modifier_the_caller_names() {
        let (_, modifiers) = parse_shortcut_accelerator("<Primary>j", PrimaryModifier::Command)
            .expect("accelerator");
        assert_eq!(modifiers, [PrimaryModifier::Command.name()]);
    }

    #[test]
    fn modifier_groups_parse_every_alias_in_any_case() {
        for (alias, want) in [
            ("mod1", ModifierGroup::Mod1),
            ("MOD4", ModifierGroup::Mod4),
            ("shift", ModifierGroup::Shift),
            ("ctrl", ModifierGroup::Control),
            ("Control", ModifierGroup::Control),
            ("option", ModifierGroup::Alt),
            ("alt", ModifierGroup::Alt),
            ("command", ModifierGroup::Super),
            ("SUPER", ModifierGroup::Super),
        ] {
            assert_eq!(alias.parse::<ModifierGroup>(), Ok(want), "{alias}");
        }
        assert_eq!("meta".parse::<ModifierGroup>(), Ok(ModifierGroup::Super));
    }
}
