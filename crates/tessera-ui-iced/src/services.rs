// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced tray and notification peers, delegating to the platform backends.
//!
//! Task 4 Steps 3.1/3.2: like the Qt peers, each service peer is a mirror-backed
//! [`IcedPeer`] record plus the platform's own backend — the StatusNotifierItem
//! and the session bus notifications on Linux, the status item and the user
//! notification centre on macOS, the notification-area icon on Windows. Every
//! [`NativeTrayBackend`]/[`NativeNotificationBackend`] call forwards to it, so the
//! iced tray behaves exactly like the native one on each session.

use tessera_i18n::Localizer;
use tessera_ui::notification::{
    NativeNotificationBackend, NotificationAccess, NotificationAvailability, NotificationError,
};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::tray::{
    NativeTrayBackend, TrayActionCallback, TrayAvailability, TrayError, TrayIcon,
};

#[cfg(target_os = "macos")]
use std::sync::Arc;
#[cfg(target_os = "macos")]
use tessera_ui::UnsupportedOpener;
#[cfg(target_os = "linux")]
use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};
#[cfg(target_os = "macos")]
use tessera_ui_platform_macos::{
    notification::UserNotificationCenterBackend, tray::NativeStatusBarBackend,
};
#[cfg(target_os = "windows")]
use tessera_ui_platform_windows::Win32TrayHost;

use crate::mirror::{IcedPeer, MirrorStore};

/// The platform tray backend of a runtime off Linux (where `FreedesktopTrayHost` serves it).
#[cfg(not(target_os = "linux"))]
pub(crate) fn platform_tray(drawn: &tessera_ui::toolkit::drawn::DrawnValues) -> PlatformTray {
    #[cfg(target_os = "macos")]
    return NativeStatusBarBackend::new(*drawn);
    #[cfg(target_os = "windows")]
    {
        let _ = drawn;
        Win32TrayHost::shared()
    }
}

/// The platform notification backend of a runtime off Linux.
#[cfg(not(target_os = "linux"))]
pub(crate) fn platform_notifier(directory: Option<&std::path::Path>) -> PlatformNotifier {
    #[cfg(target_os = "macos")]
    return UserNotificationCenterBackend::new(Arc::new(UnsupportedOpener))
        .with_picture_directory(directory.map(std::path::Path::to_owned));
    #[cfg(target_os = "windows")]
    Win32TrayHost::shared().with_picture_directory(directory.map(std::path::Path::to_owned))
}

#[cfg(target_os = "macos")]
pub(crate) type PlatformTray = NativeStatusBarBackend;
#[cfg(target_os = "windows")]
pub(crate) type PlatformTray = Win32TrayHost;
#[cfg(target_os = "macos")]
pub(crate) type PlatformNotifier = UserNotificationCenterBackend;
#[cfg(target_os = "windows")]
pub(crate) type PlatformNotifier = Win32TrayHost;

/// The tray-menu peer: a mirror-backed node delegating to the platform tray.
pub struct IcedTray {
    record: IcedPeer,
    #[cfg(target_os = "linux")]
    backend: SniTrayBackend,
    #[cfg(target_os = "macos")]
    backend: NativeStatusBarBackend,
    #[cfg(target_os = "windows")]
    backend: Win32TrayHost,
}

impl IcedTray {
    pub(crate) fn new(node: &ResolvedNode, store: &MirrorStore) -> Self {
        Self {
            record: IcedPeer::new(node, store),
            #[cfg(target_os = "linux")]
            backend: SniTrayBackend::new(&node.drawn),
            #[cfg(target_os = "macos")]
            backend: NativeStatusBarBackend::new(*node.drawn),
            #[cfg(target_os = "windows")]
            backend: Win32TrayHost::shared(),
        }
    }
}

impl Peer for IcedTray {
    fn update(&mut self, node: &ResolvedNode) {
        Peer::update(&mut self.record, node);
        #[cfg(not(target_os = "windows"))]
        Peer::update(&mut self.backend, node);
    }

    /// The tray menu has no siblings to order.
    fn move_to(&mut self, index: usize) {
        Peer::move_to(&mut self.record, index);
    }

    fn remove(&mut self) {
        Peer::remove(&mut self.record);
        // The notification-area icon belongs to the process, not the node: only
        // the backends the realization owns stop here.
        #[cfg(not(target_os = "windows"))]
        Peer::remove(&mut self.backend);
    }
}

impl NativeTrayBackend for IcedTray {
    fn availability(&self) -> TrayAvailability {
        NativeTrayBackend::availability(&self.backend)
    }

    fn set_action_sink(&self, on_action: TrayActionCallback) {
        self.backend.set_action_sink(on_action);
    }

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        self.backend.publish(icon, tree, localizer)
    }

    fn remove(&self) -> Result<(), TrayError> {
        NativeTrayBackend::remove(&self.backend)
    }
}

