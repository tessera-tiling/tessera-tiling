// SPDX-License-Identifier: GPL-3.0-or-later
//! A real pointer on the notice cards of the core, for the X11 window and for the layer surface.

use tessera_ui::HudSurface;
use tessera_ui_qt::platform::shim::{self, Root};
use tessera_ui_test_support::conformance::assert_notice_press_with_title;

/// Runs the press checks of the core on `hud`. `click` presses at a point of the window of the
/// card, and `frames` lets the desktop act.
pub fn assert_notice_clicks(
    hud: &dyn HudSurface,
    frames: impl Fn(),
    click: impl Fn(Root, (f64, f64)),
) {
    let root = || shim::top_window("hud").expect("the HUD window is loaded");
    assert_notice_press_with_title(
        hud,
        frames,
        |label, button| {
            let root = root();
            let named: &[&str] = if button {
                &["hudButton0", "hudButton1"]
            } else {
                &["message"]
            };
            let target = named
                .iter()
                .find(|name| root.text_of(name, "text").as_deref() == Some(label))
                .unwrap_or_else(|| panic!("the card does not show {label:?}"));
            let [x, y, width, height] = root.item_rect(target).expect("a drawn part of the card");
            click(root, (x + width / 2.0, y + height / 2.0));
        },
        || root().text_of("hud", "visible").as_deref() == Some("true"),
    );
}
