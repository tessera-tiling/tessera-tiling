// SPDX-License-Identifier: GPL-3.0-or-later
//! The text of a row stands the core's row gap from its controls, in the wide form and in the
//! narrow one: libadwaita spaces the header of its rows by 6 px of its own.

use gtk4::prelude::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::names::Spacing;

use super::fixture::open_at;
use crate::support::{self, DISPLAY_PROFILES};
use crate::test_env;

/// The room between the text and the controls of every row header under `widget` that shows both,
/// and whether the controls stand under the text, as a row with a pop-up has them when narrow.
fn gaps(widget: &gtk4::Widget, found: &mut Vec<(bool, f32)>) {
    let mut children = Vec::new();
    let mut child = widget.first_child();
    while let Some(current) = child {
        gaps(&current, found);
        child = current.next_sibling();
        children.push(current);
    }
    let shown = |class: &str| {
        children
            .iter()
            .find(|child| child.is_mapped() && child.width() > 0 && child.has_css_class(class))
    };
    if widget.has_css_class("header")
        && let (Some(title), Some(suffixes)) = (shown("title"), shown("suffixes"))
        && let (Some(title), Some(suffixes)) = (
            title.compute_bounds(widget),
            suffixes.compute_bounds(widget),
        )
    {
        let stacked = suffixes.y() >= title.y() + title.height();
        let gap = if stacked {
            suffixes.y() - title.y() - title.height()
        } else {
            suffixes.x() - title.x() - title.width()
        };
        found.push((stacked, gap));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_text_of_a_row_stands_the_row_gap_from_its_controls() {
    if !test_env::require_profile("row_gap", DISPLAY_PROFILES)
        || !support::libadwaita_or_unrun("the_text_of_a_row_stands_the_row_gap_from_its_controls")
    {
        return;
    }
    support::synced(|| {
        for (width, gap) in [(1000, Spacing::Row), (430, Spacing::RowCompact)] {
            let opened = open_at("AdwRowGap", "en", width, 700);
            let mut found = Vec::new();
            gaps(opened.window.upcast_ref(), &mut found);
            let expected = DesignValues::spacing(gap) as f32;
            assert!(!found.is_empty(), "the page shows rows at {width}");
            assert!(
                gap == Spacing::Row || found.iter().any(|(stacked, _)| *stacked),
                "the narrow page stacks its choice rows: {found:?}"
            );
            assert!(
                found.iter().all(|(_, gap)| (gap - expected).abs() < 1.0),
                "(stacked, gap) {found:?} at {width}, expected {expected}"
            );
            opened.window.destroy();
        }
    });
}
