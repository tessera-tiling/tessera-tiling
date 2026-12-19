// SPDX-License-Identifier: GPL-3.0-or-later
//! The warning shown when Accessibility is granted but no other app's windows can be read:
//! every id is translated and says where to fix it.

use tessera_i18n::{Localizer, shipped_locales};

const IDS: [&str; 4] = [
    "ui-header-window-lists-unreadable",
    "ui-header-window-lists-unreadable-hint",
    "ui-debug-observation-stage-window-list",
    "ui-debug-observation-stage-window-read",
];

#[test]
fn the_unreadable_windows_warning_is_translated_in_every_locale() {
    let english = Localizer::with_locale("en");
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in IDS {
            let text = localizer.text_with(id, &detail());
            assert!(!text.is_empty() && text != id, "{locale}: {id} is missing");
            assert!(!text.contains("$detail"), "{locale}: {id} leaks a variable");
            if locale != "en" {
                assert_ne!(
                    text,
                    english.text_with(id, &detail()),
                    "{locale}: {id} is not translated"
                );
            }
        }
        // The hint names what to do: the full text, not the short header label.
        assert!(
            localizer
                .text("ui-header-window-lists-unreadable-hint")
                .len()
                > localizer.text("ui-header-window-lists-unreadable").len()
        );
    }
}

fn detail() -> tessera_i18n::FluentArgs<'static> {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("detail", "AXWindows");
    args
}
