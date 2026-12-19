// SPDX-License-Identifier: GPL-3.0-or-later
//! What a selection answers: the provider chosen, why it is not the first choice, or why none.

use std::fmt;

use super::{UiProviderId, UiUnavailableReason};
use crate::ApplicationHandle;

/// The environment variable that forces a UI provider (`gtk`, `adwaita`).
/// Read only by the composition root and the providers that name it.
pub const UI_OVERRIDE_VARIABLE: &str = "TESSERA_UI";

/// The configuration key that asks for a UI provider; `TESSERA_UI` outranks it.
pub const UI_STYLE_KEY: &str = "ui-style";

/// Why the selected provider is not the first choice.
///
/// The record of a hand-over, shown by `tessera --debug-info`
/// and the startup log.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UiFallback {
    /// The value that could not be honored: unknown to this build, or its
    /// provider could not serve. `None` when nothing was forced.
    pub forced: Option<String>,
    /// What asked for `forced`: the registry always answers `Environment`;
    /// the composition root sets `Configuration` when the request came from `ui-style`.
    pub forced_by: UiForcedBy,
    /// Every provider passed over, in the order tried, with its reason.
    pub reasons: Vec<(UiProviderId, UiUnavailableReason)>,
}

/// What asked for a provider.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum UiForcedBy {
    /// The `TESSERA_UI` environment variable, which outranks the configuration.
    #[default]
    Environment,
    /// The `ui-style` preference.
    Configuration,
}

impl UiFallback {
    /// The request as the user wrote it (`TESSERA_UI=qt`, `ui-style=qt`).
    pub fn forced_label(&self) -> Option<String> {
        self.forced.as_ref().map(|forced| match self.forced_by {
            UiForcedBy::Environment => format!("{UI_OVERRIDE_VARIABLE}={forced}"),
            UiForcedBy::Configuration => format!("{UI_STYLE_KEY}={forced}"),
        })
    }
}

/// The provider a session uses, found without opening it.
///
/// What [`UiRegistry::preview`] answers for headless
/// diagnostics.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UiChoice {
    pub id: UiProviderId,
    pub fallback: Option<UiFallback>,
}

/// The provider that serves this process, and its application.
///
/// The result of [`UiRegistry::select`].
#[derive(Clone)]
pub struct UiSelection {
    pub id: UiProviderId,
    pub application: ApplicationHandle,
    pub fallback: Option<UiFallback>,
}

impl fmt::Debug for UiSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UiSelection")
            .field("id", &self.id)
            .field("fallback", &self.fallback)
            .finish_non_exhaustive()
    }
}

/// No provider can draw the interface.
///
/// An explicit error, never a silent success.
/// Diagnostic spelling only; the user-facing text is rendered by the composition root.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum UiError {
    /// This build compiles no provider for the running platform.
    #[error("no UI provider is compiled for this platform")]
    NoProviderCompiled,
    /// Every provider for the platform was tried; none could serve.
    #[error("no UI provider is available: {}", passed_over(.reasons))]
    NoAvailableProvider {
        reasons: Vec<(UiProviderId, UiUnavailableReason)>,
    },
}

/// `gtk (NoDisplay), adwaita (NotCompiled)`: why each tried provider was passed over.
fn passed_over(reasons: &[(UiProviderId, UiUnavailableReason)]) -> String {
    reasons
        .iter()
        .map(|(id, reason)| format!("{id} ({reason})"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_available_provider_names_reasons_without_debug_syntax() {
        let error = UiError::NoAvailableProvider {
            reasons: vec![
                (UiProviderId::GTK, UiUnavailableReason::NoDisplay),
                (
                    UiProviderId::ADWAITA,
                    UiUnavailableReason::Provider {
                        provider: UiProviderId::ADWAITA,
                        reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_TOO_OLD,
                        args: vec![("found", "1.0".into()), ("minimum", "1.4".into())],
                    },
                ),
            ],
        };
        assert_eq!(
            error.to_string(),
            "no UI provider is available: gtk (no display), adwaita (error-ui-provider-adwaita-too-old (found=1.0, minimum=1.4))"
        );
    }
}
