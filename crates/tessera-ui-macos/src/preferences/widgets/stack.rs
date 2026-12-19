// SPDX-License-Identifier: GPL-3.0-or-later
//! Stacks and small controls the rich page bodies (Rules, Session) share:
//! a vertical stack that collapses what is hidden, and the state of a check box or
//! radio button.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSLayoutAttribute, NSStackView, NSUserInterfaceLayoutOrientation, NSView};

/// Which way a `stack` lays its views out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Top to bottom.
    Vertical,
    /// Side by side.
    Horizontal,
}

/// A stack of views, top to bottom (`axis`) or side by side, on the leading
/// edge; a hidden view gives its space back.
pub fn stack(mtm: MainThreadMarker, axis: Axis, spacing: f64) -> Retained<NSStackView> {
    let vertical = axis == Axis::Vertical;
    let stack = NSStackView::new(mtm);
    stack.setOrientation(if vertical {
        NSUserInterfaceLayoutOrientation::Vertical
    } else {
        NSUserInterfaceLayoutOrientation::Horizontal
    });
    stack.setAlignment(if vertical {
        NSLayoutAttribute::Leading
    } else {
        NSLayoutAttribute::CenterY
    });
    stack.setSpacing(spacing);
    stack.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack
}

/// Adds `item` to the vertical `column` and makes it as wide as the column, so a
/// wrapping label wraps where the column ends.
pub fn add_wide(column: &NSStackView, item: &NSView) {
    item.setTranslatesAutoresizingMaskIntoConstraints(false);
    column.addArrangedSubview(item);
    item.widthAnchor()
        .constraintEqualToAnchor(&column.widthAnchor())
        .setActive(true);
}

/// Removes every view of `column`.
pub fn clear(column: &NSStackView) {
    for item in column.arrangedSubviews().iter() {
        column.removeArrangedSubview(&item);
        item.removeFromSuperview();
    }
}
