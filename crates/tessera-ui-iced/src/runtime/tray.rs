// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray and the notifier of the iced runtime: the platform draws both.

use super::*;
#[cfg(not(target_os = "linux"))]
use crate::services;
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayHandle, TrayIcon};
use tessera_ui::{NotificationStrategy, TrayHost};

impl TrayHost for IcedRuntime {
    #[cfg(target_os = "linux")]
    fn set_tray_backend(&self, backend: Rc<dyn tessera_ui::tray::TrayProvider>) {
        self.tray.set_tray_backend(backend);
    }

    /// The tray is the platform's: the StatusNotifierItem on Linux, the status item on macOS,
    /// the notification-area icon on Windows. iced draws no tray.
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        localizer: Arc<tessera_i18n::Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        #[cfg(target_os = "linux")]
        return self
            .tray
            .create_tray(icon, tree, localizer, on_action, drawn);
        #[cfg(not(target_os = "linux"))]
        {
            use tessera_ui::tray::TrayProvider as _;
            tessera_ui::NativeTrayProvider::with_backend(Arc::new(services::platform_tray(&drawn)))
                .spawn(icon, tree, &drawn, localizer, on_action)
        }
    }

    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        #[cfg(target_os = "linux")]
        return self.tray.create_notifier(drawn, callback);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = drawn;
            Rc::new(
                tessera_ui::NativeNotificationProvider::with_backend(Arc::new(
                    services::platform_notifier(self.picture_directory.as_deref()),
                ))
                .with_callback(callback),
            )
        }
    }
}
