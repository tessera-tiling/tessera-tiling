// SPDX-License-Identifier: GPL-3.0-or-later
//! Real clicks on the notice cards in their own X window, with another window in use.

use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::HudSurface as _;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::QtHud;

#[path = "../support/notice_press.rs"]
mod notice_press;

use crate::{support, x11};

fn xdotool(args: &[&str]) -> String {
    let output = std::process::Command::new("xdotool")
        .args(args)
        .output()
        .expect("xdotool runs");
    assert!(
        output.status.success(),
        "xdotool {args:?}: {}",
        output.status
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

crate::support::qt_tests! {
    /// Red when a click on a button runs nothing, the wrong action or two, when a click on the
    /// text runs one or closes the card, and when a card takes the focus of the window in use.
    fn only_the_buttons_of_a_notice_act_and_the_window_in_use_keeps_the_focus() {
        let (_state, in_use) = crate::window::open("en", |_| Ok(()));
        let hud = QtHud::detached(
            Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(Rect::new(0, 0, 800, 600).expect("a work area"));
        xdotool(&["windowfocus", "--sync", &in_use.window_id().to_string()]);
        support::settle();
        let focus = || (xdotool(&["getwindowfocus", "-f"]), xdotool(&["getactivewindow"]));
        let before = focus();
        notice_press::assert_notice_clicks(
            &hud,
            || {
                support::settle();
                assert_eq!(focus(), before, "a card took the focus");
            },
            |root, (x, y)| {
                let id = root.window_id();
                let width: f64 = root
                    .text_of("hud", "width")
                    .and_then(|text| text.parse().ok())
                    .expect("the window of the card has a width");
                let scale = f64::from(x11::geometry(id).0) / width;
                let pixel = |at: f64| (at * scale).round().to_string();
                xdotool(&["mousemove", "--window", &id.to_string(), &pixel(x), &pixel(y)]);
                support::settle();
                xdotool(&["click", "1"]);
            },
        );
        hud.destroy();
        assert!(in_use.set_bool("visible", false));
        support::settle();
    }
}
