// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray and notification backends of a peer, delegating to `tessera-ui-platform-windows`.

use super::*;

impl NativeTrayBackend for WinUiPeer {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Unavailable {
            reason: TrayError::Unsupported("winui"),
        }
    }

    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(
        &self,
        _icon: TrayIcon,
        _tree: &Tree,
        _localizer: &Localizer,
    ) -> Result<(), TrayError> {
        Err(TrayError::Unsupported("winui"))
    }

    fn remove(&self) -> Result<(), TrayError> {
        Ok(())
    }
}

impl NativeNotificationBackend for WinUiPeer {
    fn availability(&self) -> NotificationAvailability {
        NotificationAvailability::Unavailable {
            reason: NotificationError::UnsupportedPlatform,
        }
    }

    fn post(
        &self,
        _tree: &Tree,
        _localizer: &Localizer,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        Err(NotificationError::UnsupportedPlatform)
    }
}
