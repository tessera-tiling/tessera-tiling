// SPDX-License-Identifier: GPL-3.0-or-later
//! The press on a notice card of GTK.

use super::*;

/// The shared check of the press on a notice card, with the release GTK reports to the gesture of
/// the card.
pub fn assert_notice_press(hud: &LiveHud) {
    use tessera_ui::HudSurface;
    hud.hud.set_timeout(std::time::Duration::from_secs(8));
    let press = || {
        let gesture = hud
            .card()
            .expect("the window holds the card")
            .observe_controllers()
            .iter::<gtk4::EventController>()
            .filter_map(Result::ok)
            .find_map(|controller| controller.downcast::<gtk4::GestureClick>().ok())
            .expect("the card hears a click");
        gesture.emit_by_name::<()>("released", &[&1i32, &1.0f64, &1.0f64]);
    };
    tessera_ui_test_support::conformance::assert_notice_press(
        &hud.hud,
        settle_layout,
        press,
        || hud.hud.window().is_visible(),
    );
}
