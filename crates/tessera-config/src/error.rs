// SPDX-License-Identifier: GPL-3.0-or-later
//! What a load or save reports: the diagnostics a document produces and the
//! errors that stop a load or a save.

use std::path::PathBuf;

use tessera_core::actions::chord::ChordError;
use tessera_core::text::REDACTED_TITLE;
use tessera_i18n::Localizer;

use crate::{LayoutProblem, RawValue};

/// The catalog id reported for a key, or a nested field, Tessera does not
/// read. The value is kept and written back on save.
pub(crate) const UNSUPPORTED_KEY_ID: &str = "error-config-unsupported-key";

/// The catalog ids whose detail is a title pattern of a rule.
pub(crate) const GLOB_TITLE_ID: &str = "error-config-legacy-glob-window-title";
pub(crate) const INVALID_TITLE_ID: &str = "error-config-invalid-regex";

/// The catalog id whose detail is a layout name; a custom layout has the name of its file.
pub(crate) const UNKNOWN_LAYOUT_ID: &str = "error-config-unknown-layout";

/// Something the loaded document said that Tessera could not honor.
///
/// `code` is a Fluent message id from [`tessera_i18n`]; `detail` is untranslated
/// data (a key or layout name) that the presentation layer may append, and
/// `args` are the named variables of the message itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigDiagnostic {
    /// Fluent message id, for example `error-config-unsupported-key`.
    pub code: String,
    /// The configuration key the diagnostic is about, when there is one.
    pub field: Option<String>,
    /// Untranslated detail, such as the offending layout key.
    pub detail: String,
    /// Fluent arguments of `code`, in the order the message lists them; empty
    /// for a message without variables.
    pub args: Vec<(&'static str, String)>,
}

impl ConfigDiagnostic {
    /// A diagnostic for `field` with Fluent message id `code`.
    pub(crate) fn new(
        code: impl Into<String>,
        field: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            field: Some(field.into()),
            detail: detail.into(),
            args: Vec::new(),
        }
    }

    /// A diagnostic for a key Tessera does not read.
    pub(crate) fn unsupported(field: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::new(UNSUPPORTED_KEY_ID, field, detail)
    }

    /// Whether the key itself is not known, and not only its value.
    pub fn is_unsupported_key(&self) -> bool {
        self.code == UNSUPPORTED_KEY_ID
    }

    /// The diagnostic for a log line. A title pattern, the name of a file and a value of the file
    /// can hold the name of a person or a bank: they stay out, and [`field`](Self::field) names
    /// the place.
    #[must_use]
    pub fn for_log(&self) -> Self {
        let mut shown = self.clone();
        if matches!(
            self.code.as_str(),
            GLOB_TITLE_ID | INVALID_TITLE_ID | UNKNOWN_LAYOUT_ID
        ) {
            shown.detail = REDACTED_TITLE.to_owned();
        } else if let Some((expected, _)) = self.detail.split_once(", got ") {
            shown.detail = format!("{expected}, got {REDACTED_TITLE}");
        }
        for (name, value) in &mut shown.args {
            if matches!(*name, "layout" | "got") {
                *value = REDACTED_TITLE.to_owned();
            }
        }
        shown
    }

    /// Renders the diagnostic code, with its arguments, in `localizer`'s locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        if self.args.is_empty() {
            localizer.text(&self.code)
        } else {
            localizer.text_with_pairs(&self.code, &self.args)
        }
    }
}

