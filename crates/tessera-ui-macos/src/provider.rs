// SPDX-License-Identifier: GPL-3.0-or-later
//! AppKitUiProvider and AppKitProviderFactory: the provider id, the probe and the application the macOS provider opens.

use crate::runtime::AppKitRuntimeAdapter;
use std::rc::Rc;
use tessera_ui::ApplicationHandle;
use tessera_ui::provider::{
    Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts, UiUnavailableReason,
};
use tessera_ui::view_model::{PreferencesDraft, UiModel};

/// Provider identifier for the macOS AppKit UI provider (`"appkit"`).
pub const APPKIT_PROVIDER_ID: UiProviderId = UiProviderId::new("appkit");

/// AppKit native UI provider for macOS.
#[derive(Clone, Debug)]
pub struct AppKitUiProvider {
    draft: PreferencesDraft,
}

impl AppKitUiProvider {
    /// Creates a new AppKit UI provider initialized with `model`.
    pub fn new(model: UiModel) -> Self {
        Self {
            draft: PreferencesDraft::from_model(model),
        }
    }

    /// Creates a new AppKit UI provider for `locale` (one of `tessera_i18n::shipped_locales()`).
    pub fn for_locale(locale: &str) -> Self {
        Self::new(UiModel::for_locale(locale))
    }

    /// Returns the current [`PreferencesDraft`].
    pub fn draft(&self) -> &PreferencesDraft {
        &self.draft
    }

    /// Provider identifier (`"appkit"`).
    pub fn provider_id(&self) -> UiProviderId {
        APPKIT_PROVIDER_ID
    }

    /// Target platform (`Platform::MacOs`).
    pub fn platform(&self) -> Platform {
        Platform::MacOs
    }

    /// Current UI model.
    pub fn model(&self) -> &UiModel {
        &self.draft.model
    }

    /// Replaces the current UI model.
    pub fn set_model(&mut self, model: UiModel) {
        self.draft = PreferencesDraft::from_model(model);
    }
}

impl Default for AppKitUiProvider {
    fn default() -> Self {
        Self::for_locale(tessera_i18n::FALLBACK_LOCALE)
    }
}

/// Factory registering the macOS AppKit UI provider in [`tessera_ui::UiRegistry`].
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitProviderFactory;

impl AppKitProviderFactory {
    pub const SYSTEM: Self = Self;
}

impl UiProviderFactory for AppKitProviderFactory {
    fn id(&self) -> UiProviderId {
        APPKIT_PROVIDER_ID
    }

    fn platforms(&self) -> &'static [Platform] {
        &[Platform::MacOs]
    }

    fn priority(&self) -> u8 {
        tessera_ui::provider::priority::MACOS
    }

    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        if facts.os != Platform::MacOs {
            return UiProbe::Unavailable {
                reason: UiUnavailableReason::NotCompiled,
            };
        }
        UiProbe::Available
    }

    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        match self.probe(facts) {
            UiProbe::Available => {
                #[cfg(target_os = "macos")]
                crate::platform::appearance::install(facts.scheme);
                let handle =
                    ApplicationHandle::from_runtime_with_clipboard(AppKitRuntimeAdapter::new())
                        .with_catalog(Rc::new(crate::platform::AppKitApplicationCatalog));
                #[cfg(target_os = "macos")]
                let handle = handle.with_fatal_alert(Rc::new(crate::platform::AppKitFatalAlert));
                Ok(handle)
            }
            UiProbe::Unavailable { reason } => Err(reason),
        }
    }

    /// Fixed: AppKit has no version API Tessera reads.
    fn toolkit(&self) -> Option<String> {
        Some("AppKit".to_owned())
    }
}

#[cfg(test)]
mod tests;
