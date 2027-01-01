// SPDX-License-Identifier: GPL-3.0-or-later
//! The `profiles` list under [`PROFILES_KEY`]: each entry decoded into a
//! settings [`Profile`], and an active profile's overlay layered onto the file
//! configuration.
//!
//! The list itself stays in `AppConfig::extra`, so a save writes it back as
//! the user wrote it; an invalid entry is reported and ignored, never removed.

mod editor;
pub use editor::{ProfileEdit, UnknownField, profile_yaml, take_unknown};
use std::collections::BTreeSet;

use serde_json::{Map, Value};
use tessera_core::model::{IdentityField, RuleSelector};
use tessera_core::profiles::{
    Condition, InvalidProfileName, LocalMinute, NetworkCondition, OutputsCondition, ProfileName,
    TimeCondition, Weekday,
};
use tessera_settings::{InvalidProfileKind, OverlayKey, Profile, ProfileOverlay};

use crate::{AppConfig, ConfigDiagnostic, OUTPUT_LAYOUTS_KEY, PROFILES_KEY, RawValue};

/// Why one `profiles` entry is ignored.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("name {0}")]
    Name(#[from] InvalidProfileName),
    #[error("duplicate name")]
    DuplicateName,
    #[error(transparent)]
    Invalid(#[from] InvalidProfileKind),
    #[error("{0}: malformed")]
    Malformed(&'static str),
    #[error("{key}: expected a time, got {got}")]
    NotATime { key: &'static str, got: String },
    #[error("time has no {0}")]
    MissingTime(&'static str),
    #[error("days: expected a weekday, got {0}")]
    NotADay(String),
    #[error("unknown field {0}")]
    UnknownField(String),
}

impl AppConfig {
    /// The valid profiles in declaration order, and one diagnostic per
    /// ignored entry.
    #[must_use]
    pub fn profiles(&self) -> (Vec<Profile>, Vec<ConfigDiagnostic>) {
        match self.extra.get(PROFILES_KEY) {
            Some(raw) => decode_profiles(raw),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// This configuration with `overlay` in place of the base values it sets.
    ///
    /// The result is only for projection: CLI overrides still go on top of
    /// it, and the store keeps saving the file values.
    #[must_use]
    pub fn with_profile(&self, overlay: &ProfileOverlay) -> AppConfig {
        let mut config = self.clone();
        if let Some(keys) = &overlay.layouts {
            crate::codec::apply_layouts(keys.clone(), &mut config, &mut Vec::new());
        }
        if !overlay.output_layouts.is_empty() {
            let slot = config
                .extra
                .entry(OUTPUT_LAYOUTS_KEY.to_owned())
                .or_insert_with(|| RawValue::Mapping(Default::default()));
            if let RawValue::Mapping(entries) = slot {
                for (output, layout) in &overlay.output_layouts {
                    entries.insert(output.clone(), RawValue::String(layout.clone()));
                }
            }
        }
        macro_rules! overlay_fields {
            ($($field:ident),+) => {
                $(if let Some(value) = overlay.$field {
                    config.$field = value;
                })+
            };
        }
        overlay_fields!(
            window_margins,
            smart_window_margins,
            window_margin_size,
            screen_padding_top,
            screen_padding_right,
            screen_padding_bottom,
            screen_padding_left,
            window_max_count
        );
        let switch = |id: &str, enabled: &mut bool| {
            if overlay.rules_enabled.iter().any(|rule| rule == id) {
                *enabled = true;
            } else if overlay.rules_disabled.iter().any(|rule| rule == id) {
                *enabled = false;
            }
        };
        for bundle in &mut config.floating {
            switch(&bundle.bundle_id, &mut bundle.enabled);
        }
        let mut assignments = config.window_workspaces();
        for rule in &mut assignments {
            switch(&rule.id, &mut rule.enabled);
        }
        if assignments != config.window_workspaces() {
            config.set_window_workspaces(&assignments);
        }
        config
    }

    /// The document to write back while `overlay` is active: this in-memory
    /// configuration with every value the overlay sets put back to its value
    /// in `file`, the configuration the file held before the overlay.
    ///
    /// A value the session changed since (it no longer holds the profile's
    /// value) is a user choice and is kept, so only the profile stays out of
    /// the file.
    pub fn without_profile(&self, overlay: &ProfileOverlay, file: &AppConfig) -> AppConfig {
        let profiled = file.with_profile(overlay);
        let mut document = self.clone();
        if overlay.layouts.is_some()
            && self.layouts == profiled.layouts
            && self.unknown_layouts == profiled.unknown_layouts
        {
            document.layouts.clone_from(&file.layouts);
            document.unknown_layouts.clone_from(&file.unknown_layouts);
        }
        let output_layout =
            |config: &AppConfig, output: &str| match config.extra.get(OUTPUT_LAYOUTS_KEY) {
                Some(RawValue::Mapping(entries)) => entries.get(output).cloned(),
                _ => None,
            };
        for output in overlay.output_layouts.keys() {
            if output_layout(self, output) != output_layout(&profiled, output) {
                continue;
            }
            let Some(RawValue::Mapping(entries)) = document.extra.get_mut(OUTPUT_LAYOUTS_KEY)
            else {
                continue;
            };
            match output_layout(file, output) {
                Some(layout) => entries.insert(output.clone(), layout),
                None => entries.remove(output),
            };
            if entries.is_empty() && !file.extra.contains_key(OUTPUT_LAYOUTS_KEY) {
                document.extra.remove(OUTPUT_LAYOUTS_KEY);
            }
        }
        macro_rules! restore_fields {
            ($($field:ident),+) => {
                $(if overlay.$field.is_some() && self.$field == profiled.$field {
                    document.$field = file.$field;
                })+
            };
        }
        restore_fields!(
            window_margins,
            smart_window_margins,
            window_margin_size,
            screen_padding_top,
            screen_padding_right,
            screen_padding_bottom,
            screen_padding_left,
            window_max_count
        );
        let switched = |id: &str| {
            overlay
                .rules_enabled
                .iter()
                .chain(&overlay.rules_disabled)
                .any(|rule| rule == id)
        };
        for bundle in &mut document.floating {
            let enabled = |config: &AppConfig| {
                config
                    .floating
                    .iter()
                    .find(|other| other.bundle_id == bundle.bundle_id)
                    .map(|other| other.enabled)
            };
            if switched(&bundle.bundle_id)
                && Some(bundle.enabled) == enabled(&profiled)
                && let Some(base) = enabled(file)
            {
                bundle.enabled = base;
            }
        }
        if !overlay.rules_enabled.is_empty() || !overlay.rules_disabled.is_empty() {
            let enabled = |rules: &[tessera_core::rules::WorkspaceRule], id: &str| {
                rules
                    .iter()
                    .find(|rule| rule.id == id)
                    .map(|rule| rule.enabled)
            };
            let (base, profiled) = (file.window_workspaces(), profiled.window_workspaces());
            let current = document.window_workspaces();
            let mut assignments = current.clone();
            for rule in &mut assignments {
                if switched(&rule.id)
                    && Some(rule.enabled) == enabled(&profiled, &rule.id)
                    && let Some(base) = enabled(&base, &rule.id)
                {
                    rule.enabled = base;
                }
            }
            if assignments != current {
                document.set_window_workspaces(&assignments);
            }
        }
        document
    }
}

/// The load diagnostics of a stored `profiles` value.
pub(crate) fn diagnostics(raw: &RawValue) -> Vec<ConfigDiagnostic> {
    decode_profiles(raw).1
}

fn decode_profiles(raw: &RawValue) -> (Vec<Profile>, Vec<ConfigDiagnostic>) {
    // A value that is not a list is reported by the schema check of the key.
    let Ok(Value::Array(entries)) = serde_json::to_value(raw) else {
        return (Vec::new(), Vec::new());
    };
    let mut profiles: Vec<Profile> = Vec::new();
    let mut diagnostics = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let decoded = decode_profile(entry).and_then(|profile| {
            match profiles.iter().any(|seen| seen.name == profile.name) {
                true => Err(ProfileError::DuplicateName),
                false => Ok(profile),
            }
        });
        match decoded {
            Ok(profile) => profiles.push(profile),
            Err(error) => diagnostics.push(diagnostic(index, entry, &error)),
        }
    }
    (profiles, diagnostics)
}

fn diagnostic(index: usize, entry: &Value, error: &ProfileError) -> ConfigDiagnostic {
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let place = format!("{PROFILES_KEY}[{index}]");
    let (code, args) = told(error);
    let mut diagnostic = match error {
        ProfileError::Invalid(InvalidProfileKind::UnknownOverlayKey(key)) => {
            ConfigDiagnostic::new(code, format!("{place}.set.{key}"), key.clone())
        }
        other => ConfigDiagnostic::new(code, place, other.to_string()),
    };
    diagnostic.args.push(("name", name));
    diagnostic.args.extend(args);
    diagnostic
}

/// The message that tells `error` and its arguments. A value of the file is `got`, which a log
/// line leaves out.
fn told(error: &ProfileError) -> (&'static str, Vec<(&'static str, String)>) {
    use InvalidProfileKind as Kind;
    let key = |key: &str| ("key", key.to_owned());
    match error {
        ProfileError::Name(InvalidProfileName::Empty) => ("error-profile-name-empty", vec![]),
        ProfileError::Name(InvalidProfileName::TooLong { max }) => {
            ("error-profile-name-long", vec![("max", max.to_string())])
        }
        ProfileError::Name(InvalidProfileName::Character(got)) => (
            "error-profile-name-character",
            vec![("got", got.to_string())],
        ),
        ProfileError::DuplicateName => ("error-profile-name-taken", vec![]),
        ProfileError::Malformed(field) => ("error-profile-malformed", vec![key(field)]),
        ProfileError::UnknownField(field) => ("error-profile-unknown-field", vec![key(field)]),
        ProfileError::NotATime { key: field, got } => {
            ("error-profile-time", vec![key(field), ("got", got.clone())])
        }
        ProfileError::MissingTime(field) => ("error-profile-time-missing", vec![key(field)]),
        ProfileError::NotADay(got) => ("error-profile-day", vec![("got", got.clone())]),
        ProfileError::Invalid(kind) => match kind {
            Kind::NoCondition => ("error-profile-no-condition", vec![]),
            Kind::Empty(field) => ("error-profile-empty", vec![key(field)]),
            Kind::SameTimes => ("error-profile-same-times", vec![]),
            Kind::UnknownOverlayKey(field) => ("error-profile-overlay-key", vec![key(field)]),
            Kind::NotANumber { key: field, got } => (
                "error-profile-number",
                vec![key(field), ("got", got.clone())],
            ),
            Kind::NumberOutOfRange {
                key: field,
                min,
                max,
                got,
            } => (
                "error-profile-range",
                vec![
                    key(field),
                    ("min", min.to_string()),
                    ("max", max.to_string()),
                    ("got", got.to_string()),
                ],
            ),
            Kind::RuleEnabledAndDisabled(rule) => {
                ("error-profile-rule-twice", vec![("rule", rule.clone())])
            }
        },
    }
}

/// `value` as the file writes it. A list or a map stays out: it has no one value to correct.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(_) => "[…]".to_owned(),
        Value::Object(_) => "{…}".to_owned(),
        other => other.to_string(),
    }
}

fn decode_profile(entry: &Value) -> Result<Profile, ProfileError> {
    let fields = object(entry, "profile")?;
    if let Some(unknown) = fields
        .keys()
        .find(|key| !matches!(key.as_str(), "name" | "priority" | "when" | "set"))
    {
        return Err(ProfileError::UnknownField(unknown.clone()));
    }
    let name = match fields.get("name") {
        Some(value) => text(value, "name")?,
        None => String::new(),
    };
    let name = ProfileName::parse(&name)?;
    let priority = match fields.get("priority") {
        None => 0,
        Some(value) => Profile::checked_priority(whole_number(value, "priority")?)?,
    };
    let when = match fields.get("when") {
        Some(when) => conditions(object(when, "when")?)?,
        None => Vec::new(),
    };
    let set = match fields.get("set") {
        Some(set) => overlay(object(set, "set")?)?,
        None => ProfileOverlay::default(),
    };
    let profile = Profile {
        name,
        priority,
        when,
        set,
    };
    profile.validate()?;
    Ok(profile)
}

fn conditions(when: &Map<String, Value>) -> Result<Vec<Condition>, ProfileError> {
    let mut conditions = Vec::new();
    for (trigger, value) in when {
        match trigger.as_str() {
            "outputs" => {
                for (test, value) in object(value, "outputs")? {
                    conditions.push(Condition::Outputs(match test.as_str() {
                        "connected-all" => {
                            OutputsCondition::ConnectedAll(strings(value, "connected-all")?)
                        }
                        "connected-any" => {
                            OutputsCondition::ConnectedAny(strings(value, "connected-any")?)
                        }
                        "count-at-least" => {
                            OutputsCondition::CountAtLeast(count(value, "count-at-least")?)
                        }
                        "count-at-most" => {
                            OutputsCondition::CountAtMost(count(value, "count-at-most")?)
                        }
                        _ => return Err(ProfileError::UnknownField(test.clone())),
                    }));
                }
            }
            "time" => conditions.push(Condition::Time(time(object(value, "time")?)?)),
            "focused-app" => conditions.push(Condition::FocusedApp(selector(object(
                value,
                "focused-app",
            )?)?)),
            "network" => {
                for (test, value) in object(value, "network")? {
                    let field = match test.as_str() {
                        "ssid" => "ssid",
                        "interface" => "interface",
                        _ => return Err(ProfileError::UnknownField(test.clone())),
                    };
                    let pattern = text(value, field)?;
                    conditions.push(Condition::Network(match test.as_str() {
                        "ssid" => NetworkCondition::Ssid(pattern),
                        "interface" => NetworkCondition::Interface(pattern),
                        _ => return Err(ProfileError::UnknownField(test.clone())),
                    }));
                }
            }
            _ => return Err(ProfileError::UnknownField(trigger.clone())),
        }
    }
    Ok(conditions)
}

fn time(fields: &Map<String, Value>) -> Result<TimeCondition, ProfileError> {
    let days = match fields.get("days") {
        Some(days) => strings(days, "days")?
            .into_iter()
            .map(|day| day.parse().map_err(|_| ProfileError::NotADay(day)))
            .collect::<Result<BTreeSet<Weekday>, _>>()?,
        None => BTreeSet::new(),
    };
    let minute = |key: &'static str| {
        let value = fields.get(key).ok_or(ProfileError::MissingTime(key))?;
        value
            .as_str()
            .and_then(|hm| hm.split_once(':'))
            .and_then(|(h, m)| LocalMinute::from_hm(h.parse().ok()?, m.parse().ok()?))
            .ok_or_else(|| ProfileError::NotATime {
                key,
                got: written(value),
            })
    };
    Ok(TimeCondition {
        days,
        from: minute("from")?,
        to: minute("to")?,
    })
}

fn selector(fields: &Map<String, Value>) -> Result<RuleSelector, ProfileError> {
    // The stored field accepts both the rule spelling `app_id` and `app-id`.
    let field = fields
        .get("field")
        .and_then(Value::as_str)
        .map(|field| field.replace('-', "_"))
        .and_then(|field| {
            IdentityField::ALL
                .iter()
                .copied()
                .find(|known| known.as_str() == field)
        })
        .ok_or(ProfileError::Malformed("focused-app"))?;
    let pattern = text(
        fields
            .get("pattern")
            .ok_or(ProfileError::Malformed("focused-app"))?,
        "focused-app",
    )?;
    Ok(RuleSelector::new(field, pattern))
}

fn overlay(set: &Map<String, Value>) -> Result<ProfileOverlay, ProfileError> {
    let mut overlay = ProfileOverlay::default();
    for (key, value) in set {
        let key = OverlayKey::parse(key)?;
        let field = key.as_str();
        let number =
            || -> Result<u32, ProfileError> { Ok(key.unsigned(whole_number(value, field)?)?) };
        let flag = || value.as_bool().ok_or(ProfileError::Malformed(field));
        match key {
            OverlayKey::Layouts => overlay.layouts = Some(strings(value, field)?),
            OverlayKey::OutputLayouts => {
                for (output, layout) in object(value, field)? {
                    overlay
                        .output_layouts
                        .insert(output.clone(), text(layout, field)?);
                }
            }
            OverlayKey::WindowMargins => overlay.window_margins = Some(flag()?),
            OverlayKey::SmartWindowMargins => overlay.smart_window_margins = Some(flag()?),
            OverlayKey::WindowMarginSize => overlay.window_margin_size = Some(number()?),
            OverlayKey::ScreenPaddingTop => overlay.screen_padding_top = Some(number()?),
            OverlayKey::ScreenPaddingRight => overlay.screen_padding_right = Some(number()?),
            OverlayKey::ScreenPaddingBottom => overlay.screen_padding_bottom = Some(number()?),
            OverlayKey::ScreenPaddingLeft => overlay.screen_padding_left = Some(number()?),
            OverlayKey::WindowMaxCount => overlay.window_max_count = Some(number()?),
            OverlayKey::RulesEnabled => overlay.rules_enabled = strings(value, field)?,
            OverlayKey::RulesDisabled => overlay.rules_disabled = strings(value, field)?,
        }
    }
    Ok(overlay)
}

fn object<'a>(
    value: &'a Value,
    field: &'static str,
) -> Result<&'a Map<String, Value>, ProfileError> {
    value.as_object().ok_or(ProfileError::Malformed(field))
}

fn text(value: &Value, field: &'static str) -> Result<String, ProfileError> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or(ProfileError::Malformed(field))
}

fn strings(value: &Value, field: &'static str) -> Result<Vec<String>, ProfileError> {
    value
        .as_array()
        .ok_or(ProfileError::Malformed(field))?
        .iter()
        .map(|item| text(item, field))
        .collect()
}

fn whole_number(value: &Value, key: &'static str) -> Result<u64, InvalidProfileKind> {
    value
        .as_u64()
        .ok_or_else(|| InvalidProfileKind::NotANumber {
            key,
            got: written(value),
        })
}

fn count(value: &Value, key: &'static str) -> Result<u32, ProfileError> {
    let number = whole_number(value, key)?;
    let count = u32::try_from(number).map_err(|_| InvalidProfileKind::NumberOutOfRange {
        key,
        min: 0,
        max: u32::MAX,
        got: number,
    })?;
    Ok(count)
}
