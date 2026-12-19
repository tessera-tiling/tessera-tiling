// SPDX-License-Identifier: GPL-3.0-or-later
//! A control that turns itself off while the keyboard is on it must not drop
//! the focus to nothing: GTK clears the focus of a widget that becomes
//! insensitive (`gtk_root_set_focus(root, NULL)`), and the next Tab then starts
//! over at the top of the window and a screen reader announces nothing (WCAG
//! 2.4.3, 2.4.7).
//!
//! The widgets need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_focus_kept_when_a_control_disables::`.

use crate::support;

use crate::support::wait_until;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::widgets::common::set_sensitive_keep_focus;

fn window() -> (gtk4::Window, gtk4::Button, gtk4::Button, gtk4::ListBox) {
    gtk4::init().expect("GTK display is available");

    let first = gtk4::Button::with_label("first");
    first.set_widget_name("first");
    let second = gtk4::Button::with_label("second");
    second.set_widget_name("second");

    let list = gtk4::ListBox::new();
    list.set_widget_name("neighbour-list");
    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&gtk4::Label::new(Some("item"))));
    list.append(&row);

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    content.append(&first);
    content.append(&second);
    content.append(&list);

    let window = gtk4::Window::builder()
        .title("a11y focus baseline")
        .child(&content)
        .build();
    window.present();
    assert!(wait_until(|| window.is_visible()));
    support::settle_layout();

    (window, first, second, list)
}

fn focused_name(window: &gtk4::Window) -> Option<String> {
    gtk4::prelude::RootExt::focus(window).map(|w| w.widget_name().to_string())
}

/// The helper hands the focus to `neighbour` before disabling the control.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_helper_moves_the_focus_to_a_neighbour_that_stays() {
    gtk4::test_synced(|| {
        let (window, first, _second, list) = window();
        first.grab_focus();
        assert!(wait_until(|| first.is_focus()));

        set_sensitive_keep_focus(&first, false, &list);
        support::settle_layout();

        assert_eq!(
            focused_name(&window).as_deref(),
            Some("neighbour-list"),
            "focus moved to the stable neighbour"
        );
        window.destroy();
    })
}

/// A control that was not focused does not steal the focus from another one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_helper_leaves_a_focus_it_does_not_hold_alone() {
    gtk4::test_synced(|| {
        let (window, first, second, list) = window();
        second.grab_focus();
        assert!(wait_until(|| second.is_focus()));

        set_sensitive_keep_focus(&first, false, &list);
        support::settle_layout();

        assert_eq!(
            focused_name(&window).as_deref(),
            Some("second"),
            "focus stayed on the second button"
        );
        window.destroy();
    })
}

/// A control whose neighbour cannot take the focus is owed it back: re-enabling restores it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_helper_restores_focus_it_could_not_hand_over_when_the_control_returns() {
    gtk4::test_synced(|| {
        let (window, first, _second, list) = window();
        first.grab_focus();
        assert!(wait_until(|| first.is_focus()));

        list.set_sensitive(false);
        set_sensitive_keep_focus(&first, false, &list);
        support::settle_layout();
        assert!(gtk4::prelude::RootExt::focus(&window).is_none());

        set_sensitive_keep_focus(&first, true, &list);
        support::settle_layout();

        assert_eq!(
            focused_name(&window).as_deref(),
            Some("first"),
            "focus restored to the returned control"
        );
        window.destroy();
    })
}

/// Re-enabling must not take a focus the reader never lost through the helper.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_helper_does_not_steal_the_focus_when_the_control_returns() {
    gtk4::test_synced(|| {
        let (window, first, _second, list) = window();
        first.grab_focus();
        assert!(wait_until(|| first.is_focus()));

        // GTK's own disable drops the focus to nowhere; the helper owes nothing.
        first.set_sensitive(false);
        support::settle_layout();
        assert!(gtk4::prelude::RootExt::focus(&window).is_none());

        set_sensitive_keep_focus(&first, true, &list);
        support::settle_layout();

        assert!(
            focused_name(&window).is_none(),
            "re-enabling alone must not grab the focus"
        );
        window.destroy();
    })
}
