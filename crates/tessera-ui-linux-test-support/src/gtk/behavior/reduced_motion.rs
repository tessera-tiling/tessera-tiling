// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reduced motion setting of the desktop does to a notice card and to the pictures of
//! the layouts, also when it changes while the program runs.

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_ui::SectionId;
use tessera_ui::hud::{Hud, HudNotice, HudSurface as _};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::test_support::test_env;

use super::super::{pump_for, wait_until};
use super::{LiveHud, OpenPreferences, descendants, painted_pixels, pump_frames};

fn allow_motion(allowed: bool) {
    gtk4::Settings::default()
        .expect("GTK settings")
        .set_gtk_enable_animations(allowed);
}

/// Shows a layout card with the motion on and off by turns. With the motion off the card stands
/// at full strength at once, and its first frame is the picture it keeps. GTK fades a window only
/// on a compositing display; without one the test reports `UNRUN`.
pub fn assert_card_without_motion(test: &str, hud: &LiveHud, words: &tessera_i18n::Localizer) {
    let window = hud.hud.window();
    if !WidgetExt::display(window).is_composited() {
        test_env::unrun(
            test,
            "compositor",
            "GTK fades a window only on a compositing display (x11-xfwm4-compositor)",
        );
        return;
    }
    hud.hud.set_timeout(Duration::from_secs(60));
    let notice = HudNotice::layout_card(LayoutId::Tall, Some("Work"), Some(3), words);
    let tree = Hud::tree(&notice);
    for moves in [true, false, true, false] {
        allow_motion(moves);
        hud.hud.show(&tree);
        assert_eq!(
            window.opacity() < 1.0,
            moves,
            "the card starts to fade in only with the motion on"
        );
        pump_frames(window, 1);
        if !moves {
            let card = hud.card().expect("the card");
            let first = painted_pixels(&card);
            pump_for(Duration::from_millis(500));
            assert!(
                first == painted_pixels(&card),
                "the first frame of the card is not the picture it keeps"
            );
        }
        hud.hud.driver().hide();
    }
}

/// Turns the motion off under the open Layouts page of `look`: every picture then paints the same
/// pixels in two later frames.
pub fn assert_pictures_without_motion(look: Rc<dyn GtkLook>) {
    allow_motion(true);
    let open = OpenPreferences::builder(look)
        .id("picturesWithoutMotion")
        .size(1120, 900)
        .open();
    let page = open.page(SectionId::Layouts);
    let pictures: Vec<_> = descendants(&page)
        .into_iter()
        .filter(|widget| widget.has_css_class("tessera-preview") && widget.is_drawable())
        .collect();
    assert!(!pictures.is_empty(), "the page shows its pictures");
    let paint = || pictures.iter().map(painted_pixels).collect::<Vec<_>>();
    let drawn = |pixels: &[u8]| pixels.iter().any(|channel| *channel != 0);
    allow_motion(false);
    assert!(
        wait_until(|| paint().iter().all(|pixels| drawn(pixels))),
        "every picture is painted"
    );
    // A new picture replaces the moving one in a frame of its own.
    pump_frames(&open.window, 3);
    let before = paint();
    pump_for(Duration::from_millis(400));
    assert!(
        before == paint(),
        "a picture of a layout moves with the motion off"
    );
}