/// Why a configuration file could not be loaded or saved.
///
/// Variants carry no localized prose: [`ConfigError::message_id`] returns the
/// Fluent id the presentation layer resolves, and [`std::fmt::Display`] renders a
/// developer-facing English sentence for logs.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// No file exists at the requested path.
    #[error("configuration file not found: {}", path.display())]
    NotFound {
        /// The path that was probed.
        path: PathBuf,
    },
    /// The file exists but could not be read.
    #[error("cannot read configuration file {}: {source}", path.display())]
    Read {
        /// The path that was read.
        path: PathBuf,
        /// The underlying I/O failure.
        source: std::io::Error,
    },
    /// The document is not valid YAML.
    #[error("cannot parse configuration file {}: {message}", path.display())]
    Parse {
        /// One-based source line, when available.
        line: Option<usize>,
        /// The path that was parsed.
        path: PathBuf,
        /// Parser message, including line and column.
        message: String,
    },
    /// A value the document holds is not acceptable. `path` is empty until the
    /// caller that knows the file fills it in.
    #[error("invalid configuration value `{field}`: {reason}")]
    Invalid {
        /// The file, or empty when the value was rejected before any file.
        path: PathBuf,
        /// The configuration key the value belongs to.
        field: String,
        /// What is wrong with it.
        reason: InvalidReason,
    },
    /// The configuration could not be turned back into YAML.
    #[error("cannot serialize configuration: {message}")]
    Serialize {
        /// Serializer message.
        message: String,
    },
    /// The file cannot be edited in place without losing what it holds, and a
    /// save never replaces it with the canonical rendering: the file is left
    /// as it is.
    #[error("the configuration file cannot be edited in place; it was left unchanged")]
    NotEditableInPlace,
    /// The file changed after the caller read it, so the save refused to
    /// replace it. Nothing was written: the caller can merge the new text and
    /// save again.
    #[error("the configuration file changed while it was being saved; nothing was written")]
    ChangedDuringSave {
        /// The target path.
        path: PathBuf,
    },
    /// The atomic write failed before the rename; the previous file, if any,
    /// is untouched.
    #[error("cannot save configuration file {}: {source}", path.display())]
    Save {
        /// The target path.
        path: PathBuf,
        /// The underlying I/O failure.
        source: std::io::Error,
    },

    /// The file was replaced, but the step after the rename failed (flushing
    /// the directory). The file already holds `text`, so a caller adopts it
    /// rather than undoing the save; only its durability across a crash is
    /// unconfirmed.
    #[error(
        "configuration file {} was updated, but the update could not be confirmed as durable: {source}",
        path.display()
    )]
    SavedUnsynced {
        /// The target path, resolved through links.
        path: PathBuf,
        /// The underlying I/O failure.
        source: std::io::Error,
        /// The exact text the file now holds.
        text: String,
    },
}

