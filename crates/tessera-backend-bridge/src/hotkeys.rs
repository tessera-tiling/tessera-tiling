// SPDX-License-Identifier: GPL-3.0-or-later
//! Generation-scoped hotkey booking for compositor-extension bridges.

use std::collections::HashMap;

use tessera_backend::facets::{KeyBinding, ShortcutAction};

/// The last generation: with it the largest id, `generation << 16` and its 16 bits, is `i32::MAX`.
const LAST_GENERATION: u16 = i16::MAX as u16;

/// Tracks registered global hotkeys by generation-scoped numeric identifier.
#[derive(Debug)]
pub struct BridgeHotkeyBook {
    generation: u16,
    grabbed: HashMap<u32, ShortcutAction>,
}

impl Default for BridgeHotkeyBook {
    /// Starts at a generation of its own: a compositor script can still send an id that it got
    /// from an earlier process, and that id must name nothing here.
    fn default() -> Self {
        let mut seed = [0; 2];
        if getrandom::fill(&mut seed).is_err() {
            seed = (std::process::id() as u16).to_ne_bytes();
        }
        Self::starting_at(u16::from_ne_bytes(seed))
    }
}

impl BridgeHotkeyBook {
    fn starting_at(seed: u16) -> Self {
        Self {
            generation: seed % LAST_GENERATION,
            grabbed: HashMap::new(),
        }
    }

    /// Creates an empty hotkey book.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the generation counter and returns the base id (`generation << 16`)
    /// for the next registration batch. Generations run from 1 to `LAST_GENERATION` and start
    /// over, so no id is 0 and each one fits a signed 32-bit value.
    pub fn next_generation_base(&mut self) -> u32 {
        self.generation = self.generation % LAST_GENERATION + 1;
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

    #[test]
    fn an_id_of_an_earlier_process_names_nothing() {
        let binding = |key: &str, action| KeyBinding {
            chord: KeyChord {
                key: key.to_owned(),
                modifiers: Modifiers {
                    super_key: true,
                    ..Modifiers::NONE
                },
            },
            action,
        };
        let earlier = BridgeHotkeyBook::starting_at(4).next_generation_base();
        let mut book = BridgeHotkeyBook::starting_at(9);
        let base = book.next_generation_base();
        let bindings = [binding("j", ShortcutAction::ToggleFloat)];
        assert!(book.record_registered(base, &bindings, &[base]));
        assert_eq!(book.lookup(earlier), None);
    }

    #[test]
    fn two_processes_start_at_different_generations() {
        let bases: std::collections::HashSet<u32> = (0..8)
            .map(|_| BridgeHotkeyBook::new().next_generation_base())
            .collect();
        assert!(bases.len() > 1, "{bases:?}");
    }

    #[test]
    fn every_id_is_above_zero_and_fits_a_signed_32_bit_value() {
        for seed in [0, 1, LAST_GENERATION - 1, LAST_GENERATION, u16::MAX] {
            let mut book = BridgeHotkeyBook::starting_at(seed);
            for _ in 0..=2 * u32::from(LAST_GENERATION) {
                let base = book.next_generation_base();
                assert!(base > 0, "seed {seed}");
                assert!(i32::try_from(base + 0xFFFF).is_ok(), "seed {seed}: {base}");
            }
        }
    }
}
