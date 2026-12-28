// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification-area tray of the Windows provider. The WinUI shell (`winui::shell`) owns the
//! icon and its flyout; this type is the process-wide backend the tray provider and the notifier
//! share, and the notifier's toast delivery.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayFailure, TrayIcon};
use tessera_ui::{
    NativeNotificationBackend, NativeTrayBackend, NotificationAvailability, NotificationError,
    ShortcutPart, TrayActionCallback, TrayAvailability, TrayError,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW,
};

use super::menu::{KeyLookup, key_lookup, key_name_lparam};
use crate::notification::AppNotificationPayload;
use crate::notification::app_notification;
use crate::shell::{self, TrayContent};

/// Process-wide notification-area host: the tray provider and the notifier share it.
#[derive(Clone, Debug, Default)]
pub struct Win32TrayHost {
    picture_directory: Option<std::path::PathBuf>,
}

impl Win32TrayHost {
    /// The host of this process.
    pub fn shared() -> Self {
        Self::default()
    }

    pub fn with_picture_directory(mut self, directory: Option<std::path::PathBuf>) -> Self {
        if let Some(path) = directory.as_ref()
            && let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        {
            let assets = tessera_ui::notification::PictureAssets::new(path.clone());
            if let Err(error) = crate::notification::picture_file::prepare(path).and_then(|()| {
                assets.cleanup(now.as_secs(), crate::notification::picture_file::is_regular)
            }) {
                tracing::warn!(%error, "Could not clean expired notification pictures");
            }
        }
        self.picture_directory = directory;
        self
    }
    /// Sets the values the tray draws with.
    pub fn set_drawn(&self, drawn: DrawnValues) {
        shell::set_drawn(drawn);
    }
}

fn unavailable() -> TrayError {
    TrayError::ServiceUnavailable(TrayFailure::Host(
        tessera_ui::application::WINUI_TRAY_UNAVAILABLE.to_owned(),
    ))
}

impl NativeTrayBackend for Win32TrayHost {
    fn availability(&self) -> TrayAvailability {
        if shell::shell_available() {
            TrayAvailability::Available
        } else {
            TrayAvailability::Unavailable {
                reason: unavailable(),
            }
        }
    }

    fn set_action_sink(&self, on_action: TrayActionCallback) {
        shell::set_action_sink(on_action);
    }

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        if shell::publish(TrayContent::from_tree(icon, tree, localizer)) {
            Ok(())
        } else {
            Err(unavailable())
        }
    }

    fn remove(&self) -> Result<(), TrayError> {
        shell::remove();
        Ok(())
    }
}

impl NativeNotificationBackend for Win32TrayHost {
    fn availability(&self) -> NotificationAvailability {
        app_notification::availability()
    }

    /// Sends the card as a toast through `AppNotificationManager`; a missing service is the typed
    /// refusal the notifier answers with the same payload on the HUD.
    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        let payload = AppNotificationPayload::from_tree(tree, localizer)
            .ok_or_else(|| NotificationError::DeliveryFailed("not a notification card".into()))?;
        app_notification::deliver(
            &payload,
            tree,
            localizer,
            callback,
            self.picture_directory.as_deref(),
        )
    }
}

/// The name Windows gives `part` in the user's language and layout (`Strg`, `Umschalt`), the way
/// native menus spell their accelerators; `None` keeps the English fallback.
pub(crate) fn system_key_name(part: ShortcutPart<'_>) -> Option<String> {
    let (scan, extended) = match key_lookup(part)? {
        KeyLookup::Scan { scan, extended } => (scan, extended),
        KeyLookup::Virtual { vk, extended } => {
            // SAFETY: MapVirtualKeyW takes plain values.
            (
                unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) },
                extended,
            )
        }
    };
    if scan == 0 {
        return None;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: the buffer outlives the call and its length is passed with it.
    let length = unsafe { GetKeyNameTextW(key_name_lparam(scan, extended), &mut buffer) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}
