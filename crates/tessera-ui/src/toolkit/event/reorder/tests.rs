// SPDX-License-Identifier: GPL-3.0-or-later
use super::dragged;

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
fn an_unchanged_or_scrambled_order_is_no_move() {
    let rows = ["tall", "wide", "maximized", "grid"];
    assert_eq!(dragged(&rows, &rows), None);
    assert_eq!(dragged(&rows, &["wide", "tall", "grid", "maximized"]), None);
    assert_eq!(dragged(&rows, &["tall", "wide"]), None);
}
