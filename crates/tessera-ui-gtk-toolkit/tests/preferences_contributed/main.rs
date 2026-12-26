// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! A page an extension contributes, in the plain GTK window: its anchors, a refused entry, the
//! folder chooser, the listener it follows and the failed-save strip.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk-toolkit --test preferences_contributed -- --ignored`.

#[path = "../support/test_env.rs"]
mod test_env;

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::contributed;

/// Runs `scenario` in the plain look, as the live test `test`.
fn run(test: &str, scenario: fn(Rc<dyn GtkLook>, &str)) {
    if !test_env::require_profile(test, &["x11-bare", "x11", "all"]) {
        return;
    }
    let id = format!("gtk.{test}");
    contributed::without_portals();
    tessera_ui_linux_test_support::gtk::synced(move || {
        gtk4::init().expect("GTK display is available");
        scenario(Rc::new(PlainLook), &id);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_contributed_anchors_mount() {
    run("the_contributed_anchors_mount", |look, id| {
        contributed::anchors_mount(look, id);
        contributed::anchors_mount(Rc::new(PlainLook::xfce()), &format!("{id}.xfce"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_contributed_text_keeps_its_text_and_the_focus() {
    run(
        "a_refused_contributed_text_keeps_its_text_and_the_focus",
        contributed::a_refused_text_keeps_its_text_and_the_focus,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_contributed_folder_button_opens_the_native_chooser() {
    run(
        "the_contributed_folder_button_opens_the_native_chooser",
        contributed::the_folder_button_opens_the_native_chooser,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_contributed_listener_line_follows_the_session() {
    run(
        "the_contributed_listener_line_follows_the_session",
        contributed::the_listener_line_follows_the_session,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_contributed_folder_not_saved_raises_the_failed_save_strip() {
    run(
        "a_contributed_folder_not_saved_raises_the_failed_save_strip",
        contributed::a_folder_not_saved_raises_the_failed_save_strip,
    );
}
