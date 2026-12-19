// SPDX-License-Identifier: GPL-3.0-or-later
//! At 430 px the About copy button keeps its whole label: the button holds the longest word
//! of the catalog text and the label it shows is that text, with no ellipsis, in the catalogs
//! the About page is checked in (`pt-BR` and `en`).
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width
//! about_copy_button::`.

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;

use crate::fixture::open_section_at;
use crate::support::{self, DISPLAY_PROFILES, find_typed, find_widget};
use crate::test_env;

/// The width the About page is captured at.
const WIDTH: i32 = 430;
const HEIGHT: i32 = 900;

/// The natural width of the longest word of `text`, in the widget's own measure.
fn widest_word(text: &str) -> i32 {
    text.split_whitespace()
        .map(|word| {
            gtk4::Label::new(Some(word))
                .measure(gtk4::Orientation::Horizontal, -1)
                .1
        })
        .max()
        .expect("the copy button label has words")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_copy_button_keeps_its_label_whole_at_430_px() {
    if !test_env::require_profile("about_copy_button", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_about_copy_button_keeps_its_label_whole_at_430_px") {
        return;
    }
    support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut faults = Vec::new();
        for locale in ["pt-BR", "en"] {
            let text = Localizer::with_locale(locale).text("ui-button-about-copy");
            let opened = open_section_at("AdwAboutCopy", locale, SectionId::About, WIDTH, HEIGHT);
            let root = opened.window.clone().upcast::<gtk4::Widget>();
            support::settle_page_layout();
            let copy = find_widget(&root, &|widget| {
                widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                    support::button_label(button).as_deref() == Some(text.as_str())
                })
            })
            .unwrap_or_else(|| panic!("{locale}: the About page shows its copy button"));
            let label = find_typed::<gtk4::Label>(&copy)
                .unwrap_or_else(|| panic!("{locale}: the copy button holds a label"));
            if label.text() != text {
                faults.push(format!(
                    "{locale}: the button shows {:?}, not the whole {:?}",
                    label.text(),
                    text
                ));
            }
            if label.layout().is_ellipsized() {
                faults.push(format!(
                    "{locale}: the label {:?} ends in an ellipsis",
                    text
                ));
            }
            let copy_width = copy.width();
            let word = widest_word(&text);
            if copy_width < word {
                faults.push(format!(
                    "{locale}: the button is {copy_width} px wide, under the {word} px of its longest word"
                ));
            }
            opened.window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    })
}