impl ConfigError {
    /// Fluent message id for this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::NotFound { .. } => tessera_i18n::ids::ERROR_CONFIG_MISSING_FILE,
            Self::Read { .. } => tessera_i18n::ids::ERROR_CONFIG_READ_FAILED,
            Self::Parse { .. } => tessera_i18n::ids::ERROR_CONFIG_PARSE,
            Self::Invalid { reason, .. } => reason.message_id(),
            Self::Serialize { .. } => tessera_i18n::ids::ERROR_CONFIG_SERIALIZE_FAILED,
            Self::NotEditableInPlace => tessera_i18n::ids::ERROR_CONFIG_SAVE_NOT_EDITABLE,
            Self::Save { .. } => tessera_i18n::ids::ERROR_CONFIG_SAVE_FAILED,
            Self::SavedUnsynced { .. } => tessera_i18n::ids::ERROR_CONFIG_SAVED_UNSYNCED,
            Self::ChangedDuringSave { .. } => tessera_i18n::ids::ERROR_CONFIG_CHANGED_DURING_SAVE,
        }
    }

    /// The text the file holds when the failure came after the replacement;
    /// `None` when nothing was written.
    pub fn written_text(&self) -> Option<&str> {
        match self {
            Self::SavedUnsynced { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Sets the file of a failure that names one.
    #[must_use]
    pub(crate) fn in_file(mut self, file: &std::path::Path) -> Self {
        if let Self::Parse { path, .. } | Self::Invalid { path, .. } = &mut self {
            file.clone_into(path);
        }
        self
    }

    /// The named variables of [`ConfigError::message_id`]; empty when the
    /// message has none.
    pub fn message_args(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Invalid { field, reason, .. } => {
                let mut args = vec![("field", field.clone())];
                args.extend(reason.arguments());
                args
            }
            _ => Vec::new(),
        }
    }
}

/// Why one configuration value is rejected. Each reason has its own catalog id
/// (`error-config-invalid-*`); the variables of the message are the field and
/// the data the variant carries.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum InvalidReason {
    /// A chord has an empty modifier, key or modifier group.
    #[error("chord has an empty modifier, key or modifier group")]
    ChordEmpty,
    /// A chord names a modifier group that is not defined.
    #[error("unknown modifier group: {group}")]
    ChordUnknownGroup {
        /// The group named.
        group: String,
    },
    /// A chord names a modifier group twice.
    #[error("duplicate modifier group: {group}")]
    ChordDuplicateGroup {
        /// The group named twice.
        group: String,
    },
    /// A chord names a key that is not defined.
    #[error("unknown key: {key}")]
    ChordUnknownKey {
        /// The key named.
        key: String,
    },
    /// A command mapping lacks a string `mod` or a `key`.
    #[error("expected string mod and key")]
    ExpectedModAndKey,
    /// A command value is neither `false` nor a binding mapping.
    #[error("expected false or a binding mapping")]
    ExpectedBindingValue,
    /// Extension fields of a binding use the names `mod` or `key`.
    #[error("extension fields duplicate mod/key")]
    ExtensionShadowsChord,
    /// A modifier group is not a list.
    #[error("expected a modifier list")]
    ExpectedModifierList,
    /// A modifier group holds something other than strings.
    #[error("expected string modifiers")]
    ExpectedModifierStrings,
    /// A default binding was removed instead of disabled.
    #[error("use Disabled rather than removing a default binding")]
    DefaultBindingRemoved,
    /// A binding names a command this build does not have.
    #[error("unknown command")]
    UnknownCommand,
    /// Two commands hold the same chord.
    #[error("chord assigned to multiple commands")]
    DuplicateChord,
    /// The floating rules are not a list.
    #[error("expected a sequence")]
    ExpectedSequence,
    /// A floating rule is neither an identifier nor a mapping.
    #[error("expected an identifier or mapping")]
    ExpectedIdentityOrMapping,
    /// A floating rule lists a window title that is not a string.
    #[error("expected string window titles")]
    ExpectedWindowTitleStrings,
    /// The window titles of a floating rule are not a list.
    #[error("expected sequence for window-titles")]
    ExpectedWindowTitleSequence,
    /// A floating rule has no identity.
    #[error("expected id or non-empty identity")]
    ExpectedIdentity,
    /// A floating rule has identity keys this build does not know.
    #[error("unrecognized identity key(s) {found} (accepted keys: {accepted})")]
    UnrecognizedIdentityKeys {
        /// The keys found, as `slot.key`, comma separated.
        found: String,
        /// The accepted keys, comma separated.
        accepted: String,
    },
    /// A save would drop a floating rule that still has extensions.
    #[error("unmatched extension template")]
    UnmatchedExtensionTemplate,
    /// A preference has the wrong type.
    #[error("invalid preference type")]
    InvalidPreferenceType,
    /// The preferences cannot be read as a whole; `detail` is the parser's
    /// untranslated message.
    #[error("preferences cannot be read: {detail}")]
    PreferencesUnreadable {
        /// The parser message.
        detail: String,
    },
    /// A known key holds null.
    #[error("null is not a valid configuration value")]
    NullValue,
    /// The tiling core refused the window resize step.
    #[error("the core refused the resize step")]
    ResizeStepRefused,
    /// The tiling core refused the configured layouts.
    #[error("the core refused the configured layouts")]
    LayoutsRefused,
    /// A percentage preference is outside its range.
    #[error("expected a finite percentage in {min}..={max}")]
    PercentageOutOfRange {
        /// The inclusive lower bound.
        min: String,
        /// The inclusive upper bound.
        max: String,
    },
}

