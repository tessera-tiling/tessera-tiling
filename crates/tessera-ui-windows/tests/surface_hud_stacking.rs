// SPDX-License-Identifier: GPL-3.0-or-later
//! Stacking contract for surfaces: the core decides `Surface::Hud` is above and
//! `Surface::Preferences` is not.

use tessera_ui::stacking::Stacking;
use tessera_ui::toolkit::id::Surface;

#[test]
fn the_core_says_the_hud_is_above_and_preferences_is_not() {
    assert_eq!(Surface::Hud.stacking(), Stacking::Above);
    assert_eq!(Surface::Preferences.stacking(), Stacking::Normal);
}
