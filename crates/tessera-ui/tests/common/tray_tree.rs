// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu entries of a tray model, read from the tray Tree.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::{TrayMenuItem, TrayMenuModel};

pub trait TreeItems {
    fn tree_items(&self, localizer: &Localizer) -> Vec<TrayMenuItem>;
}

impl TreeItems for TrayMenuModel {
    fn tree_items(&self, localizer: &Localizer) -> Vec<TrayMenuItem> {
        tray_items(&tray_menu(self), localizer)
    }
}
