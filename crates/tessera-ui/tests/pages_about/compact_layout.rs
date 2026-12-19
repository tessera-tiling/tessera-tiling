// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

const WIDE: u32 = 700;
const COMPACT: u32 = 430;

fn is_compact(width: u32) -> bool {
    tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.is_compact(width)
}

/// In a window the core calls compact, every frame of the page stays inside the window, each
/// fact of the Session keeps its value at the end of its label's line, and the mark of the
/// application stays beside its name, as the narrow window shows.
#[test]
fn the_compact_page_keeps_its_facts_on_one_line_and_fits_the_window() {
    assert!(is_compact(COMPACT) && !is_compact(WIDE));
    let page = built(&troubled());
    let session = card_of(group_of(&page, "session")).id.clone();
    let rows: Vec<NodeId> = ["layout", "monitors", "windows"]
        .into_iter()
        .map(|key| session.keyed("row", key))
        .collect();
    let identity = page.id.keyed("card", "identity");
    let tree = tree_of(page);

    let frames = frames_in_window(&tree, COMPACT);
    for frame in &frames {
        assert!(
            frame.rect.x + frame.rect.width <= COMPACT,
            "{} leaves the window: {:?}",
            frame.id,
            frame.rect
        );
    }
    for row in &rows {
        let value = rect_of(&frames, &row.child("value"));
        let row = rect_of(&frames, row);
        assert!(
            value.y < row.y + row.height && value.x > row.x,
            "the value is at the end of the line of its label: {value:?} in {row:?}"
        );
    }
    let head = identity.child("head");
    let (mark, texts) = (
        rect_of(&frames, &head.child("mark")),
        rect_of(&frames, &head.child("text")),
    );
    assert!(
        mark.x + mark.width <= texts.x
            && texts.y <= mark.y
            && mark.y + mark.height <= texts.y + texts.height,
        "the mark stays beside the texts in the compact form: {mark:?} {texts:?}"
    );
}

/// The identity card is one row in the wide form (the head with the mark and the texts, then the
/// copy control at the far end) and the copy control goes under the head in the compact one, at
/// the start of its line and as wide as its own label, not stretched across the card.
#[test]
fn the_identity_card_puts_the_copy_control_beside_the_head_and_under_it_when_compact() {
    let page = built(&reported());
    let card = find(&page, &page.id.keyed("card", "identity"));
    let (card_id, head) = (card.id.clone(), identity_head(card).id.clone());
    let copy = about::Action::Copy;
    let copy = nodes(card)
        .into_iter()
        .find(|node| about::action_of(&page.id, &node.id) == Some(copy))
        .expect("the card holds the control that copies it")
        .id
        .clone();
    let tree = tree_of(page);

    let wide = frames_in_window(&tree, WIDE);
    let (head_box, copy_box) = (rect_of(&wide, &head), rect_of(&wide, &copy));
    let card_box = rect_of(&wide, &card_id);
    assert!(
        head_box.x + head_box.width <= copy_box.x
            && copy_box.x + copy_box.width <= card_box.x + card_box.width,
        "in the wide form the copy control is at the end of the head's line: {head_box:?} {copy_box:?}"
    );
    let (mid_head, mid_copy) = (
        head_box.y + head_box.height / 2,
        copy_box.y + copy_box.height / 2,
    );
    assert!(
        mid_head.abs_diff(mid_copy) <= 1,
        "the head and the copy control share their centre line: {head_box:?} {copy_box:?}"
    );

    let compact = frames_in_window(&tree, COMPACT);
    let (head_box, copy_box) = (rect_of(&compact, &head), rect_of(&compact, &copy));
    assert!(
        head_box.y + head_box.height <= copy_box.y,
        "in the compact form the copy control is under the head: {head_box:?} {copy_box:?}"
    );
    assert_eq!(copy_box.x, head_box.x, "at the start of its line");
    assert!(
        copy_box.width <= 120,
        "as wide as its own label, not stretched: {copy_box:?}"
    );
}

/// The way to Shortcuts trails the conflicts line in the wide form and goes under it in the
/// compact one; it never leaves the window.
#[test]
fn the_conflicts_warning_keeps_its_button_with_its_line_at_both_widths() {
    let page = built(&troubled());
    let card = card_of(group_of(&page, "warnings"));
    let row = find(card, &card.id.keyed("row", "conflicts"));
    let button = row.children.last().expect("the row holds children");
    assert_eq!(button.kind, NodeKind::Button);
    let (button, line) = (button.id.clone(), row.id.child("description"));
    let tree = tree_of(page);

    let wide = frames_in_window(&tree, WIDE);
    let (b, l) = (rect_of(&wide, &button), rect_of(&wide, &line));
    assert!(b.x >= l.x + l.width && b.x + b.width <= WIDE, "{b:?} {l:?}");
    let compact = frames_in_window(&tree, COMPACT);
    let (b, l) = (rect_of(&compact, &button), rect_of(&compact, &line));
    assert!(
        b.y >= l.y + l.height && b.x + b.width <= COMPACT,
        "{b:?} under {l:?}"
    );
}

/// Compact or not, the page stacks its parts in the order it declares them.
#[test]
fn the_page_keeps_its_order_in_both_forms() {
    let page = built(&troubled());
    let parts: Vec<NodeId> = page.children.iter().map(|node| node.id.clone()).collect();
    let tree = tree_of(page);

    for width in [WIDE, COMPACT] {
        let frames = frames_in_window(&tree, width);
        let mut tops: Vec<(u32, &NodeId)> = parts
            .iter()
            .map(|part| (rect_of(&frames, part).y, part))
            .collect();
        tops.sort_by_key(|(y, _)| *y);
        let by_place: Vec<&NodeId> = tops.into_iter().map(|(_, part)| part).collect();
        assert_eq!(by_place, parts.iter().collect::<Vec<_>>(), "{width}");
    }
}
