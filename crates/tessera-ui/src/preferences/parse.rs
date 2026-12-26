// SPDX-License-Identifier: GPL-3.0-or-later
//! Validation of the text a preferences window reads: numbers, shortcuts and
//! rule lists. Invalid input is rejected with a localized message.

use tessera_i18n::Localizer;

use super::{FloatingPaneModel, LengthUnit, Margins, RuleFields, SessionTerms};

/// Catalog id of the unit of lengths the session `terms` name.
#[must_use]
pub const fn length_unit_message_on(terms: SessionTerms) -> tessera_i18n::Message {
    match terms.length_unit {
        LengthUnit::Points => tessera_i18n::ids::UI_UNIT_POINTS,
        LengthUnit::Pixels => tessera_i18n::ids::UI_UNIT_PIXELS,
    }
}

/// A whole-number preference field with its own label and rejection message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumericField {
    Padding,
    MainPaneCount,
    MainPaneRatio,
    SmallWindowThreshold,
}

impl NumericField {
    /// Every numeric field, in display order.
    pub const ALL: [Self; 4] = [
        Self::Padding,
        Self::MainPaneCount,
        Self::MainPaneRatio,
        Self::SmallWindowThreshold,
    ];

    /// Catalog id with the field label.
    pub fn label_id(self) -> tessera_i18n::Message {
        match self {
            Self::Padding => tessera_i18n::ids::UI_LABEL_PADDING,
            Self::MainPaneCount => tessera_i18n::ids::UI_LABEL_MAIN_PANE_COUNT,
            Self::MainPaneRatio => tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO,
            Self::SmallWindowThreshold => tessera_i18n::ids::UI_LABEL_SMALL_WINDOW_THRESHOLD,
        }
    }

    /// Catalog id with the explanation shown under the label, when it has one.
    pub fn tooltip_id(self) -> Option<&'static str> {
        match self {
            Self::SmallWindowThreshold => Some("ui-tooltip-small-window-threshold"),
            Self::Padding | Self::MainPaneCount | Self::MainPaneRatio => None,
        }
    }

    /// Catalog id with the unit written after the field, when it has one.
    pub fn unit_message(self, terms: SessionTerms) -> Option<tessera_i18n::Message> {
        match self {
            Self::Padding | Self::SmallWindowThreshold => Some(length_unit_message_on(terms)),
            Self::MainPaneCount | Self::MainPaneRatio => None,
        }
    }

    /// Catalog id with the localized rejection message.
    pub fn error_message(self) -> tessera_i18n::Message {
        match self {
            Self::Padding => tessera_i18n::ids::ERROR_UI_PADDING_INVALID,
            Self::MainPaneCount => tessera_i18n::ids::ERROR_UI_MAIN_PANE_COUNT_INVALID,
            Self::MainPaneRatio => tessera_i18n::ids::ERROR_UI_MAIN_PANE_RATIO_INVALID,
            Self::SmallWindowThreshold => {
                tessera_i18n::ids::ERROR_UI_SMALL_WINDOW_THRESHOLD_INVALID
            }
        }
    }

    /// The rejection of this field: its message, with the range it accepts.
    pub fn error(self) -> FieldError {
        FieldError {
            message: self.error_message(),
            range: Some(self.bounds()),
        }
    }

    /// Inclusive range accepted for this field: the `CONFIG_KEYS` bounds of
    /// its key, except the main pane fields, which are per-layout options
    /// outside `CONFIG_KEYS`.
    pub fn bounds(self) -> (u32, u32) {
        match self {
            Self::Padding => key_bounds("screen-padding-top"),
            Self::MainPaneCount => tessera_settings::limits::MAIN_PANE_COUNT_BOUNDS,
            Self::MainPaneRatio => tessera_settings::limits::MAIN_PANE_RATIO_BOUNDS,
            Self::SmallWindowThreshold => key_bounds("small-window-size"),
        }
    }
}

/// The inclusive bounds `CONFIG_KEYS` declares for the unsigned-integer `key`:
/// the HUD duration range for `hud-duration-ms`, the full range for the rest.
pub fn key_bounds(key: &str) -> (u32, u32) {
    tessera_settings::unsigned_bounds(key).unwrap_or(tessera_settings::UNSIGNED_FULL_RANGE)
}

/// A rejected field value: the catalog id of the message the window shows, and the range a
/// numeric field accepts (its `min` and `max`). The text is rendered where it is shown, in that
/// window's locale.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{}", .message.as_str())]
pub struct FieldError {
    pub message: tessera_i18n::Message,
    range: Option<(u32, u32)>,
}

