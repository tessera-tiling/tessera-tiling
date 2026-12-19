// SPDX-License-Identifier: GPL-3.0-or-later
//! Anchor-based placement: stacking controls in a column, laying out a row, pinning a view
//! to its parent and fixing its size.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSLayoutConstraint, NSLayoutYAxisAnchor, NSView};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;

use tessera_ui_tables::macos::AppKitTable;

/// The anchor a column of controls grows from: the bottom edge of the last one.
pub type Anchor = Retained<NSLayoutYAxisAnchor>;

/// A plain view that Auto Layout places.
pub fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    let view = NSView::new(mtm);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    view
}

pub fn activate(constraints: &[Retained<NSLayoutConstraint>]) {
    for constraint in constraints {
        constraint.setActive(true);
    }
}

/// Places a view below the previous one, `leading` and `trailing` points from the sides
/// of the parent.
pub fn place_inset(
    parent: &NSView,
    item: &NSView,
    prev: &mut Anchor,
    gap: f64,
    (leading, trailing): (f64, f64),
) {
    parent.addSubview(item);
    item.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        item.topAnchor().constraintEqualToAnchor_constant(prev, gap),
        item.leadingAnchor()
            .constraintEqualToAnchor_constant(&parent.leadingAnchor(), leading),
        item.trailingAnchor()
            .constraintEqualToAnchor_constant(&parent.trailingAnchor(), -trailing),
    ]);
    *prev = item.bottomAnchor();
}

/// Adds `child` to `parent` and pins it to all four edges.
pub fn pin_all(child: &NSView, parent: &NSView) {
    parent.addSubview(child);
    child.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        child
            .topAnchor()
            .constraintEqualToAnchor(&parent.topAnchor()),
        child
            .bottomAnchor()
            .constraintEqualToAnchor(&parent.bottomAnchor()),
        child
            .leadingAnchor()
            .constraintEqualToAnchor(&parent.leadingAnchor()),
        child
            .trailingAnchor()
            .constraintEqualToAnchor(&parent.trailingAnchor()),
    ]);
}

/// Height of the title bar in macOS window: the top of the content and of the
/// sidebar's search box is measured from the window edge, whatever the toolbar the system
/// draws (compact: 40 pt).
pub fn titlebar_height() -> f64 {
    f64::from(AppKitTable.metric(Measure::TitlebarHeight))
}

/// Lays out the detail pane: the content from [`titlebar_height`] down to the bottom edge of
/// the window, which has no footer.
pub fn frame_content(root: &NSView, content: &NSView) {
    root.addSubview(content);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        content
            .topAnchor()
            .constraintEqualToAnchor_constant(&root.topAnchor(), titlebar_height()),
        content
            .bottomAnchor()
            .constraintEqualToAnchor(&root.bottomAnchor()),
        content
            .leadingAnchor()
            .constraintEqualToAnchor(&root.leadingAnchor()),
        content
            .trailingAnchor()
            .constraintEqualToAnchor(&root.trailingAnchor()),
    ]);
}

/// Adds `child` to `parent` filling it from `top` (plus `gap`) down to the bottom edge
/// and across.
pub fn pin_below(child: &NSView, parent: &NSView, top: &Anchor, gap: f64) {
    parent.addSubview(child);
    child.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        child.topAnchor().constraintEqualToAnchor_constant(top, gap),
        child
            .bottomAnchor()
            .constraintEqualToAnchor(&parent.bottomAnchor()),
        child
            .leadingAnchor()
            .constraintEqualToAnchor(&parent.leadingAnchor()),
        child
            .trailingAnchor()
            .constraintEqualToAnchor(&parent.trailingAnchor()),
    ]);
}

/// Puts `content` inside `row` with `horizontal` and `vertical` padding; the row grows
/// with it.
pub fn pad_content(row: &NSView, content: &NSView, horizontal: f64, vertical: f64) {
    row.addSubview(content);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        content
            .topAnchor()
            .constraintEqualToAnchor_constant(&row.topAnchor(), vertical),
        content
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&row.bottomAnchor(), -vertical),
        content
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&row.leadingAnchor(), horizontal),
        content
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&row.trailingAnchor(), -horizontal),
    ]);
}

/// Fixes the width of `item`.
pub fn fix_width(item: &NSView, width: f64) {
    activate(&[item.widthAnchor().constraintEqualToConstant(width)]);
}

/// Gives `page` the height of its rows: its bottom edge follows `last`, `gap` below it.
pub fn close_column(page: &NSView, last: &Anchor, gap: f64) {
    activate(&[page
        .bottomAnchor()
        .constraintEqualToAnchor_constant(last, gap)]);
}
