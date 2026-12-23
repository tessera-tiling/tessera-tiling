// SPDX-License-Identifier: GPL-3.0-or-later
//! The reason of a disabled control as GTK shows it.

use gtk4::prelude::*;
use tessera_ui_test_support::conformance::{ReasonRow, ShownReason};

/// What a look shows of `row`, whose nodes `native` finds: the text of the line while the page
/// draws one, and the description a screen reader hears. GTK reads a `DescribedBy` relation in
/// place of the `Description` property, so a relation is read first.
pub fn shown_reason(
    row: &ReasonRow,
    native: impl Fn(&tessera_ui::toolkit::id::NodeId) -> Option<gtk4::Widget>,
) -> ShownReason {
    use super::super::{accessible_property_text, accessible_relation_targets};
    let line = native(&row.line).filter(|widget| {
        widget.root().is_some()
            && std::iter::successors(Some(widget.clone()), gtk4::Widget::parent)
                // The note, its column and the holder of the texts: what a row hides with a note.
                .take(3)
                .all(|holder| holder.get_visible())
    });
    let text = |widget: &gtk4::Widget| {
        super::super::conformance::text_of(widget, tessera_ui::toolkit::component::NodeKind::Note)
    };
    let control = native(&row.control).expect("the control stays");
    // A stepper is read as the box of its buttons: the field in it is hidden.
    let control = control
        .parent()
        .filter(|parent| parent.has_css_class("tessera-stepper"))
        .unwrap_or(control);
    let window = control
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("the control is in a window");
    let shown = super::super::audit::widgets_by_address(&window);
    let description =
        match accessible_relation_targets(&control, gtk4::AccessibleRelation::DescribedBy) {
            Some(targets) => targets
                .iter()
                .map(|target| {
                    shown.get(target).map_or_else(
                        || "a widget the window does not hold".to_owned(),
                        super::super::audit::text_of_target,
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
            None => accessible_property_text(&control, gtk4::AccessibleProperty::Description)
                .unwrap_or_default(),
        };
    // A libadwaita row draws its note as its own subtitle.
    let subtitle = || {
        control
            .find_property("subtitle")
            .map(|_| control.property::<String>("subtitle"))
            .filter(|subtitle| !subtitle.is_empty())
    };
    ShownReason {
        line: line.as_ref().map(text).or_else(subtitle),
        description,
    }
}
