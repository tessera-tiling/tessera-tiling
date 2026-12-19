// SPDX-License-Identifier: GPL-3.0-or-later
//! A region about to leave the window hands the keyboard focus on: to the control before it, or,
//! when nothing comes before it, to the first control after it. Tab backwards from the first
//! control would wrap to the last control of the window, and the scrolled page under it would
//! jump to its end (WCAG 2.4.3).
//!
//! The widgets need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_focus_handed_off_a_removed_region::`.

use crate::support;

use crate::support::wait_until;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::widgets::hand_focus_on;

fn window() -> (gtk4::Window, [gtk4::Button; 3]) {
    gtk4::init().expect("GTK display is available");
    let buttons = ["first", "middle", "last"].map(|name| {
        let button = gtk4::Button::with_label(name);
        button.set_widget_name(name);
        button
    });
    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    buttons.iter().for_each(|button| content.append(button));
    let window = gtk4::Window::builder()
        .title("focus hand-off")
        .child(&content)
        .build();
    window.present();
    assert!(wait_until(|| window.is_visible()));
    support::settle_layout();
    (window, buttons)
}

fn focused_name(window: &gtk4::Window) -> Option<String> {
    gtk4::prelude::RootExt::focus(window).map(|w| w.widget_name().to_string())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_focus_goes_to_the_control_before_the_region() {
    gtk4::test_synced(|| {
        let (window, [_, middle, _]) = window();
        middle.grab_focus();
        assert!(wait_until(|| middle.is_focus()));

        hand_focus_on(middle.upcast_ref());
        support::settle_layout();

        assert_eq!(focused_name(&window).as_deref(), Some("first"));
        assert!(middle.is_sensitive(), "the region keeps its sensitivity");
        window.destroy();
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_first_region_hands_the_focus_forward_not_to_the_end() {
    gtk4::test_synced(|| {
        let (window, [first, _, _]) = window();
        first.grab_focus();
        assert!(wait_until(|| first.is_focus()));

        hand_focus_on(first.upcast_ref());
        support::settle_layout();

        assert_eq!(focused_name(&window).as_deref(), Some("middle"));
        assert!(first.is_sensitive(), "the region keeps its sensitivity");
        window.destroy();
    })
}
