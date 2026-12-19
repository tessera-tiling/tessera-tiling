// SPDX-License-Identifier: GPL-3.0-or-later
//! Event routing and hotkey-trigger translation for compositor-extension bridges.

use std::sync::{Mutex, MutexGuard};

use tessera_backend::BackendEvent;
use tessera_backend::facets::{KeyBinding, ShortcutAction};

use crate::hotkeys::BridgeHotkeyBook;

/// Routes compositor bridge events and maps triggered hotkey ids through a [`BridgeHotkeyBook`].
#[derive(Debug, Default)]
pub struct BridgeEventRouter {
    hotkeys: Mutex<BridgeHotkeyBook>,
}

impl BridgeEventRouter {
    /// Creates an empty event router.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_hotkeys(&self) -> MutexGuard<'_, BridgeHotkeyBook> {
        self.hotkeys
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Advances the hotkey generation and returns the base id for the next batch.
    pub fn next_hotkey_base(&self) -> u32 {
        self.lock_hotkeys().next_generation_base()
    }

    /// Records the registered hotkey ids for `bindings` starting at `base`.
    pub fn record_hotkeys(
        &self,
        base: u32,
        bindings: &[KeyBinding],
        registered_ids: &[u32],
    ) -> bool {
        self.lock_hotkeys()
            .record_registered(base, bindings, registered_ids)
    }

    /// Clears all recorded hotkey grabs.
    pub fn clear_hotkeys(&self) {
        self.lock_hotkeys().clear();
    }

    /// Translates a triggered compositor hotkey `id` into [`BackendEvent::ShortcutTriggered`],
    /// returning `None` for stale or unknown ids.
    #[must_use]
    pub fn route_hotkey(&self, id: u32) -> Option<BackendEvent> {
        self.lookup_hotkey(id).map(BackendEvent::ShortcutTriggered)
    }

    /// Looks up the [`ShortcutAction`] bound to `id`, if active.
    #[must_use]
    pub fn lookup_hotkey(&self, id: u32) -> Option<ShortcutAction> {
        self.lock_hotkeys().lookup(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_backend::facets::{KeyChord, Modifiers};

    #[test]
    fn event_router_translates_active_hotkeys_and_ignores_stale_ones() {
        let router = BridgeEventRouter::new();
        let old_base = router.next_hotkey_base();
        let new_base = router.next_hotkey_base();
        let bindings = [KeyBinding {
            chord: KeyChord {
                key: "k".to_owned(),
                modifiers: Modifiers {
                    super_key: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusCounterClockwise,
        }];
        assert!(router.record_hotkeys(new_base, &bindings, &[new_base]));
        assert_eq!(router.route_hotkey(old_base), None);
        assert_eq!(
            router.route_hotkey(new_base),
            Some(BackendEvent::ShortcutTriggered(
                ShortcutAction::FocusCounterClockwise
            ))
        );
        router.clear_hotkeys();
        assert_eq!(router.route_hotkey(new_base), None);
    }
}
