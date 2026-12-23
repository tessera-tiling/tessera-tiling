// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` on the libadwaita provider: the provider's
//! runtime is the GTK one with the libadwaita look, so the reload action it registers and the
//! rebuild of the open window are the GTK crate's, drawn here with libadwaita's rows. The
//! scenarios are the GTK test's (`tessera-ui-gtk-toolkit/tests/reload_scenarios`).
//!
//! The window needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_reload -- --test-threads=1`.

use tessera_ui_linux_test_support::reload_scenarios as scenarios;

use crate::support::{adwaita_look, libadwaita_or_unrun};

fn run(
    test: &str,
    scenario: fn(&str, std::rc::Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>),
) {
    if !libadwaita_or_unrun(test) {
        return;
    }
    crate::support::synced(move || scenario("adwaita", adwaita_look()));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_is_answered_and_opens_no_window_by_itself() {
    run(
        "a_reload_is_answered_and_opens_no_window_by_itself",
        scenarios::a_reload_is_answered_and_opens_no_window_by_itself,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on() {
    run(
        "a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on",
        scenarios::a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_that_switches_the_language_rebuilds_once() {
    run(
        "a_reload_that_switches_the_language_rebuilds_once",
        scenarios::a_reload_that_switches_the_language_rebuilds_once,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_does_not_take_the_focus() {
    run(
        "a_reload_does_not_take_the_focus",
        scenarios::a_reload_does_not_take_the_focus,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_waits_until_the_open_dialog_closes() {
    run(
        "a_reload_waits_until_the_open_dialog_closes",
        scenarios::a_reload_waits_until_the_open_dialog_closes,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_language_switch_under_a_waiting_reload_rebuilds_once() {
    run(
        "a_language_switch_under_a_waiting_reload_rebuilds_once",
        scenarios::a_language_switch_under_a_waiting_reload_rebuilds_once,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_language_switch_waits_until_the_open_dialog_closes() {
    run(
        "a_language_switch_waits_until_the_open_dialog_closes",
        scenarios::a_language_switch_waits_until_the_open_dialog_closes,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_does_not_wait_for_a_window_that_is_not_a_dialog() {
    run(
        "a_reload_does_not_wait_for_a_window_that_is_not_a_dialog",
        scenarios::a_reload_does_not_wait_for_a_window_that_is_not_a_dialog,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn opening_the_shown_window_keeps_the_open_editor() {
    run(
        "opening_the_shown_window_keeps_the_open_editor",
        scenarios::opening_the_shown_window_keeps_the_open_editor,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn opening_the_shown_window_shows_what_changed_outside_it() {
    run(
        "opening_the_shown_window_shows_what_changed_outside_it",
        scenarios::opening_the_shown_window_shows_what_changed_outside_it,
    );
}

#[test]
#[ignore = "live session: requires a display"]
fn a_reload_updates_the_organization_header() {
    run(
        "a_reload_updates_the_organization_header",
        scenarios::a_reload_updates_the_organization_header,
    );
}
