// SPDX-License-Identifier: GPL-3.0-or-later
//! The current value of the Language row in the libadwaita look is whole at
//! the widths the window is used at: "Automático (seguir o
//! sistema)" and its siblings were cut to "Autom…" when the window was
//! narrower than it is now, in a row that had the room. No label of the row
//! ends in an ellipsis, in any shipped catalog.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1 language_combo_value::`.

use crate::fixture::open_at;
use crate::support::{
    self, DISPLAY_PROFILES, collect_labels, find_widget, section_stack, wait_until,
};
use crate::test_env;
use tessera_ui::preferences::edit::ControlId;

const WIDTHS: &[i32] = &[tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32];

use gtk4::prelude::*;

/// The labels of the language row at each of `widths`, in every catalog, that are cut off
/// (and, when `one_line`, those of the value that wrap).
fn faults_at(widths: &[i32], one_line: bool) -> Vec<String> {
    gtk4::init().expect("GTK display is available");
    let mut faults = Vec::new();
    for width in widths {
        for locale in tessera_i18n::shipped_locales() {
            let opened = open_at("AdwLanguageValue", locale, *width, 760);
            let window = opened.window.clone();
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = section_stack(&root);
            stack.set_visible_child_name("application");
            assert!(wait_until(
                || stack.visible_child_name().as_deref() == Some("application")
            ));
            support::settle_for(60, std::time::Duration::from_millis(10));

            let anchor = find_widget(&root, &|widget| {
                widget.widget_name() == ControlId::Language.id()
            })
            .unwrap_or_else(|| panic!("{locale}: the page has the language row"));
            let mut labels = Vec::new();
            collect_labels(&anchor, &mut labels);
            let value = labels
                .iter()
                .filter(|label| label.is_mapped() && !label.text().is_empty())
                .collect::<Vec<_>>();
            assert!(
                !value.is_empty(),
                "{locale} at {width} px: the row shows no text"
            );
            for label in value {
                if label.layout().is_ellipsized() {
                    faults.push(format!(
                        "{locale} at {width} px: '{}' is cut off ({} px wide)",
                        label.text(),
                        label.width()
                    ));
                }
                // The value is the label that wraps with a minimum width; the title and the
                // explanation wrap too, and may take several lines.
                let is_value = label.wraps()
                    && label.width_chars() == tessera_ui::toolkit::layout::VALUE_TEXT_MIN_CHARS;
                if one_line && is_value && label.layout().line_count() > 1 {
                    faults.push(format!(
                        "{locale} at {width} px: '{}' wraps over {} lines",
                        label.text(),
                        label.layout().line_count()
                    ));
                }
            }
            window.destroy();
        }
    }

    faults
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_language_value_is_not_cut_off_in_any_catalog() {
    if !test_env::require_profile("language_combo_value", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_language_value_is_not_cut_off_in_any_catalog") {
        return;
    }
    let faults = crate::support::synced(|| faults_at(WIDTHS, false));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The drop-down of the row is under its text at the compact width: its value has the whole
/// width of the row, one line in every catalog.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_language_value_is_one_line_at_400_px() {
    if !test_env::require_profile("language_combo_value", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("the_language_value_is_one_line_at_400_px") {
        return;
    }
    let faults = crate::support::synced(|| {
        faults_at(
            &[tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32],
            true,
        )
    });
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