impl FieldError {
    #[must_use]
    pub const fn new(message: tessera_i18n::Message) -> Self {
        Self {
            message,
            range: None,
        }
    }

    /// Renders the rejection in the localizer's locale.
    #[must_use]
    pub fn text(&self, localizer: &Localizer) -> String {
        match self.range {
            Some((min, max)) => localizer.text_with_pairs(
                self.message.as_str(),
                &[("min", min.to_string()), ("max", max.to_string())],
            ),
            None => localizer.text(self.message.as_str()),
        }
    }
}

/// Parses one numeric field, returning the rejection.
pub fn parse_numeric(field: NumericField, text: &str) -> Result<u32, FieldError> {
    parse_bounded(text, field.bounds()).ok_or_else(|| field.error())
}

/// Validates an accelerator with the configuration's grammar and returns it normalized
/// (`<Primary>t` becomes what `primary` names), a form the tray parser accepts.
pub fn parse_shortcut(
    text: &str,
    primary: tessera_core::actions::chord::PrimaryModifier,
) -> Result<String, FieldError> {
    let (key, modifiers) =
        tessera_core::actions::chord::parse_shortcut_accelerator(text.trim(), primary).map_err(
            |_| FieldError::new(tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID),
        )?;
    let mut out = String::new();
    for modifier in &modifiers {
        let Some(modifier) = tessera_core::actions::keys::BaseModifier::from_alias(modifier) else {
            return Err(FieldError::new(
                tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID,
            ));
        };
        out.push_str(match modifier {
            tessera_core::actions::keys::BaseModifier::Alt => "<Alt>",
            tessera_core::actions::keys::BaseModifier::Shift => "<Shift>",
            tessera_core::actions::keys::BaseModifier::Control => "<Control>",
            tessera_core::actions::keys::BaseModifier::Super => "<Super>",
        });
    }
    out.push_str(&key);
    Ok(out)
}

/// The trimmed parts of a comma-separated field, empty ones included.
///
/// The one splitter of the rule fields: [`parse_rule_list`] refuses an empty
/// part, and the Layouts title fields drop it.
pub fn comma_separated(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim)
}

/// `\` before `\`, `;`, `|` and `,`: the one escape of the one-line list fields,
/// so a window title may contain the separators ([`split_unescaped`] undoes it).
pub fn escape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_escaped_field(text, &mut out);
    out
}

fn push_escaped_field(text: &str, out: &mut String) {
    for c in text.chars() {
        if matches!(c, '\\' | ';' | '|' | ',') {
            out.push('\\');
        }
        out.push(c);
    }
}

/// The trimmed parts of `text` split at every `sep` that is not escaped, still
/// escaped (split nested fields first, [`unescape_field`] last). Text without
/// a backslash splits exactly like `str::split`.
pub fn split_unescaped(text: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut escaped) = (0, false);
    for (at, c) in text.char_indices() {
        match (escaped, c) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, c) if c == sep => {
                parts.push(text[start..at].trim());
                start = at + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// Drops the escape of `\`, `;`, `|` and `,`; a backslash before anything else
/// stays literal, so a typed `C:\dir` keeps its backslash.
pub fn unescape_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some('\\' | ';' | '|' | ',')) => out.extend(chars.next()),
            _ => out.push(c),
        }
    }
    out
}

/// Validates a comma-separated window class pattern list and returns its
/// patterns, trimmed. A blank field is the empty list.
pub fn parse_rule_list(text: &str) -> Result<Vec<String>, FieldError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    comma_separated(text)
        .map(|rule| {
            if rule.is_empty() {
                Err(FieldError::new(
                    tessera_i18n::ids::ERROR_UI_WINDOW_RULE_INVALID,
                ))
            } else {
                Ok(rule.to_owned())
            }
        })
        .collect()
}

/// Parses a whole number inside the inclusive `bounds`, or returns `None`.
///
/// Digits only: signs, spaces inside the number, and decimals are rejected so
/// a half-typed value never reaches the configuration layer.
pub fn parse_bounded(text: &str, bounds: (u32, u32)) -> Option<u32> {
    let trimmed = text.trim();

    if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let value = trimmed.parse::<u32>().ok()?;

    (value >= bounds.0 && value <= bounds.1).then_some(value)
}

