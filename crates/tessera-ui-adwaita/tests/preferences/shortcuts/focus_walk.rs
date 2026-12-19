// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use crate::rules::focus_walk;

/// Whether `widget` is the recorder of a command: a button, not a chip of the filter.
fn is_recorder(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Button>() && !widget.is::<gtk4::ToggleButton>()
}

/// The names of the recorder buttons of `widgets`, in the order given.
fn recorders(widgets: &[gtk4::Widget]) -> Vec<String> {
    widgets
        .iter()
        .filter(|widget| is_recorder(widget))
        .map(|widget| widget.widget_name().to_string())
        .filter(|name| name.starts_with("shortcuts."))
        .collect()
}

/// Tab walks the recorder of every command the page draws, in the order it draws them, and
/// Shift+Tab walks the same ones in the exact reverse: no recorder swallows the key and keeps the
/// reader inside the page (WCAG 2.1.1, 2.1.2).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_and_shift_tab_walk_the_recorder_of_every_command_in_drawn_order() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            // As drawn: top to bottom, the way the page reads, not the order of the widget tree.
            let mut shown: Vec<(f64, gtk4::Widget)> = support::widgets_under(&page)
                .into_iter()
                .filter(|widget| is_recorder(widget) && widget.is_mapped())
                .filter(|widget| widget.widget_name().starts_with("shortcuts."))
                .filter_map(|widget| {
                    let at = widget.compute_point(&page, &gtk4::graphene::Point::zero())?;
                    Some((f64::from(at.y()) * 1e4 + f64::from(at.x()), widget))
                })
                .collect();
            shown.sort_by(|a, b| a.0.total_cmp(&b.0));
            let drawn: Vec<String> = shown
                .iter()
                .map(|(_, widget)| widget.widget_name().to_string())
                .collect();
            assert!(!drawn.is_empty(), "{style}: the page draws recorders");
            let filter = find_widget(&page, &|widget| widget.is::<gtk4::Editable>())
                .expect("the page has its filter");

            filter.grab_focus();
            settle();
            let forward = recorders(&focus_walk(&open.window, "Tab"));
            filter.grab_focus();
            settle();
            let backward = recorders(&focus_walk(&open.window, "shift+Tab"));

            assert_eq!(forward, drawn, "{style}: Tab follows the page");
            let mut reversed = drawn.clone();
            reversed.reverse();
            assert_eq!(
                backward, reversed,
                "{style}: Shift+Tab is the exact reverse"
            );
        }
    });
}

/// The whole section is walked, not only its recorders: the chips of the filters and the toggle
/// of the base combinations are stops too, so a reader reaches every control of the page with
/// the keyboard (WCAG 2.1.1).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_walks_the_chips_of_the_filters_and_the_toggle_of_the_base_combinations() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let filter = find_widget(&page, &|widget| widget.is::<gtk4::Editable>())
                .expect("the page has its filter");
            filter.grab_focus();
            settle();

            let walk = focus_walk(&open.window, "Tab");
            let chips: Vec<&gtk4::Widget> = walk
                .iter()
                .filter(|widget| widget.is::<gtk4::ToggleButton>())
                .collect();
            assert!(
                !chips.is_empty(),
                "{style}: Tab reaches the chips of the filters"
            );
            let named = |text: &str| {
                chips.iter().any(|chip| {
                    chip.downcast_ref::<gtk4::ToggleButton>()
                        .and_then(|chip| chip.label())
                        .is_some_and(|label| label == text)
                })
            };
            assert!(
                named(&en("ui-shortcuts-filter-all")),
                "{style}: the chip of every command is a stop"
            );
            let bases =
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .expect("the toggle of the base combinations exists");
            assert!(
                walk.iter().any(|stop| *stop == bases),
                "{style}: the toggle of the base combinations is a stop"
            );
        }
    });
}
