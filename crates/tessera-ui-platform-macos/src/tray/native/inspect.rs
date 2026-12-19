// SPDX-License-Identifier: GPL-3.0-or-later
//! What a harness may read of the live status item: the item itself, and whether its menu is
//! being tracked. The button, the menu and the mark are plain AppKit reads on the item
//! (`tessera_ui_test_support::macos::status_item`).

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSStatusItem;

impl crate::tray::NativeStatusBarBackend {
    /// The live status item, when the backend owns one; `None` off the main thread.
    pub fn status_item(&self) -> Option<Retained<NSStatusItem>> {
        let mtm = MainThreadMarker::new()?;
        let tray = self.owner.tray(mtm).borrow();
        Some(tray.status.as_ref()?.item.clone())
    }

    /// Whether the status item menu is being tracked.
    pub fn is_tracking(&self) -> bool {
        MainThreadMarker::new().is_some_and(|mtm| {
            let tray = self.owner.tray(mtm).borrow();
            tray.status
                .as_ref()
                .is_some_and(|status| status.tracked.borrow().is_some())
        })
    }
}
