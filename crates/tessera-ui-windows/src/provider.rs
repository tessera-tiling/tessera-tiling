// SPDX-License-Identifier: GPL-3.0-or-later
//! The `winui` UI provider, the only one of Windows: chosen when the WinUI 3 runtime can run,
//! and refused, with a typed reason and no window, when it cannot. Pure: the runtime facts come in
//! through a function, so the choice is tested on every host.

use tessera_ui::ApplicationHandle;
use tessera_ui::provider::{
    Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts, UiUnavailableReason,
    priority,
};

use tessera_ui::provider::availability::WinUiUnavailable as Unavailable;

/// The name of the WinUI 3 provider.
pub const WINUI_PROVIDER_ID: UiProviderId = UiProviderId::new("winui");

/// The runtime files are missing beside the executable. No arguments.
pub const RUNTIME_FILES_MISSING: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_UI_PROVIDER_WINUI_RUNTIME_FILES_MISSING;
/// The framework package of the runtime is not installed. No arguments.
pub const FRAMEWORK_NOT_INSTALLED: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_UI_PROVIDER_WINUI_FRAMEWORK_NOT_INSTALLED;

/// Every catalog id this provider refuses with, for the catalog check.
pub const IDS: [tessera_i18n::Message; 2] = [RUNTIME_FILES_MISSING, FRAMEWORK_NOT_INSTALLED];

const fn reason(reason_id: tessera_i18n::Message) -> UiUnavailableReason {
    UiUnavailableReason::Provider {
        provider: WINUI_PROVIDER_ID,
        reason_id,
        args: Vec::new(),
    }
}

const fn unavailable_reason(cause: Unavailable) -> UiUnavailableReason {
    reason(match cause {
        Unavailable::RuntimeFilesMissing => RUNTIME_FILES_MISSING,
        Unavailable::FrameworkNotInstalled => FRAMEWORK_NOT_INSTALLED,
    })
}

/// Factory registering the WinUI 3 provider in [`tessera_ui::UiRegistry`].
#[derive(Clone, Copy)]
pub struct WinUiProviderFactory {
    runtime: fn() -> Result<(), Unavailable>,
}

impl WinUiProviderFactory {
    /// The provider that asks the machine whether the WinUI 3 runtime can run.
    #[cfg(windows)]
    pub const SYSTEM: Self = Self::with_runtime(tessera_ui_platform_windows::shell::runtime);

    /// A provider whose runtime answer is `runtime`.
    pub const fn with_runtime(runtime: fn() -> Result<(), Unavailable>) -> Self {
        Self { runtime }
    }
}

impl UiProviderFactory for WinUiProviderFactory {
    fn id(&self) -> UiProviderId {
        WINUI_PROVIDER_ID
    }

    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Windows]
    }

    fn priority(&self) -> u8 {
        priority::WINUI
    }

    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        if facts.os != Platform::Windows {
            return UiProbe::Unavailable {
                reason: UiUnavailableReason::NotCompiled,
            };
        }
        match (self.runtime)() {
            Ok(()) => UiProbe::Available,
            Err(cause) => UiProbe::Unavailable {
                reason: unavailable_reason(cause),
            },
        }
    }

    /// An available runtime opens the WinUI adapter, which serves the HUD, clipboard, timers and
    /// the existing tray windows through the Windows mechanisms it delegates to.
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        match self.probe(facts) {
            UiProbe::Available => {
                #[cfg(windows)]
                crate::platform::theme::install(facts.scheme);
                Ok(ApplicationHandle::from_runtime_with_clipboard(
                    crate::WinUiRuntimeAdapter::new().with_picture_directory(
                        facts.picture_directory.map(std::path::Path::to_owned),
                    ),
                )
                .with_catalog(std::rc::Rc::new(
                    tessera_ui_platform_windows::WindowsApplicationCatalog,
                ))
                .with_fatal_alert(std::rc::Rc::new(
                    tessera_ui_platform_windows::WindowsFatalAlert,
                )))
            }
            UiProbe::Unavailable { reason } => Err(reason),
        }
    }

    fn toolkit(&self) -> Option<String> {
        Some("WinUI 3".to_owned())
    }
}