/// The notification peer: a mirror-backed node delegating to the platform service.
pub struct IcedNotifier {
    record: IcedPeer,
    #[cfg(target_os = "linux")]
    backend: SystemNotificationBackend,
    #[cfg(target_os = "macos")]
    backend: UserNotificationCenterBackend,
    #[cfg(target_os = "windows")]
    backend: Win32TrayHost,
}

impl IcedNotifier {
    pub(crate) fn new(node: &ResolvedNode, store: &MirrorStore) -> Self {
        Self {
            record: IcedPeer::new(node, store),
            #[cfg(target_os = "linux")]
            backend: SystemNotificationBackend::new(&node.drawn),
            #[cfg(target_os = "macos")]
            backend: UserNotificationCenterBackend::new(Arc::new(UnsupportedOpener)),
            #[cfg(target_os = "windows")]
            backend: Win32TrayHost::shared(),
        }
    }
}

impl Peer for IcedNotifier {
    fn update(&mut self, node: &ResolvedNode) {
        Peer::update(&mut self.record, node);
        #[cfg(not(target_os = "windows"))]
        Peer::update(&mut self.backend, node);
    }

    /// The notification has no siblings to order.
    fn move_to(&mut self, index: usize) {
        Peer::move_to(&mut self.record, index);
    }

    fn remove(&mut self) {
        Peer::remove(&mut self.record);
        #[cfg(not(target_os = "windows"))]
        Peer::remove(&mut self.backend);
    }
}

impl NativeNotificationBackend for IcedNotifier {
    fn availability(&self) -> NotificationAvailability {
        NativeNotificationBackend::availability(&self.backend)
    }

    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        self.backend.post(tree, localizer, callback)
    }

    fn access(&self) -> NotificationAccess {
        self.backend.access()
    }

    fn open_settings(&self) -> Result<(), NotificationError> {
        self.backend.open_settings()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect as LayoutRect;

    use super::*;

    fn resolved(name: &'static str) -> ResolvedNode {
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child(name),
            NodeKind::TrayMenu,
        );
        ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(LayoutRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    }

    /// The tray delegates availability to the platform backend and mirrors its node.
    #[test]
    fn tray_delegates_to_the_platform_backend() {
        let store = MirrorStore::new();
        let node = resolved("tray");
        let tray = IcedTray::new(&node, &store);
        assert!(store.get(&node.id).is_some(), "the tray node is mirrored");
        #[cfg(target_os = "linux")]
        assert_eq!(
            tray.availability(),
            SniTrayBackend::new(&DrawnValues::DEFAULT).availability()
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            tray.availability(),
            NativeStatusBarBackend::new(DrawnValues::DEFAULT).availability()
        );
        #[cfg(target_os = "windows")]
        assert_eq!(
            tray.availability(),
            NativeTrayBackend::availability(&Win32TrayHost::shared())
        );
    }

    /// The notifier delegates availability and access, and mirrors its node.
    #[test]
    fn notifier_delegates_to_the_platform_service() {
        let store = MirrorStore::new();
        let node = resolved("notification");
        let notifier = IcedNotifier::new(&node, &store);
        assert!(store.get(&node.id).is_some(), "the node is mirrored");
        #[cfg(target_os = "linux")]
        {
            let backend = SystemNotificationBackend::new(&DrawnValues::DEFAULT);
            assert_eq!(notifier.availability(), backend.availability());
            assert_eq!(notifier.access(), backend.access());
        }
        #[cfg(target_os = "macos")]
        {
            let backend = UserNotificationCenterBackend::new(Arc::new(UnsupportedOpener));
            assert_eq!(notifier.availability(), backend.availability());
            assert_eq!(notifier.access(), backend.access());
        }
        #[cfg(target_os = "windows")]
        {
            let backend = Win32TrayHost::shared();
            assert_eq!(
                notifier.availability(),
                NativeNotificationBackend::availability(&backend)
            );
            assert_eq!(notifier.access(), backend.access());
        }
    }

    /// Updating the peer follows the realization in the mirror.
    #[test]
    fn service_peers_follow_the_realization() {
        let store = MirrorStore::new();
        let node = resolved("tray");
        let mut tray = IcedTray::new(&node, &store);
        let mut notifier = IcedNotifier::new(&node, &store);
        let updated = resolved("tray");
        Peer::update(&mut tray, &updated);
        Peer::update(&mut notifier, &updated);
        assert_eq!(store.len(), 1, "both peers mirror the one node");
        // The tray removal also removes the platform status item, which on
        // macOS requires the main thread (the native runner covers that path);
        // the notifier removal is a no-op on every backend, same mirror drop.
        #[cfg(not(target_os = "macos"))]
        Peer::remove(&mut tray);
        #[cfg(target_os = "macos")]
        Peer::remove(&mut notifier);
        assert!(store.get(&node.id).is_none(), "removing drops the entry");
    }
}
