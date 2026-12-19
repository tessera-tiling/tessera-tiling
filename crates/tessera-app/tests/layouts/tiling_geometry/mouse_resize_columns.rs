// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer drag of a border of `column` (three windows) reaches the frames
//! the backend is asked for: the session carries the drag through to its
//! placements. Where the grabbed border lands is the layout's rule
//! (`tessera-core`, `tests/layout/column.rs`).

use tessera_backend::{BackendEvent, Snapshot, WindowId};

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::mouse::{inventory_of, last_placed};
use common::{Input, rect};

/// Three columns as `column` places them with ratio 0.5 and no margins:
/// 1000 | 500 | 500.
fn inventory() -> Snapshot {
    inventory_of(
        &[
            rect(0, 0, 1000, 800),
            rect(1000, 0, 500, 800),
            rect(1500, 0, 500, 800),
        ],
        2,
    )
}

#[test]
fn dragging_the_right_border_of_the_middle_column_outwards_moves_it_outwards() {
    let mut fx = common::fixture_with(
        "layouts:\n  - column\nmouse-resizes-windows: true\nwindow-margins: false\n",
        Some(inventory()),
    );
    fx.shared.take();
    // The border between the middle and the last column, 80px to the right.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowResizedByMouse {
            window: WindowId::new(2),
            frame: rect(1000, 0, 580, 800),
        });
    fx.session
        .handle(Input::Tick)
        .result
        .expect("events reconcile");

    let log = fx.shared.take();
    let middle = last_placed(&log, 2).expect("the drag re-places the middle column");
    let right_border = middle.x() + i32::try_from(middle.width()).expect("fits");
    assert!(
        right_border > 1500,
        "the grabbed border moved outwards: {middle:?}"
    );
}
