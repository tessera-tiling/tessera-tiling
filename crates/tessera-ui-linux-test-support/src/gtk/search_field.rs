// SPDX-License-Identifier: GPL-3.0-or-later
//! The search field of the Shortcuts page against the content column it stands in.

use gtk4::prelude::{Cast, FlowBoxChildExt, ObjectExt, WidgetExt};

/// The search field of the Shortcuts `page`, laid out and shown, fills the room its line leaves in
/// the content column, as `.sc-filter input { flex: 1 }` of the prototype: the line starts at the
/// start of the column and its last box ends at the end of the column. The column is the widest
/// list of the page, whose rows span it. Alone on its line, the field is as wide as the column.
/// `what` names the case in the failure messages.
pub fn assert_shortcuts_search_fills_column(page: &gtk4::Widget, what: &str) {
    let placeholder = tessera_i18n::Localizer::with_locale("en")
        .text(tessera_i18n::ids::UI_SHORTCUTS_FILTER_PLACEHOLDER);
    let bounds = |widget: &gtk4::Widget| {
        widget
            .compute_bounds(page)
            .map(|rect| (rect.x().round() as i32, rect.width().round() as i32))
            .unwrap_or_default()
    };
    let mapped: Vec<gtk4::Widget> = super::descendants(page)
        .into_iter()
        .filter(|widget| widget.is_mapped())
        .collect();
    let column = mapped
        .iter()
        .filter(|widget| widget.is::<gtk4::ListBox>())
        .map(bounds)
        .max_by_key(|(_, width)| *width)
        .unwrap_or_default();
    // The entry and the text inside it both hold the example: the entry is the outer one.
    let field = mapped
        .iter()
        .filter(|widget| {
            widget.is::<gtk4::Entry>()
                && widget.find_property("placeholder-text").is_some()
                && widget
                    .property::<Option<String>>("placeholder-text")
                    .as_deref()
                    == Some(placeholder.as_str())
        })
        .find(|widget| widget.width() > 0)
        .cloned();
    assert!(column.1 > 0, "{what}: the page shows its shortcut list");
    let field = field.unwrap_or_else(|| panic!("{what}: the page shows its search field"));
    // The boxes on the line of the field: the children of the flow it stands in whose top is its.
    let held = std::iter::successors(Some(field.clone()), gtk4::Widget::parent)
        .find(|widget| {
            widget
                .parent()
                .is_some_and(|flow| flow.is::<gtk4::FlowBox>())
        })
        .unwrap_or_else(|| field.clone());
    let top = |widget: &gtk4::Widget| {
        widget
            .compute_bounds(page)
            .map_or(i32::MIN, |rect| rect.y().round() as i32)
    };
    let line_end = held
        .parent()
        .filter(|flow| flow.is::<gtk4::FlowBox>())
        .map(|flow| {
            std::iter::successors(flow.first_child(), gtk4::Widget::next_sibling)
                .filter(|child| child.is_mapped() && top(child) == top(&held))
                .filter_map(|child| {
                    child
                        .downcast_ref::<gtk4::FlowBoxChild>()
                        .and_then(FlowBoxChildExt::child)
                        .or(Some(child))
                })
                .map(|child| {
                    let (x, width) = bounds(&child);
                    x + width
                })
                .max()
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let (field_x, field_width) = bounds(&field);
    let (column_x, column_width) = column;
    assert!(
        (field_x - column_x).abs() <= 1,
        "{what}: the search field starts at {field_x} px, not at the {column_x} px of the content column"
    );
    let line_end = line_end.max(field_x + field_width);
    assert!(
        (line_end - (column_x + column_width)).abs() <= 1,
        "{what}: the line of the search field ({field_width} px wide) ends at {line_end} px, not at the \
         {} px end of the {column_width} px content column",
        column_x + column_width
    );
}
