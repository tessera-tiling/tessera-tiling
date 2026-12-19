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

#[cfg(test)]
mod tests {
    use super::*;

    /// `Display` words nothing: it is the catalog id plus the data, whatever the locale.
    #[test]
    fn display_is_the_message_id_and_the_data_with_no_translation() {
        assert_eq!(
            Win32PreferencesError::rejected(
                tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_ACCELERATOR_INVALID,
            )
            .to_string(),
            "error-config-shortcut-accelerator-invalid"
        );
        assert_eq!(
            Win32PreferencesError::rejected_with(
                tessera_i18n::ids::ERROR_UI_SHORTCUT_IN_USE,
                vec![("owner", "focus-main".to_owned())],
            )
            .to_string(),
            "error-ui-shortcut-in-use: owner=focus-main"
        );
        assert_eq!(
            Win32PreferencesError::ModifierGroup {
                group: 2,
                reason: tessera_ui::preferences::ModifierGroupError::InUse(3),
            }
            .to_string(),
            "modifier-group 2: InUse(3)"
        );
    }

    #[test]
    fn a_modifier_group_refusal_is_worded_by_the_localizer() {
        let error = Win32PreferencesError::ModifierGroup {
            group: 1,
            reason: tessera_ui::preferences::ModifierGroupError::Empty,
        };
        let localizer = Localizer::with_locale("pt-BR");
        assert_ne!(error.text(&localizer), error.to_string());
    }

    #[test]
    fn a_rejected_change_renders_lazily_in_each_locale() {
        let error = Win32PreferencesError::rejected_with(
            tessera_i18n::ids::ERROR_UI_SHORTCUT_IN_USE,
            vec![("owner", "Focus main".to_owned())],
        );
        let en = error.text(&Localizer::with_locale("en"));
        let pt = error.text(&Localizer::with_locale("pt-BR"));
        assert!(en.contains("Focus main"), "{en}");
        assert!(pt.contains("Focus main"), "{pt}");
        assert_ne!(en, pt);
        assert!(!en.contains("error-ui-shortcut-in-use"), "{en}");
        assert!(!pt.contains("error-ui-shortcut-in-use"), "{pt}");
    }
}
