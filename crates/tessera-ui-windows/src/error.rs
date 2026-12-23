// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed failures of WinUI preference gestures.

use tessera_i18n::Localizer;

/// A shortcut base combination or preference edit refused before it could be applied.
/// `Display` is the catalog id and its data with no translation; [`Self::text`] words it in a locale.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Win32PreferencesError {
    #[error("modifier-group {group}: {reason:?}")]
    ModifierGroup {
        group: u8,
        reason: tessera_ui::preferences::ModifierGroupError,
    },
    #[error("{}", format_preferences_display(*message_id, args))]
    ChangeRejected {
        message_id: tessera_i18n::Message,
        args: Vec<(&'static str, String)>,
    },
}

fn format_preferences_display(
    message_id: tessera_i18n::Message,
    args: &[(&'static str, String)],
) -> String {
    if args.is_empty() {
        return message_id.as_str().to_owned();
    }
    let formatted: Vec<String> = args
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    format!("{}: {}", message_id.as_str(), formatted.join(", "))
}

impl Win32PreferencesError {
    /// Creates a rejected preference change backed by a catalog message id and no arguments.
    pub fn rejected(message_id: tessera_i18n::Message) -> Self {
        Self::ChangeRejected {
            message_id,
            args: Vec::new(),
        }
    }

    /// Creates a rejected preference change backed by a catalog message id and named arguments.
    pub fn rejected_with(
        message_id: tessera_i18n::Message,
        args: Vec<(&'static str, String)>,
    ) -> Self {
        Self::ChangeRejected { message_id, args }
    }

    /// Renders the preference diagnostic lazily in the window's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::ChangeRejected { message_id, args } => {
                if args.is_empty() {
                    message_id.text(localizer)
                } else {
                    localizer.text_with_pairs(*message_id, args)
                }
            }
            Self::ModifierGroup { group, reason } => {
                tessera_ui::preferences::modifier_group_error_text(localizer, *group, reason)
            }
        }
    }
}