impl InvalidReason {
    /// Fluent message id of this reason.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::ChordEmpty => tessera_i18n::ids::ERROR_CONFIG_INVALID_CHORD_EMPTY,
            Self::ChordUnknownGroup { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_CHORD_UNKNOWN_GROUP
            }
            Self::ChordDuplicateGroup { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_CHORD_DUPLICATE_GROUP
            }
            Self::ChordUnknownKey { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_CHORD_UNKNOWN_KEY
            }
            Self::ExpectedModAndKey => tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_MOD_AND_KEY,
            Self::ExpectedBindingValue => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_BINDING_VALUE
            }
            Self::ExtensionShadowsChord => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXTENSION_SHADOWS_CHORD
            }
            Self::ExpectedModifierList => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_MODIFIER_LIST
            }
            Self::ExpectedModifierStrings => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_MODIFIER_STRINGS
            }
            Self::DefaultBindingRemoved => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_DEFAULT_BINDING_REMOVED
            }
            Self::UnknownCommand => tessera_i18n::ids::ERROR_CONFIG_INVALID_UNKNOWN_COMMAND,
            Self::DuplicateChord => tessera_i18n::ids::ERROR_CONFIG_INVALID_DUPLICATE_CHORD,
            Self::ExpectedSequence => tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_SEQUENCE,
            Self::ExpectedIdentityOrMapping => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_IDENTITY_OR_MAPPING
            }
            Self::ExpectedWindowTitleStrings => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_WINDOW_TITLE_STRINGS
            }
            Self::ExpectedWindowTitleSequence => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_WINDOW_TITLE_SEQUENCE
            }
            Self::ExpectedIdentity => tessera_i18n::ids::ERROR_CONFIG_INVALID_EXPECTED_IDENTITY,
            Self::UnrecognizedIdentityKeys { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_UNRECOGNIZED_IDENTITY_KEYS
            }
            Self::UnmatchedExtensionTemplate => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_UNMATCHED_EXTENSION_TEMPLATE
            }
            Self::InvalidPreferenceType => tessera_i18n::ids::ERROR_CONFIG_INVALID_PREFERENCE_TYPE,
            Self::PreferencesUnreadable { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_PREFERENCES_UNREADABLE
            }
            Self::NullValue => tessera_i18n::ids::ERROR_CONFIG_INVALID_NULL_VALUE,
            Self::ResizeStepRefused => tessera_i18n::ids::ERROR_CONFIG_INVALID_RESIZE_STEP_REFUSED,
            Self::LayoutsRefused => tessera_i18n::ids::ERROR_CONFIG_INVALID_LAYOUTS_REFUSED,
            Self::PercentageOutOfRange { .. } => {
                tessera_i18n::ids::ERROR_CONFIG_INVALID_PERCENTAGE_OUT_OF_RANGE
            }
        }
    }

    /// The data the message of this reason names, besides the field.
    fn arguments(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::ChordUnknownGroup { group } | Self::ChordDuplicateGroup { group } => {
                vec![("group", group.clone())]
            }
            Self::ChordUnknownKey { key } => vec![("key", key.clone())],
            Self::UnrecognizedIdentityKeys { found, accepted } => {
                vec![("found", found.clone()), ("accepted", accepted.clone())]
            }
            Self::PercentageOutOfRange { min, max } => {
                vec![("min", min.clone()), ("max", max.clone())]
            }
            Self::PreferencesUnreadable { detail } => vec![("detail", detail.clone())],
            _ => Vec::new(),
        }
    }

    /// The error of `field` holding a value rejected for this reason; the
    /// caller that knows the file sets the path with `ConfigError::in_file`.
    pub fn at(self, field: &str) -> ConfigError {
        ConfigError::Invalid {
            path: PathBuf::new(),
            field: field.to_owned(),
            reason: self,
        }
    }
}

impl From<ChordError> for InvalidReason {
    fn from(error: ChordError) -> Self {
        match error {
            ChordError::MissingModifier(_) => Self::ChordEmpty,
            ChordError::UnknownModifier(group) if group.is_empty() => Self::ChordEmpty,
            ChordError::UnknownModifier(group) => Self::ChordUnknownGroup { group },
            ChordError::DuplicateModifier(group) => Self::ChordDuplicateGroup { group },
            ChordError::UnknownKey(key) if key.is_empty() => Self::ChordEmpty,
            ChordError::UnknownKey(key) => Self::ChordUnknownKey { key },
        }
    }
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> ConfigError {
    ConfigError::Serialize {
        message: error.to_string(),
    }
}

/// A raw value as an untranslated message argument.
pub(crate) fn shown(value: &RawValue) -> String {
    format!("{value:?}")
}

/// What is wrong with a workspace-assignment row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RowProblem {
    /// The row is not a mapping.
    #[error("must be an object")]
    NotAnObject,
    /// `id` is missing, blank or not a string.
    #[error("requires a non-empty string id")]
    BadId,
    /// `workspace` is invalid, or both workspace and monitor are absent.
    #[error("workspace must be a non-negative index or 'current'; a monitor can omit it")]
    BadWorkspace,
    /// `monitor` is not an object with a non-empty key and name.
    #[error("monitor must contain a non-empty key and name")]
    BadMonitor,
    /// `window-titles` is not a list of strings.
    #[error("window-titles must be a list of strings")]
    BadTitles,
    /// `enabled` is not a boolean.
    #[error("enabled must be true or false")]
    BadEnabled,
}

