// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui_qt::platform::shim;

crate::support::qt_tests! {
    /// KWin maps the Wayland app id to the desktop entry, then resolves that entry's icon name.
    fn the_window_uses_the_desktop_entry_brand() {
        let _open = super::navigation_common::open();
        assert_eq!(
            shim::desktop_file_name().as_deref(),
            Some(tessera_ui::APPLICATION_ID)
        );
        assert_eq!(
            shim::window_icon_name().as_deref(),
            Some(tessera_ui::APPLICATION_ID)
        );
        assert!(!shim::window_icon_is_null());
    }
}
