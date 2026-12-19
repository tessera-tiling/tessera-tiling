// SPDX-License-Identifier: GPL-3.0-or-later
//! The block a list shows in place of its rows (`.empty`): the core's look-box padding around its
//! lines, inside the card of the list.

use gtk4::prelude::*;
use tessera_ui::toolkit::drawn::DrawnValues;

/// Asserts that the list named `empty` (its search anchor) shows its `.empty` block with the
/// core's padding (`empty_padding_block`, `empty_padding_inline`) between the card's edge and the
/// block's lines, and, when a list named `full` has rows beside it, that its card is drawn as
/// that list's is.
///
/// The block holds a title and a hint, then a button when the list offers one.
pub fn assert_empty_list_card(root: &gtk4::Widget, empty: &str, full: Option<&str>, what: &str) {
    let areas = DrawnValues::DEFAULT.areas;
    let (block, inline) = (
        f64::from(areas.empty_padding_block),
        f64::from(areas.empty_padding_inline),
    );
    let card = super::find_named(root, empty).unwrap_or_else(|| panic!("{what}: no list {empty}"));
    super::settle_until("the empty list is laid out", || card.height() > 0);
    let lines: Vec<gtk4::Widget> = super::widgets_under(&card)
        .into_iter()
        .filter(|widget| widget.is::<gtk4::Label>() || widget.is::<gtk4::Button>())
        .filter(|widget| {
            widget
                .parent()
                .is_none_or(|parent| !parent.is::<gtk4::Button>())
        })
        .collect();
    assert!(
        lines.len() >= 2,
        "{what}: the empty block of {empty} has a title and a hint"
    );
    super::settle_until("the lines of the empty list are laid out", || {
        lines.iter().all(|line| line.height() > 0)
    });
    let bounds = |widget: &gtk4::Widget| widget.compute_bounds(&card).expect("bounds");
    let (top, last) = (bounds(&lines[0]), bounds(lines.last().expect("a line")));
    let foot = f64::from(card.height()) - f64::from(last.y() + last.height());
    assert!(
        f64::from(top.y()) >= block - 0.5,
        "{what}: the title of {empty} is {} px under the edge of its card, the core pads {block}",
        top.y()
    );
    assert!(
        foot >= block - 0.5,
        "{what}: the last line of {empty} ends {foot} px over the foot of its card, the core pads {block}"
    );
    for line in &lines[..2] {
        let line = bounds(line);
        let end = f64::from(card.width()) - f64::from(line.x() + line.width());
        assert!(
            f64::from(line.x()) >= inline - 0.5 && end >= inline - 0.5,
            "{what}: a line of {empty} spans {}..{} of a card {} wide, the core pads {inline} inline",
            line.x(),
            line.x() + line.width(),
            card.width()
        );
    }
    let classes = |widget: &gtk4::Widget| {
        let mut classes: Vec<String> = widget
            .css_classes()
            .iter()
            .map(ToString::to_string)
            .collect();
        classes.sort();
        classes
    };
    let Some(full) = full else { return };
    let framed = super::find_named(root, full).unwrap_or_else(|| panic!("{what}: no list {full}"));
    assert_eq!(
        classes(&card),
        classes(&framed),
        "{what}: the empty list {empty} is not framed as the list {full} with rows is"
    );
}
