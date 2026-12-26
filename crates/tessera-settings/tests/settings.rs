// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "accelerators.rs"]
mod accelerators;
#[path = "accent.rs"]
mod accent;
#[path = "chords.rs"]
mod chords;
#[path = "defaults.rs"]
mod defaults;
#[path = "language_preference.rs"]
mod language_preference;
#[path = "shortcuts.rs"]
mod shortcuts;
#[path = "theme_preference.rs"]
mod theme_preference;
#[path = "validation.rs"]
mod validation;

#[test]
fn zero_uses_the_default_small_window_threshold() {
    use tessera_settings::limits::small_window_size;
    assert_eq!(small_window_size(0), 500);
    assert_eq!(small_window_size(387), 387);
}
