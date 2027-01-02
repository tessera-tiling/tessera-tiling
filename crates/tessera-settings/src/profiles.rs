// SPDX-License-Identifier: GPL-3.0-or-later
//! Context profiles as settings: a named set of conditions and the closed
//! overlay of base keys it changes while active.

use std::collections::BTreeMap;

use tessera_core::profiles::{Condition, OutputsCondition, ProfileName};

use crate::limits::unsigned_bounds;

/// Highest accepted `priority`; the lowest is 0, the default.
pub const PROFILE_PRIORITY_MAX: u8 = 100;

/// One entry of the `profiles` configuration list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    pub name: ProfileName,
    pub priority: u8,
    /// Every condition must hold.
    pub when: Vec<Condition>,
    pub set: ProfileOverlay,
}

impl Profile {
    /// Checks what the types cannot: the priority range, at least one
    /// condition, no empty condition and a consistent overlay.
    pub fn validate(&self) -> Result<(), InvalidProfileKind> {
        Self::checked_priority(self.priority.into())?;
        if self.when.is_empty() {
            return Err(InvalidProfileKind::NoCondition);
        }
        if let Some(empty) = self.when.iter().find_map(empty) {
            return Err(empty);
        }
        self.set.validate()
    }

    /// `value` as a priority, or the error with the accepted range.
    pub fn checked_priority(value: u64) -> Result<u8, InvalidProfileKind> {
        u8::try_from(value)
            .ok()
            .filter(|priority| *priority <= PROFILE_PRIORITY_MAX)
            .ok_or(InvalidProfileKind::NumberOutOfRange {
                key: "priority",
                min: 0,
                max: PROFILE_PRIORITY_MAX.into(),
                got: value,
            })
    }
}

/// Why `condition` can never hold.
fn empty(condition: &Condition) -> Option<InvalidProfileKind> {
    use OutputsCondition::{ConnectedAll, ConnectedAny};
    match condition {
        Condition::Outputs(ConnectedAll(names)) if names.is_empty() => {
            Some(InvalidProfileKind::Empty("connected-all"))
        }
        Condition::Outputs(ConnectedAny(names)) if names.is_empty() => {
            Some(InvalidProfileKind::Empty("connected-any"))
        }
        Condition::Time(time) if time.days.is_empty() => Some(InvalidProfileKind::Empty("days")),
        Condition::Time(time) if time.from == time.to => Some(InvalidProfileKind::SameTimes),
        _ => None,
    }
}

/// The base values a profile replaces while active; `None` and empty keep
/// the base value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProfileOverlay {
    /// The layout cycle.
    pub layouts: Option<Vec<String>>,
    /// Output storage key to layout key, custom layout key or `preset:<name>`.
    pub output_layouts: BTreeMap<String, String>,
    pub window_margins: Option<bool>,
    pub smart_window_margins: Option<bool>,
    pub window_margin_size: Option<u32>,
    pub screen_padding_top: Option<u32>,
    pub screen_padding_right: Option<u32>,
    pub screen_padding_bottom: Option<u32>,
    pub screen_padding_left: Option<u32>,
    pub window_max_count: Option<u32>,
    /// Window rule ids switched on.
    pub rules_enabled: Vec<String>,
    /// Window rule ids switched off.
    pub rules_disabled: Vec<String>,
}

impl ProfileOverlay {
    fn validate(&self) -> Result<(), InvalidProfileKind> {
        if self.layouts.as_ref().is_some_and(Vec::is_empty) {
            return Err(InvalidProfileKind::Empty(OverlayKey::Layouts.as_str()));
        }
        match self
            .rules_enabled
            .iter()
            .find(|id| self.rules_disabled.contains(id))
        {
            Some(id) => Err(InvalidProfileKind::RuleEnabledAndDisabled(id.clone())),
            None => Ok(()),
        }
    }
}

/// The closed set of keys a profile may set.
#[derive(Clone, Copy, Debug, Eq, PartialEq, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum OverlayKey {
    Layouts,
    OutputLayouts,
    WindowMargins,
    SmartWindowMargins,
    WindowMarginSize,
    ScreenPaddingTop,
    ScreenPaddingRight,
    ScreenPaddingBottom,
    ScreenPaddingLeft,
    WindowMaxCount,
    RulesEnabled,
    RulesDisabled,
}

impl OverlayKey {
    /// The key in its stored spelling, or the error naming the unknown key.
    pub fn parse(key: &str) -> Result<Self, InvalidProfileKind> {
        key.parse()
            .map_err(|_| InvalidProfileKind::UnknownOverlayKey(key.to_owned()))
    }

    pub fn as_str(self) -> &'static str {
        self.into()
    }

    /// Checks a number against the bounds of the base key of the same name.
    pub fn unsigned(self, value: u64) -> Result<u32, InvalidProfileKind> {
        let key = self.as_str();
        let (min, max) = unsigned_bounds(key).ok_or(InvalidProfileKind::NotANumber {
            key,
            got: value.to_string(),
        })?;
        u32::try_from(value)
            .ok()
            .filter(|value| (min..=max).contains(value))
            .ok_or(InvalidProfileKind::NumberOutOfRange {
                key,
                min,
                max,
                got: value,
            })
    }
}

/// Why a profile is invalid; an invalid profile never activates.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum InvalidProfileKind {
    #[error("no condition")]
    NoCondition,
    /// The list at this key has no entry.
    #[error("{0}: empty")]
    Empty(&'static str),
    #[error("from and to are the same time")]
    SameTimes,
    #[error("unknown overlay key {0}")]
    UnknownOverlayKey(String),
    #[error("{key}: expected a number, got {got}")]
    NotANumber { key: &'static str, got: String },
    #[error("{key}: expected a number in {min}..={max}, got {got}")]
    NumberOutOfRange {
        key: &'static str,
        min: u32,
        max: u32,
        got: u64,
    },
    #[error("rule {0} both enabled and disabled")]
    RuleEnabledAndDisabled(String),
}
