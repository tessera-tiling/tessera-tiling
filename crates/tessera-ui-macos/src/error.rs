// SPDX-License-Identifier: GPL-3.0-or-later
//! Failures of this provider's preferences operations. They keep their cause as a value.
//! `Display` is the catalog id plus the data, never a translation; the words come from the
//! catalog through `text` with the caller's localizer.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use tessera_i18n::Localizer;
pub(crate) use tessera_ui_platform_macos::NativeError;

/// Catalog id of the refused license page.
const LICENSE_OPEN_FAILED: &str = "error-ui-license-open-failed";
/// Catalog id of the preview PNG that could not be written.
const PREVIEW_WRITE: &str = "error-ui-macos-preview-write";

/// Why a preferences operation of this provider failed or was refused. It keeps the cause;
/// the words come from the catalog when the error is shown.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PrefsError {
    /// A native call failed or is unavailable.
    #[error(transparent)]
    Native(#[from] NativeError),
    /// A base-modifier tick the shortcut model refuses.
    #[error("modifier-group {group}: {error:?}")]
    ModifierGroup {
        group: u8,
        error: tessera_ui::preferences::ModifierGroupError,
    },
    /// The system refused to open the license page.
    #[error("{LICENSE_OPEN_FAILED}: {reason}")]
    LicenseOpenFailed { reason: String },
    /// The preview PNG could not be written; `reason` is the system's own error.
    #[error("{PREVIEW_WRITE}: {reason}")]
    PreviewWrite { reason: String },
    /// The session refused the change. `ChangeFailure` carries the words of the session.
    #[error(transparent)]
    Change(#[from] tessera_ui::ChangeFailure),
}

impl PrefsError {
    /// Renders the error in the localizer's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Native(error) => error.text(localizer),
            Self::ModifierGroup { group, error } => {
                tessera_ui::preferences::modifier_group_error_text(localizer, *group, error)
            }
            Self::LicenseOpenFailed { reason } => {
                localizer.text_with_pairs(LICENSE_OPEN_FAILED, &[("reason", reason.clone())])
            }
            Self::PreviewWrite { reason } => {
                localizer.text_with_pairs(PREVIEW_WRITE, &[("reason", reason.clone())])
            }
            Self::Change(failure) => failure.message().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefs_error_made_in_en_is_worded_in_pt_br_when_shown_there() {
        let en = Localizer::with_locale("en");
        let pt = Localizer::with_locale("pt-BR");
        let error = PrefsError::LicenseOpenFailed {
            reason: "no handler".to_owned(),
        };
        assert_ne!(error.text(&pt), error.text(&en));
        assert!(error.text(&pt).contains("no handler"));
    }

    #[test]
    fn a_refused_change_shows_the_words_of_the_session() {
        let error = PrefsError::from(tessera_ui::ChangeFailure::Rejected("nein".to_owned()));
        assert_eq!(error.text(&Localizer::with_locale("en")), "nein");
    }

    #[test]
    fn a_prefs_error_displays_its_id_and_data_untranslated() {
        assert_eq!(
            PrefsError::from(NativeError::NoRunLoop).to_string(),
            "error-ui-macos-no-run-loop"
        );
        assert_eq!(
            PrefsError::LicenseOpenFailed {
                reason: "no handler".to_owned()
            }
            .to_string(),
            "error-ui-license-open-failed: no handler"
        );
        assert_eq!(
            PrefsError::PreviewWrite {
                reason: "disk full".to_owned()
            }
            .to_string(),
            "error-ui-macos-preview-write: disk full"
        );
        assert_eq!(
            PrefsError::ModifierGroup {
                group: 2,
                error: tessera_ui::preferences::ModifierGroupError::InUse(3),
            }
            .to_string(),
            "modifier-group 2: InUse(3)"
        );
    }
}
