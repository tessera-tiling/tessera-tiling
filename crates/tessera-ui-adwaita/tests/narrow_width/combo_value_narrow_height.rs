// SPDX-License-Identifier: GPL-3.0-or-later
//! In the narrowest window that is not compact, the value label of a libadwaita dropdown row
//! sits beside the title in a page column too narrow for both, and wraps between words; the
//! row grows to show every line. The label is allocated at least the height it asks for at the
//! width it is given, and lies inside its row, in every shipped catalog. The compact form
//! (the value under the title, on the whole row) is the second test.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1 combo_value_narrow_height::`.

use crate::fixture::open_at;
use crate::support::{self, DISPLAY_PROFILES, collect_labels, section_stack, wait_until};
use crate::test_env;

const WIDTH: i32 = WindowSpec::PREFERENCES.compact_width() as i32;
const HEIGHT: i32 = WindowSpec::PREFERENCES.height() as i32;

/// The narrowest window that is not compact. The window is held at one width (`hold_width`), so
/// a default size alone changes nothing; this width keeps the value beside the title while the
/// page column is too narrow for the subtitle and the value, so the value wraps. In the wide
/// window the row has room for both and nothing wraps.
const BESIDE_WIDTH: i32 = WindowSpec::PREFERENCES.compact_width() as i32 + 40;

use gtk4::prelude::*;
use tessera_ui::toolkit::layout::WindowSpec;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wrapped_dropdown_value_is_allocated_the_height_it_asks_for() {
    if !test_env::require_profile("combo_value_narrow_height", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("a_wrapped_dropdown_value_is_allocated_the_height_it_asks_for")
    {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut faults = Vec::new();
        let mut wrapped_seen = 0;
        for locale in tessera_i18n::shipped_locales() {
            let opened = open_at("AdwComboHeight", locale, BESIDE_WIDTH, HEIGHT);
            let window = opened.window.clone();
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = section_stack(&root);
            stack.set_visible_child_name("application");
            assert!(wait_until(
                || stack.visible_child_name().as_deref() == Some("application")
            ));
            support::settle_for(80, std::time::Duration::from_millis(10));

            let mut rows = Vec::new();
            collect_rows(&root, &mut rows);
            assert!(!rows.is_empty(), "{locale}: the page has dropdown rows");
            for row in rows.iter().filter(|row| row.is_mapped()) {
                let mut labels = Vec::new();
                collect_labels(row, &mut labels);
                for label in labels
                    .iter()
                    .filter(|label| label.is_mapped() && is_value_label(label))
                {
                    if label.layout().line_count() > 1 {
                        wrapped_seen += 1;
                    }
                    let allocated = label.height();
                    let (_, natural, _, _) =
                        label.measure(gtk4::Orientation::Vertical, label.width());
                    if allocated < natural {
                        faults.push(format!(
                        "{locale}: '{}' is allocated {allocated} px of the {natural} px it asks for at {} px wide",
                        label.text(),
                        label.width()
                    ));
                    }
                    let bounds = label.compute_bounds(row);
                    if bounds.is_none_or(|b| {
                        b.y() < -0.5 || b.y() + b.height() > row.height() as f32 + 0.5
                    }) {
                        faults.push(format!(
                            "{locale}: '{}' ({bounds:?}) is not inside its {} px high row",
                            label.text(),
                            row.height()
                        ));
                    }
                }
            }
            window.destroy();
        }
        assert!(
            wrapped_seen > 0,
            "no dropdown value wrapped over more than one line: the test measures nothing"
        );
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}

/// The value label is the one the look made wrap and marked as the row's value; the row's
/// title and subtitle wrap too, and say nothing about the value.
fn is_value_label(label: &gtk4::Label) -> bool {
    label.wraps() && label.has_css_class("tessera-combo-value") && label.max_width_chars() == -1
}

fn collect_rows(widget: &gtk4::Widget, out: &mut Vec<gtk4::Widget>) {
    if widget.type_().name() == "AdwComboRow" {
        out.push(widget.clone());
        return;
    }
    let mut child = widget.first_child();
    while let Some(node) = child {
        collect_rows(&node, out);
        child = node.next_sibling();
    }
}

/// At compact width every titled dropdown row puts its value under its text, on the whole width
/// of the row, in every shipped catalog.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_choice_row_puts_the_drop_down_under_its_text_at_compact_width() {
    if !test_env::require_profile("combo_value_narrow_height", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "a_choice_row_puts_the_drop_down_under_its_text_at_compact_width",
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut faults = Vec::new();
        for locale in tessera_i18n::shipped_locales() {
            let opened = open_at("AdwComboUnder", locale, WIDTH, HEIGHT);
            let window = opened.window.clone();
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = section_stack(&root);
            stack.set_visible_child_name("application");
            assert!(wait_until(
                || stack.visible_child_name().as_deref() == Some("application")
            ));
            support::settle_for(80, std::time::Duration::from_millis(10));

            let mut rows = Vec::new();
            collect_rows(&root, &mut rows);
            assert!(!rows.is_empty(), "{locale}: the page has dropdown rows");
            for row in rows.iter().filter(|row| row.is_mapped()) {
                let mut labels = Vec::new();
                collect_labels(row, &mut labels);
                let title = labels
                    .iter()
                    .find(|label| label.css_classes().iter().any(|c| c == "title"))
                    .expect("the row has its title");
                let value = labels
                    .iter()
                    .find(|label| label.is_mapped() && is_value_label(label))
                    .expect("the row shows its value");
                let title_rect = title.compute_bounds(row).expect("the title is laid out");
                let value_rect = value.compute_bounds(row).expect("the value is laid out");
                if value_rect.y() < title_rect.y() + title_rect.height() - 0.5 {
                    faults.push(format!(
                    "{locale}: the value '{}' ({value_rect:?}) is not under the title '{}' ({title_rect:?})",
                    value.text(),
                    title.text()
                ));
                }
                // The value starts at the left of the row, under the title, not at the arrow.
                if value_rect.x() > row.width() as f32 / 2.0 {
                    faults.push(format!(
                        "{locale}: the value '{}' starts at {} px in a {} px row",
                        value.text(),
                        value_rect.x(),
                        row.width()
                    ));
                }
            }
            window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}
