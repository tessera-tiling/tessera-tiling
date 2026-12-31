// SPDX-License-Identifier: GPL-3.0-or-later
//! What a reader hears of an edit made with the keyboard. The accessibility registry is needed.

use tessera_i18n::Localizer;
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::application;
use tessera_ui_linux_test_support::gtk::atspi::registry_or_unrun;
use tessera_ui_linux_test_support::gtk::behavior::{KeyedWindow, live};
use tessera_ui_test_support::conformance::{
    assert_changed_values_are_read, assert_moved_rule_is_heard, assert_rule_result_is_heard,
};
use tessera_ui_test_support::test_support::test_env;

fn check(test: &'static str, suite: fn(&mut KeyedWindow, &Localizer)) {
    if !test_env::require_profile(test, &["all"]) {
        return;
    }
    live(test, move || {
        if registry_or_unrun(test) && libadwaita_or_unrun(test) {
            let app = application(format!("app.tesseratiling.test.adwaita_{test}"));
            let mut window = KeyedWindow::new(&app, adwaita_look());
            suite(&mut window, &Localizer::with_locale("en"));
        }
    });
}

/// Red when a control keeps its old value for a reader after the keys changed it, or gives none.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reader_hears_the_new_value_of_a_control() {
    check(
        "a_reader_hears_the_new_value_of_a_control",
        assert_changed_values_are_read,
    );
}

/// Red when the result of the rule tester is no status.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reader_hears_the_result_of_the_rule_tester() {
    check(
        "a_reader_hears_the_result_of_the_rule_tester",
        assert_rule_result_is_heard,
    );
}

/// Red when Alt and Down do not move the rule, when its new place is not announced, and when the
/// keyboard leaves the rule.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reader_hears_the_new_place_of_a_moved_rule() {
    check(
        "a_reader_hears_the_new_place_of_a_moved_rule",
        assert_moved_rule_is_heard,
    );
}
