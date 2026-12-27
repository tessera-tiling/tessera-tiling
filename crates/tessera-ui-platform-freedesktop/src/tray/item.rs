// SPDX-License-Identifier: GPL-3.0-or-later
//! The item `ksni` publishes on the session bus: what `tessera-ui` built, as it was handed over.

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayAction, TrayActionCallback, TrayIcon, TrayMenuItem};

use super::menu::{Activate, map_menu};
use super::pixmap::tray_pixmaps;
use crate::translation::icon_name_of;

/// The item a [`super::SniTrayBackend`] publishes. It never decides anything: an activation is
/// reported to `on_action`, and the composition root answers with the applied model.
#[doc(hidden)]
pub struct PublishedTray {
    pub icon: TrayIcon,
    pub items: Vec<TrayMenuItem>,
    pub tooltip: String,
    /// Why the item as a whole needs the user, from the root of the tree.
    pub attention: Option<String>,
    pub drawn: DrawnValues,
    pub on_action: TrayActionCallback,
}

impl Activate for PublishedTray {
    fn activate(&mut self, action: TrayAction) {
        (self.on_action)(action);
    }
}

impl ksni::Tray for PublishedTray {
    const MENU_ON_ACTIVATE: bool = tessera_ui::tray::MENU_ON_ACTIVATE;

    fn id(&self) -> String {
        tessera_ui::autostart::CONTROLLER_PROGRAM.to_string()
    }

    fn title(&self) -> String {
        tessera_ui::APP_NAME.to_string()
    }

    fn icon_name(&self) -> String {
        icon_name_of(self.icon).to_string()
    }

    /// The item needs the user while the tree's root carries a reason. The panel shows its
    /// attention icon, which is the item's own: the icon already tells the state.
    fn status(&self) -> ksni::Status {
        if self.attention.is_some() {
            ksni::Status::NeedsAttention
        } else {
            ksni::Status::Active
        }
    }

    fn attention_icon_name(&self) -> String {
        self.attention
            .as_ref()
            .map_or_else(String::new, |_| self.icon_name())
    }

    fn attention_icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.attention
            .as_ref()
            .map_or_else(Vec::new, |_| self.icon_pixmap())
    }

    /// The state and layout in words: the icon swap alone is invisible to screen readers. The
    /// reason the item needs attention is spoken as the tooltip's description.
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.tooltip.clone(),
            description: self.attention.clone().unwrap_or_default(),
            ..Default::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        tray_pixmaps(self.icon)
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        map_menu(&self.items, &self.drawn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A primary click opens the menu: checked at compile time, the constant cannot change at run time.
    const _: () = assert!(<PublishedTray as ksni::Tray>::MENU_ON_ACTIVATE);
}
