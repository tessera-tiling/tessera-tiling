// SPDX-License-Identifier: GPL-3.0-or-later
//! Generation-scoped hotkey booking for compositor-extension bridges.

use std::collections::HashMap;

use tessera_backend::facets::{KeyBinding, ShortcutAction};

/// Tracks registered global hotkeys by generation-scoped numeric identifier.
#[derive(Debug, Default)]
pub struct BridgeHotkeyBook {
    generation: u16,
    grabbed: HashMap<u32, ShortcutAction>,
}

impl BridgeHotkeyBook {
    /// Creates an empty hotkey book at generation zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the generation counter and returns the base id (`generation << 16`)
    /// for the next registration batch.
    pub fn next_generation_base(&mut self) -> u32 {
        self.generation = self.generation.wrapping_add(1);
        u32::from(self.generation) << 16
    }

    /// Records the `registered_ids` accepted by the compositor for `bindings`
    /// starting at `base`, replacing the previous set. Returns `true` when every
    /// `registered_id` resolved to a binding in `bindings`.
    pub fn record_registered(
        &mut self,
        base: u32,
        bindings: &[KeyBinding],
        registered_ids: &[u32],
    ) -> bool {
        let mut grabbed = HashMap::new();
        for &id in registered_ids {
            let Some(offset) = id.checked_sub(base) else {
                continue;
            };
            if let Ok(index) = usize::try_from(offset)
                && let Some(binding) = bindings.get(index)
            {
                grabbed.insert(id, binding.action);
            }
        }
        let all_known = grabbed.len() == registered_ids.len();
        self.grabbed = grabbed;
        all_known
    }

    /// Clears all recorded hotkey grabs.
    pub fn clear(&mut self) {
        self.grabbed.clear();
    }

    /// Looks up the [`ShortcutAction`] for a triggered compositor hotkey `id`.
    #[must_use]
    pub fn lookup(&self, id: u32) -> Option<ShortcutAction> {
        self.grabbed.get(&id).copied()
    }

    /// Number of currently active hotkey grabs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.grabbed.len()
    }

    /// Whether no hotkey grabs are currently recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.grabbed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_backend::facets::{KeyChord, Modifiers};

    #[test]
    fn hotkey_book_tracks_generations_and_lookups() {
        let mut book = BridgeHotkeyBook::new();
        let base1 = book.next_generation_base();
        let base2 = book.next_generation_base();
        assert_ne!(base1, base2);

        let bindings = [KeyBinding {
            chord: KeyChord {
                key: "j".to_owned(),
                modifiers: Modifiers {
                    super_key: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusClockwise,
        }];
        assert!(book.record_registered(base2, &bindings, &[base2]));
        assert_eq!(book.len(), 1);
        assert_eq!(book.lookup(base2), Some(ShortcutAction::FocusClockwise));
        assert_eq!(book.lookup(base1), None);

        book.clear();
        assert!(book.is_empty());
    }
}
