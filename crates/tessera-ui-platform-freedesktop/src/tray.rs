// SPDX-License-Identifier: GPL-3.0-or-later
//! The StatusNotifierItem tray: the `ksni` item that publishes the menu over D-Bus
//! (`item`), the dbusmenu mapping of the neutral menu model (`menu`), the images it hands the
//! panel (`pixmap`) and the service `tessera-ui` drives (`provider`).

pub(crate) mod item;
pub(crate) mod menu;
mod pixmap;
mod provider;

pub mod gnome;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{
    ShellIndicatorChannel, TrayActionCallback, TrayError, TrayHandle, TrayIcon, TrayProvider,
};
use tessera_ui::{NotificationStrategy, TrayHost};

pub use provider::{SniTrayBackend, running_in_flatpak_sandbox, sni_tray_provider};

/// The tray and the notifier of a Linux UI runtime: the tray of this session is the GNOME panel
/// indicator the composition root offers, when present, and the StatusNotifierItem otherwise;
/// the notifier is the session bus's notification service. A runtime holds one and forwards
/// its [`TrayHost`] to it, so no UI library names the providers behind them.
#[derive(Default)]
pub struct FreedesktopTrayHost {
    offered: RefCell<Option<Rc<dyn TrayProvider>>>,
}

impl TrayHost for FreedesktopTrayHost {
    fn set_tray_backend(&self, backend: Rc<dyn TrayProvider>) {
        *self.offered.borrow_mut() = Some(backend);
    }

    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        tessera_ui::tray::spawn_offered_or(
            self.offered.borrow().as_deref(),
            &sni_tray_provider(&drawn),
            icon,
            tree,
            &drawn,
            localizer,
            on_action,
        )
    }

    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        crate::notification::spawn_notifier(&drawn, callback)
    }
}

/// The GNOME panel indicator drawn through the connected extension, offered to `spawn_tray`.
pub fn gnome_indicator_tray<C: ShellIndicatorChannel + 'static>(
    channel: Arc<C>,
) -> Rc<dyn TrayProvider> {
    gnome::provider(channel)
}
