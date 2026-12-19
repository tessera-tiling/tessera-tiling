// SPDX-License-Identifier: GPL-3.0-or-later
//! At the narrow width the libadwaita header title is shown whole ("Tess…"): the state
//! text beside the switch gives way to it, and no label of the
//! title ends in an ellipsis, in every shipped catalog.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1 header_title_narrow::`.

use crate::fixture::open_at;
use crate::support::{
    self, DISPLAY_PROFILES, collect_labels, en_localizer, find_widget, wait_until,
};
use crate::test_env;

/// The narrowest width the core opens the window at.
const WIDTH: i32 = WindowSpec::PREFERENCES.narrow_width() as i32;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::WindowSpec;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_header_title_is_not_cut_off_at_the_narrow_width() {
    if !test_env::require_profile("header_title_narrow", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_header_title_is_not_cut_off_at_the_narrow_width") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut faults = Vec::new();
        for locale in tessera_i18n::shipped_locales() {
            let opened = open_at("AdwHeaderTitle", locale, WIDTH, 700);
            let window = opened.window.clone();
            support::settle_for(60, std::time::Duration::from_millis(10));
            let root = window.clone().upcast::<gtk4::Widget>();
            let title = find_widget(&root, &|widget| widget.widget_name() == "section-title")
                .unwrap_or_else(|| panic!("{locale}: the header has a window title"));
            let mut labels = Vec::new();
            collect_labels(&title, &mut labels);
            let shown = labels
                .iter()
                .filter(|label| label.is_mapped() && !label.text().is_empty())
                .collect::<Vec<_>>();
            assert!(!shown.is_empty(), "{locale}: the title shows no text");
            for label in shown {
                if label.layout().is_ellipsized() {
                    faults.push(format!(
                        "{locale}: '{}' is cut off at {WIDTH} px",
                        label.text()
                    ));
                }
            }
            window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    })
}

/// The texts the header title shows.
fn shown_title(root: &gtk4::Widget) -> Vec<String> {
    let title = find_widget(root, &|widget| widget.widget_name() == "section-title")
        .expect("the header has a window title");
    let mut labels = Vec::new();
    collect_labels(&title, &mut labels);
    labels
        .iter()
        .filter(|label| label.is_mapped() && !label.text().is_empty())
        .map(|label| label.text().to_string())
        .collect()
}

/// The header names the open section, not the application, and follows the section chosen in
/// the compact selector (the window title for the window manager stays the application's).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_header_title_is_the_open_section() {
    if !test_env::require_profile("the_header_title_is_the_open_section", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_header_title_is_the_open_section") {
        return;
    }
    crate::support::synced(|| {
        let english = en_localizer();
        let opened = open_at("AdwHeaderState.section", "en", WIDTH, 700);
        let window = opened.window.clone();
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = support::section_stack(&root);
        // The section the stack shows, named in English: what the header must say.
        let section = || {
            let shown = stack.visible_child_name().expect("a section is open");
            SectionId::all()
                .iter()
                .find(|section| section.id() == shown)
                .expect("the stack shows a known section")
                .title(&english)
        };
        let first = section();
        assert_eq!(shown_title(&root), std::slice::from_ref(&first));
        assert_ne!(first, english.text("ui-preferences-title"));
        assert_eq!(
            window.title().as_deref(),
            Some(english.text("ui-preferences-title").as_str()),
            "the window manager keeps the application title"
        );

        let selector = find_widget(&root, &|widget| widget.is::<gtk4::DropDown>())
            .and_downcast::<gtk4::DropDown>()
            .expect("the compact selector");
        selector.set_selected(if selector.selected() == 1 { 2 } else { 1 });
        assert!(
            wait_until(|| section() != first && shown_title(&root) == [section()]),
            "the header follows the section chosen: {:?}",
            shown_title(&root)
        );
        window.destroy();
    })
}

/// The state text beside the switch is hidden in the whole narrow form (up to the core's compact
/// width), not only below its tight width, and shown again in the wide one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_state_text_is_hidden_up_to_the_compact_width() {
    if !test_env::require_profile(
        "the_state_text_is_hidden_up_to_the_compact_width",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_state_text_is_hidden_up_to_the_compact_width") {
        return;
    }
    crate::support::synced(|| {
        let spec = WindowSpec::PREFERENCES;
        for (id, width, shown) in [
            ("narrow", spec.compact_width() as i32, false),
            ("wide", spec.width() as i32, true),
        ] {
            let opened = open_at(&format!("AdwHeaderState.{id}"), "en", width, 700);
            let window = opened.window.clone();
            let state = support::find_named(&window.clone().upcast(), "application.tiling-state")
                .and_downcast::<gtk4::Label>()
                .expect("the header names the state in text");
            assert!(
                wait_until(|| state.is_visible() == shown),
                "{width} px: the state text is {}",
                if shown { "shown" } else { "hidden" }
            );
            window.destroy();
        }
    })
}
