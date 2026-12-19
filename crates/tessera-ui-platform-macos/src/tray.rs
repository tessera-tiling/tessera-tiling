// SPDX-License-Identifier: GPL-3.0-or-later
//! `NSStatusItem` tray behind [`tessera_ui::NativeTrayBackend`]. Each backend owns its
//! status item, bound to the main thread. Off macOS it reports itself unavailable.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayIcon};
use tessera_ui::{NativeTrayBackend, TrayAvailability};
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) mod icon;
#[cfg(target_os = "macos")]
mod native;
#[cfg(target_os = "macos")]
use native as imp;
#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(not(target_os = "macos"))]
use stub as imp;

#[cfg(target_os = "macos")]
pub use native::set_key_equivalent;

/// `NSStatusBar` backend owning one status item; drive it from the main thread only.
#[derive(Debug)]
pub struct NativeStatusBarBackend {
    owner: imp::Owner,
    /// What the layout thumbnails of its menu are drawn with.
    drawn: DrawnValues,
}

impl NativeStatusBarBackend {
    /// A backend with no status item yet; its menu thumbnails are drawn with `drawn`.
    pub fn new(drawn: DrawnValues) -> Self {
        Self {
            owner: Default::default(),
            drawn,
        }
    }
}

impl NativeTrayBackend for NativeStatusBarBackend {
    fn availability(&self) -> TrayAvailability {
        if imp::available() {
            TrayAvailability::Available
        } else {
            TrayAvailability::Unavailable {
                reason: TrayError::Unsupported(tessera_ui::Platform::MacOs.as_str()),
            }
        }
    }

    fn set_action_sink(&self, on_action: TrayActionCallback) {
        imp::set_sink(&self.owner, on_action);
    }

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        imp::set(&self.owner, icon, tree, localizer, &self.drawn)
    }

    fn remove(&self) -> Result<(), TrayError> {
        imp::remove(&self.owner)
    }
}

/// The tray handle publishes the whole menu tree through `NativeTrayBackend::publish`, with its
/// localizer; one node carries neither, so there is nothing to apply here.
impl tessera_ui::toolkit::peers::Peer for NativeStatusBarBackend {
    fn update(&mut self, _node: &tessera_ui::toolkit::factory::ResolvedNode) {}

    /// The menu bar places the status item; it has no siblings to order.
    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        let removed = NativeTrayBackend::remove(&*self);
        debug_assert!(
            removed.is_ok(),
            "the status item is removed on the main thread"
        );
    }
}
