// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` on the GTK provider: the composition root
//! runs `PREFERENCES_RELOADED_ACTION` after an applied reload, and an open preferences window
//! is rebuilt on its page without taking the focus; with no window open nothing opens.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! preferences_window reload::`. Runs in the plain look and, when libadwaita
//! loads, in its look: the two providers share the launcher under test.

#[path = "../reload_scenarios/mod.rs"]
mod reload_scenarios;
use crate::support;

use reload_scenarios as scenarios;

fn each_look(scenario: fn(&str, std::rc::Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>)) {
    gtk4::test_synced(move || {
        for (style, look) in support::looks() {
            scenario(style, look);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_is_answered_and_opens_no_window_by_itself() {
    each_look(scenarios::a_reload_is_answered_and_opens_no_window_by_itself);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on() {
    each_look(scenarios::a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_that_switches_the_language_rebuilds_once() {
    each_look(scenarios::a_reload_that_switches_the_language_rebuilds_once);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_does_not_take_the_focus() {
    each_look(scenarios::a_reload_does_not_take_the_focus);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_waits_until_the_open_dialog_closes() {
    each_look(scenarios::a_reload_waits_until_the_open_dialog_closes);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_language_switch_under_a_waiting_reload_rebuilds_once() {
    each_look(scenarios::a_language_switch_under_a_waiting_reload_rebuilds_once);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_language_switch_waits_until_the_open_dialog_closes() {
    each_look(scenarios::a_language_switch_waits_until_the_open_dialog_closes);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_does_not_wait_for_a_window_that_is_not_a_dialog() {
    each_look(scenarios::a_reload_does_not_wait_for_a_window_that_is_not_a_dialog);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn opening_the_shown_window_keeps_the_open_editor() {
    each_look(scenarios::opening_the_shown_window_keeps_the_open_editor);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn opening_the_shown_window_shows_what_changed_outside_it() {
    each_look(scenarios::opening_the_shown_window_shows_what_changed_outside_it);
}

#[test]
#[ignore = "live session: requires a display"]
fn a_reload_updates_the_organization_header() {
    each_look(scenarios::a_reload_updates_the_organization_header);
}
