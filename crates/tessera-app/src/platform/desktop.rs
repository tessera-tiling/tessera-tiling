// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop services the composition root chooses: autostart, and the tray the UI provider
//! is offered.

use std::rc::Rc;

use tessera_ui::Platform;
use tessera_ui::autostart::{AutostartError, AutostartProvider, UnsupportedAutostartProvider};
use tessera_ui::tray::TrayProvider;

use super::native::Native;
use super::{NativePlatform, RUNNING_OS, running_platform};
use crate::AppError;

impl From<AutostartError> for AppError {
    fn from(error: AutostartError) -> Self {
        AppError::with_detail(error.message_id(), error.detail())
    }
}

/// The autostart provider of this operating system; it words its errors in `locale`, the
/// language in force now.
pub fn autostart_provider(locale: &'static str) -> Result<Box<dyn AutostartProvider>, AppError> {
    autostart_provider_for(running_platform(), locale)
}

/// The tray this operating system offers the UI provider besides the provider's own, if any:
/// the provider spawns it first and falls back on its own tray when it declines.
pub fn tray_backend() -> Option<Rc<dyn TrayProvider>> {
    Native::tray_backend(running_platform())
}

fn autostart_provider_for(
    platform: Option<Platform>,
    locale: &'static str,
) -> Result<Box<dyn AutostartProvider>, AppError> {
    // Platforms without an autostart backend return an honest typed
    // Unsupported, never the model providers of `tessera-ui`.
    Native::autostart(platform, locale).unwrap_or_else(|| {
        Ok(Box::new(UnsupportedAutostartProvider::new(
            platform.map_or(RUNNING_OS, Platform::as_str),
        )))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_platform_without_an_autostart_provider_reports_unsupported() {
        use crate::message_ids;
        use tessera_ui::autostart::{AutostartError, AutostartState};
        let provider = autostart_provider_for(Some(Platform::MacOs), "en").unwrap();
        let reason = AutostartError::Unsupported("macos");
        assert_eq!(
            provider.state(),
            AutostartState::Unavailable {
                reason: reason.clone()
            }
        );
        let error = AppError::from(provider.try_enable().unwrap_err());
        assert_eq!(error.message_id(), message_ids::PLATFORM_UNSUPPORTED);
        assert_eq!(error.detail(), Some("macos"));
    }

    #[test]
    fn a_platform_without_a_panel_tray_offers_none() {
        assert!(Native::tray_backend(None).is_none());
    }
}
