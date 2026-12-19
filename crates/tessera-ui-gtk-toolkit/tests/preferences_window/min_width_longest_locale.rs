// SPDX-License-Identifier: GPL-3.0-or-later
//! The new pages at the redesign's minimum width (1120 px, `WINDOW_WIDTH`) in the longest
//! catalogs, German and Russian: no shown label is ellipsized (a label whose tooltip carries
//! the whole text gives way by design), no page scrolls sideways, and no page asks for more
//! width than it is given.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test
//! preferences_window min_width_longest_locale -- --test-threads=1`.

use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;

/// The redesign's minimum width (`WINDOW_WIDTH` in `tessera-ui/src/preferences.rs`).
const WIDTH: i32 = 1120;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_new_pages_fit_at_the_minimum_width_in_the_longest_locale() {
    support::each_look(|style, look| {
        let mut faults = Vec::new();
        for locale in ["de", "ru"] {
            let open = support::new_pages(Rc::clone(look))
                .id(&format!(
                    "MinWidthNewPages.{style}.{}",
                    locale.replace('-', "")
                ))
                .locale(locale)
                .size(WIDTH, 900)
                .open();
            for section in support::NEW_PAGES {
                faults.extend(
                    support::cut_on_page(&open, section)
                        .into_iter()
                        .map(|cut| format!("{style} {locale} {cut}")),
                );
            }
            open.window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}
