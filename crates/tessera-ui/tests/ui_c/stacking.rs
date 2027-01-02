// SPDX-License-Identifier: GPL-3.0-or-later
//! The stacking each surface declares: the one place that says it. The port that realizes it is
//! `stacking_port.rs`.

use tessera_ui::stacking::{Presentation, Stacking};
use tessera_ui::toolkit::id::Surface;

#[test]
fn only_the_hud_stacks_above_the_windows_of_other_applications() {
    for (surface, stacking) in [
        (Surface::Hud, Stacking::Above),
        (Surface::Preferences, Stacking::Normal),
        (Surface::Tray, Stacking::Normal),
        (Surface::Notification, Stacking::Normal),
        (Surface::Secondary, Stacking::Normal),
    ] {
        assert_eq!(surface.stacking(), stacking, "{surface:?}");
    }
}

/// The presentation of a surface is the core's to declare: the user asked for it, so the
/// window comes to the front and the application activates; the world changed under it, so it
/// is built again where it is and nothing is raised.
#[test]
fn the_core_declares_the_presentation_of_a_surface() {
    assert_eq!(Presentation::user_requested(), Presentation::Front);
    assert_eq!(Presentation::rebuilt(), Presentation::InPlace);
    assert!(Presentation::user_requested().activates());
    assert!(!Presentation::rebuilt().activates());
}

#[test]
fn the_first_window_opens_in_front_and_takes_the_keyboard() {
    assert!(tessera_ui::preferences::welcome::PRESENTATION.activates());
}