/// Parses a window resize interval typed by the reader, in percent.
///
/// Fractions are kept exactly as typed (the configuration preserves them);
/// non-finite values, exponents, signs, and anything outside
/// the `window-resize-step` bounds of `CONFIG_KEYS` are rejected so a half-typed value never
/// reaches the configuration layer.
pub fn parse_resize_step(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let mut parts = trimmed.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();

    let digits_only = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || !digits_only(whole)
        || fraction.is_some_and(|part| part.is_empty() || !digits_only(part))
    {
        return None;
    }

    let value = trimmed.parse::<f64>().ok()?;
    let (min, max) = (
        tessera_settings::WINDOW_RESIZE_STEP_MIN,
        tessera_settings::WINDOW_RESIZE_STEP_MAX,
    );
    (value.is_finite() && value >= min && value <= max).then_some(value)
}

/// Four-sided margin that a uniform window margin setting produces.
pub fn uniform_margins(enabled: bool, size: u32) -> Margins {
    let size = if enabled { size } else { 0 };

    Margins {
        top: size,
        right: size,
        bottom: size,
        left: size,
    }
}

/// The single value of `padding` when all four sides agree.
///
/// The configuration stores one screen padding, so only equal sides can be saved.
pub fn uniform_padding(padding: Margins) -> Option<u32> {
    (padding.top == padding.right && padding.top == padding.bottom && padding.top == padding.left)
        .then_some(padding.top)
}

/// Rule fields that persist the floating table.
///
/// Include and exclude lists have no counterpart in the Floating pane and are
/// reported empty; window titles are not part of the rule fields.
pub fn floating_rule_fields(floating: &FloatingPaneModel, small_window: (bool, u32)) -> RuleFields {
    let mut float_rules = String::new();
    for app in &floating.applications {
        if !float_rules.is_empty() {
            float_rules.push_str(", ");
        }
        push_escaped_field(&app.bundle_id, &mut float_rules);
    }

    RuleFields {
        float_rules,
        include_rules: String::new(),
        exclude_rules: String::new(),
        small_window_threshold: small_window.0.then_some(small_window.1),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn main_pane_numeric_fields_use_settings_bounds() {
        for (field, (min, max)) in [
            (
                NumericField::MainPaneCount,
                tessera_settings::limits::MAIN_PANE_COUNT_BOUNDS,
            ),
            (
                NumericField::MainPaneRatio,
                tessera_settings::limits::MAIN_PANE_RATIO_BOUNDS,
            ),
        ] {
            assert_eq!(field.bounds(), (min, max));
            assert_eq!(parse_numeric(field, &min.to_string()), Ok(min));
            assert_eq!(parse_numeric(field, &max.to_string()), Ok(max));
            assert!(parse_numeric(field, &(min - 1).to_string()).is_err());
            assert!(parse_numeric(field, &(max + 1).to_string()).is_err());
        }
    }

    #[test]
    fn small_window_threshold_uses_core_bounds() {
        let field = NumericField::SmallWindowThreshold;
        assert_eq!(
            field.bounds(),
            (
                tessera_core::window_limit::SMALL_WINDOW_SIZE_MIN,
                tessera_core::window_limit::SMALL_WINDOW_SIZE_MAX
            )
        );
        assert_eq!(parse_numeric(field, "4096"), Ok(4096));
        assert!(
            parse_numeric(field, "0").is_err(),
            "0 would be read as the default"
        );
        assert!(parse_numeric(field, "4097").is_err());
    }

    #[test]
    fn floating_bundle_ids_are_escaped_before_joining() {
        let floating = FloatingPaneModel {
            applications: ["org.example,one", r"org.example\two"]
                .into_iter()
                .map(|bundle_id| tessera_settings::FloatingBundle {
                    bundle_id: bundle_id.to_owned(),
                    window_titles: Vec::new(),
                    enabled: true,
                    open_in_main: false,
                    sticky: false,
                    open_fullscreen: false,
                    float_placement: None,
                })
                .collect(),
            ..FloatingPaneModel::default()
        };

        assert_eq!(
            floating_rule_fields(&floating, (false, 0)).float_rules,
            r"org.example\,one, org.example\\two"
        );
    }

    #[test]
    fn separators_in_a_field_round_trip() {
        let titles = ["a;b", "x|y", "1,2", r"C:\dir\", "plain", r"\;"];
        let line = titles.map(escape_field).join(", ");
        let back: Vec<String> = split_unescaped(&line, ',')
            .into_iter()
            .map(unescape_field)
            .collect();
        assert_eq!(back, titles);
    }

    #[test]
    fn text_without_a_backslash_splits_like_before() {
        assert_eq!(split_unescaped(" a ; b;;c ", ';'), ["a", "b", "", "c"]);
        assert_eq!(unescape_field(r"C:\dir"), r"C:\dir");
    }
}
