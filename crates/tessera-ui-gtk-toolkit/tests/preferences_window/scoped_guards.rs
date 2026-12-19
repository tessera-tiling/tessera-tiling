// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window is worded from the language of the model it opens with, not from a
//! process-wide language: two windows in two languages stand side by side in one process.

use crate::support::OpenPreferences;
use gtk4::prelude::*;
use tessera_i18n::Localizer;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn windows_in_two_languages_open_together_each_in_its_own() {
    gtk4::test_synced(|| {
        let portuguese = OpenPreferences::open("together", "pt-BR");
        let english = OpenPreferences::open("together", "en");

        for (open, locale) in [(&english, "en"), (&portuguese, "pt-BR")] {
            assert_eq!(
                open.window.title().as_deref(),
                Some(
                    Localizer::with_locale(locale)
                        .text("ui-preferences-title")
                        .as_str()
                ),
                "the window built for {locale} is worded in {locale}"
            );
        }
        assert_ne!(
            english.window.title(),
            portuguese.window.title(),
            "the two languages word the title differently"
        );
    });
}
