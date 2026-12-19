// SPDX-License-Identifier: GPL-3.0-or-later
//! The status item, the notifier and menu items.

use std::sync::Arc;

use objc2_app_kit::NSMenuItem;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ResolvedNode;

use super::factory::AppKitFactory;
use super::native::{Built, Native};
use super::peer::AppKitPeer;
use crate::UserNotificationCenterBackend;
use crate::tray::NativeStatusBarBackend;

// The status item and the notifier are the pairs of `tray_menu` and `notification`: their
// `Peer` impls live with the backends in `tessera-ui-platform-macos`. The node carries no
// payload for them: the status item publishes through `NativeTrayBackend::publish` and the
// notifier posts through `NativeNotificationBackend::post`, both called by the surface that
// owns them, and the composition root removes them and sees the error.

impl AppKitFactory {
    pub(super) fn realize_tray_menu(&mut self, node: &ResolvedNode) -> NativeStatusBarBackend {
        self.record(node, NodeKind::TrayMenu, None);
        NativeStatusBarBackend::new(*node.drawn)
    }

    pub(super) fn realize_menu_item(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let item = NSMenuItem::new(self.mtm);
        let built = Built {
            native: Native::Item(item),
            slot: None,
            owner: None,
        };
        self.peer(node, NodeKind::MenuItem, built)
    }

    pub(super) fn realize_notification(
        &mut self,
        node: &ResolvedNode,
    ) -> UserNotificationCenterBackend {
        self.record(node, NodeKind::Notification, None);
        UserNotificationCenterBackend::new(Arc::clone(&self.opener))
    }
}
