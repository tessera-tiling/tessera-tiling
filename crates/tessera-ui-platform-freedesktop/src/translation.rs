// SPDX-License-Identifier: GPL-3.0-or-later
//! The one place this library names a native value: the icon theme's names.
//!
//! `tessera-ui` fixes every drawn value (`DrawnValues`); what is here only converts it to
//! what the StatusNotifierItem and Desktop Notifications protocols take.

use tessera_ui::toolkit::component::Symbol;
use tessera_ui::tray::TrayIcon;

/// Icon name published for `icon`, the icon theme's name for it.
pub const fn icon_name_of(icon: TrayIcon) -> &'static str {
    match icon {
        TrayIcon::Enabled => "tessera-tray",
        TrayIcon::Disabled => "tessera-tray-disabled",
    }
}

/// The icon name a notification card shows for `symbol`: the application's own, which the
/// desktop resolves from its installed icon theme. `None` for a card without one.
pub fn notification_icon_of(symbol: Option<Symbol>) -> Option<&'static str> {
    matches!(symbol, Some(Symbol::BrandMark)).then_some(tessera_ui::APPLICATION_ID)
}
