// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! A page an extension contributes, in the libadwaita window: its anchors, a refused entry, the
//! folder chooser, the listener it follows and the failed-save strip.
//!
//! A binary of its own: its GTK opens the in-process folder chooser
//! (`contributed::without_portals`), which the other preferences tests must not inherit.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_contributed -- --ignored`.

#[path = "../support/preferences_contributed.rs"]
mod support;

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_linux_test_support::gtk::contributed;

use crate::support::{adwaita_look, require_adwaita_display};

/// Runs `scenario` in the libadwaita look, as the live test `test`.
fn run(test: &'static str, scenario: fn(Rc<dyn GtkLook>, &str)) {
    // Before the guard: loading the libadwaita look starts GTK.
    contributed::without_portals();
    if !require_adwaita_display(test) {
        return;
    }
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        scenario(adwaita_look(), &format!("adw.{test}"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_contributed_anchors_mount() {
    run("the_contributed_anchors_mount", contributed::anchors_mount);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_contributed_sheet_opened_while_it_closes_stays_open() {
    run(
        "a_contributed_sheet_opened_while_it_closes_stays_open",
        contributed::a_sheet_opened_while_it_closes_stays_open,
    );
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
