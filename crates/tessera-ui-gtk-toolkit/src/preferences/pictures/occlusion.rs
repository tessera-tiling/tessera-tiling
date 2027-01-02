// SPDX-License-Identifier: GPL-3.0-or-later
//! The loop of a picture follows whether its window can be seen, on a window manager that
//! minimizes.

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preferences::pages::previews::sample_preview;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui_linux_test_support::gtk::{pump_for, wait_until, wait_until_within};

use super::picture::Picture;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 200;

fn looping_picture() -> Picture {
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "picture",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
        None,
        5,
        Some(LayoutOptions::default()),
    );
    let picture = Picture::new(gtk4::DrawingArea::new());
    picture.held.borrow_mut().animations = true;
    picture.update(&ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: WIDTH as u32,
            height: HEIGHT as u32,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    ));
    picture
}

/// The picture reaches the asked state and keeps it over many frames of its loop.
#[track_caller]
fn assert_plays(picture: &Picture, plays: bool, when: &str) {
    let armed = || picture.held.borrow().has_armed_timer();
    let shown = || picture.held.borrow().has_prepared_frame();
    assert!(
        wait_until_within(Duration::from_secs(15), || shown() && armed() == plays),
        "{when}: a timer is armed: {}",
        armed()
    );
    pump_for(Duration::from_secs(1));
    assert!(shown(), "{when}: the picture stays");
    assert_eq!(armed(), plays, "{when}: a timer is armed");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_minimized_window_holds_its_picture_still_until_it_is_restored() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let picture = looping_picture();
        let window = gtk4::Window::new();
        window.set_default_size(WIDTH, HEIGHT);
        window.set_child(Some(&picture.area));
        window.present();
        assert_plays(&picture, true, "open");

        let other = gtk4::Window::new();
        other.present();
        assert!(
            wait_until(|| other.is_active() && !window.is_active()),
            "the other window takes the focus"
        );
        assert_plays(&picture, true, "visible without the focus");

        window.minimize();
        assert_plays(&picture, false, "minimized");

        window.unminimize();
        window.present();
        assert_plays(&picture, true, "restored");

        other.destroy();
        window.destroy();
    });
}
