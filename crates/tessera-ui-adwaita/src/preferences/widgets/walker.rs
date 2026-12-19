// SPDX-License-Identifier: GPL-3.0-or-later
use gtk4::prelude::*;

/// Visits `widget` and everything under it, parents first.
pub(crate) fn walk(widget: &gtk4::Widget, visit: &mut impl FnMut(&gtk4::Widget)) {
    visit(widget);
    let mut child = widget.first_child();
    while let Some(current) = child {
        walk(&current, visit);
        child = current.next_sibling();
    }
}

/// The first widget of type `T` in `widget` or below it, parents first.
pub(crate) fn find<T: IsA<gtk4::Widget>>(widget: &gtk4::Widget) -> Option<T> {
    find_where(widget, &|_: &T| true)
}

/// The first widget of type `T` in `widget` or below it, parents first, that `accept` takes.
pub(crate) fn find_where<T: IsA<gtk4::Widget>>(
    widget: &gtk4::Widget,
    accept: &impl Fn(&T) -> bool,
) -> Option<T> {
    if let Some(found) = widget.downcast_ref::<T>().filter(|found| accept(found)) {
        return Some(found.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_where(&current, accept) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}
