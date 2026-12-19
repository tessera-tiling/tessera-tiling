// SPDX-License-Identifier: GPL-3.0-or-later
//! The keyboard focus of the window: the control a node names, and the widget tree that holds
//! it.

use gtk4::prelude::*;

use super::super::widgets::common::{children, find_where};

/// Moves the keyboard focus to `widget`, a control of `page`.
///
/// A box that only holds controls (the command finder of Shortcuts, the where-to-use table of
/// Layouts) takes none itself: its first control does. A control that still cannot take the
/// focus (a disabled control, a label) hands it to the nearest control before it on the page,
/// which is the one that enables it or introduces it, so the focus never stays on the result
/// button in the sidebar (WCAG 2.4.3).
pub(super) fn focus_widget(page: &gtk4::Widget, widget: &gtk4::Widget) {
    if widget.grab_focus() || widget.child_focus(gtk4::DirectionType::TabForward) {
        return;
    }

    let mut before = Vec::new();
    collect_before(page, widget, &mut before);
    let candidate = before.into_iter().rev().find(|candidate| {
        candidate.is_focusable()
            && candidate.is_sensitive()
            && candidate.is_mapped()
            && !widget.is_ancestor(candidate)
            && candidate.grab_focus()
    });
    if candidate.is_none() {
        page.child_focus(gtk4::DirectionType::TabForward);
    }
}

/// The widgets under `root` that come before `stop` in tree order. Returns
/// whether `stop` was reached.
fn collect_before(root: &gtk4::Widget, stop: &gtk4::Widget, out: &mut Vec<gtk4::Widget>) -> bool {
    if root == stop {
        return true;
    }
    out.push(root.clone());
    children(root).any(|widget| collect_before(&widget, stop, out))
}

/// Finds a widget by its anchor name, walking the widget tree.
///
/// `widget_name` reads a widget without a name as its type name; the raw
/// `name` property is unset there, and libadwaita draws such widgets.
pub(in crate::preferences) fn find_anchor(
    widget: &gtk4::Widget,
    anchor: &str,
) -> Option<gtk4::Widget> {
    find_where(widget, &|candidate| candidate.widget_name() == anchor)
}