/// Why one raw value fails its schema entry.
///
/// Display renders a developer-facing English sentence; the load diagnostic
/// that reports it carries the text as untranslated detail.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ValueError {
    /// The key is not in the schema.
    #[error("unknown key: {0}")]
    UnknownKey(String),
    /// The value has the wrong shape for its key.
    #[error("expected {expected}, got {got}")]
    Expected {
        /// The shape the key takes.
        expected: &'static str,
        /// The value found.
        got: String,
    },
    /// A float is NaN or infinite.
    #[error("expected finite float, got {0}")]
    NotFinite(f64),
    /// A number is under the key's minimum.
    #[error("value {value} below minimum {minimum}")]
    BelowMinimum {
        /// The value found.
        value: String,
        /// The inclusive lower bound.
        minimum: String,
    },
    /// A number is over the key's maximum.
    #[error("value {value} above maximum {maximum}")]
    AboveMaximum {
        /// The value found.
        value: String,
        /// The inclusive upper bound.
        maximum: String,
    },
    /// A string is not one of the key's variants.
    #[error("invalid enum variant '{variant}', expected one of {expected}")]
    InvalidEnum {
        /// The string found.
        variant: String,
        /// The accepted variants.
        expected: String,
    },
    /// A workspace-assignment row cannot be read.
    #[error("workspace assignment {index} {problem}")]
    WorkspaceAssignment {
        /// Zero-based row index.
        index: usize,
        /// What is wrong with the row.
        problem: RowProblem,
    },
    /// A workspace-layout entry cannot be read.
    #[error("{0}")]
    WorkspaceLayout(LayoutProblem),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagnostic_renders_the_catalog_text_of_its_code() {
        let diagnostic = ConfigDiagnostic::unsupported("future-option", "future-option");
        assert_eq!(
            diagnostic.text(&Localizer::with_locale("en")),
            "Tessera does not know this setting"
        );
    }

    #[test]
    fn a_diagnostic_renders_its_arguments_in_every_locale() {
        let diagnostic = ConfigDiagnostic {
            code: "error-config-rule-selector-unsupported".to_owned(),
            field: None,
            detail: String::new(),
            args: vec![
                ("field", "bundle_id".to_owned()),
                ("backend", "xfwm4".to_owned()),
            ],
        };
        for locale in tessera_i18n::shipped_locales() {
            let text = diagnostic.text(&Localizer::with_locale(locale));
            assert!(
                text.contains("bundle_id") && text.contains("xfwm4"),
                "{locale}: {text}"
            );
        }
    }

    #[test]
    fn a_duplicate_chord_is_a_typed_reason_with_its_own_message() {
        let mut config = crate::AppConfig::default();
        let mut bindings = config.bindings().unwrap();
        let focus_cw = bindings.commands["focus-cw"].clone();
        bindings.commands.insert("focus-main".into(), focus_cw);

        let error = config.set_bindings(&bindings).unwrap_err();

        assert!(
            matches!(
                error,
                ConfigError::Invalid {
                    reason: InvalidReason::DuplicateChord,
                    ..
                }
            ),
            "{error:?}"
        );
        assert_eq!(
            error.message_id(),
            tessera_i18n::ids::ERROR_CONFIG_INVALID_DUPLICATE_CHORD
        );
        assert_eq!(error.message_args(), [("field", "focus-main".to_owned())]);
    }
}
