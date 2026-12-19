// SPDX-License-Identifier: GPL-3.0-or-later
//! What one drag in a reorderable list did: the native list hands back the rows in their new
//! order, and the core takes the move as the place a row left and the place it landed.

/// The place the dragged row left and the place it landed, read from the rows `before` and
/// `after` the drag; `None` when the order did not change or is not one row moved.
pub(crate) fn dragged<T: PartialEq>(before: &[T], after: &[T]) -> Option<(usize, usize)> {
    if before.len() != after.len() {
        return None;
    }
    let first = before.iter().zip(after).position(|(old, new)| old != new)?;
    let last = before.len()
        - 1
        - before
            .iter()
            .zip(after)
            .rev()
            .position(|(old, new)| old != new)?;
    let (from, to) = if before[first] == after[last] {
        (first, last)
    } else {
        (last, first)
    };
    let mut moved: Vec<&T> = before.iter().collect();
    let row = moved.remove(from);
    moved.insert(to, row);
    moved.into_iter().eq(after.iter()).then_some((from, to))
}

/// The arrow Alt + Up or Alt + Down asks a reorderable list for; `None` for any other key or
/// with another modifier held.
pub(crate) fn order_arrow(
    virtual_key: u32,
    mods: tessera_ui::preferences::chord::ChordMods,
) -> Option<tessera_ui::preferences::OrderArrow> {
    use tessera_ui::preferences::OrderArrow;
    let alt_only = mods.alt && !mods.control && !mods.shift && !mods.super_key;
    match virtual_key {
        0x26 if alt_only => Some(OrderArrow::Up),
        0x28 if alt_only => Some(OrderArrow::Down),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui_test_support::assert_eq;

    #[test]
    fn a_row_dragged_later_or_earlier_names_where_it_left_and_landed() {
        let rows = ["tall", "wide", "maximized", "grid"];
        assert_eq!(
            dragged(&rows, &["wide", "maximized", "tall", "grid"]),
            Some((0, 2))
        );
        assert_eq!(
            dragged(&rows, &["grid", "tall", "wide", "maximized"]),
            Some((3, 0))
        );
        assert_eq!(
            dragged(&rows, &["wide", "tall", "maximized", "grid"]),
            Some((0, 1))
        );
    }

    #[test]
    fn only_alt_with_up_or_down_asks_for_a_move() {
        use tessera_ui::preferences::OrderArrow;
        use tessera_ui::preferences::chord::ChordMods;
        let alt = ChordMods {
            alt: true,
            ..ChordMods::default()
        };
        assert_eq!(order_arrow(0x26, alt), Some(OrderArrow::Up));
        assert_eq!(order_arrow(0x28, alt), Some(OrderArrow::Down));
        assert_eq!(order_arrow(0x26, ChordMods::default()), None);
        assert_eq!(order_arrow(0x25, alt), None);
        let alt_shift = ChordMods { shift: true, ..alt };
        assert_eq!(order_arrow(0x28, alt_shift), None);
    }

    #[test]
    fn an_unchanged_or_scrambled_order_is_no_move() {
        let rows = ["tall", "wide", "maximized", "grid"];
        assert_eq!(dragged(&rows, &rows), None);
        assert_eq!(dragged(&rows, &["wide", "tall", "grid", "maximized"]), None);
        assert_eq!(dragged(&rows, &["tall", "wide"]), None);
    }
}
