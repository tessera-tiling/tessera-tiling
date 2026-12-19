// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::model::{OutputId, Session};

use crate::native_commands::rects::rect;

#[test]
fn top_panel_reserves_primary_without_affecting_secondary() {
    let primary = OutputId::new(0);
    let secondary = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(secondary, rect(1920, 0, 1920, 1080));
    state.set_work_area(
        primary,
        rect(0, 0, 1920, 1080)
            .inset(Insets {
                top: 30,
                ..Insets::default()
            })
            .unwrap(),
    );

    assert_eq!(
        state.output_work_area(primary),
        Some(rect(0, 30, 1920, 1050))
    );
    assert_eq!(
        state.output_work_area(secondary),
        Some(rect(1920, 0, 1920, 1080))
    );
}

#[test]
fn reservations_on_different_monitors_remain_independent() {
    let left = OutputId::new(0);
    let right = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(
        left,
        rect(-1600, 0, 1600, 900)
            .inset(Insets {
                top: 24,
                ..Insets::default()
            })
            .unwrap(),
    );
    state.set_work_area(
        right,
        rect(0, 0, 1920, 1080)
            .inset(Insets {
                bottom: 60,
                right: 20,
                ..Insets::default()
            })
            .unwrap(),
    );

    assert_eq!(
        state.output_work_area(left),
        Some(rect(-1600, 24, 1600, 876))
    );
    assert_eq!(state.output_work_area(right), Some(rect(0, 0, 1900, 1020)));
    state.set_work_area(right, rect(0, 0, 1920, 1080));
    assert_eq!(
        state.output_work_area(left),
        Some(rect(-1600, 24, 1600, 876))
    );
    assert_eq!(state.output_work_area(right), Some(rect(0, 0, 1920, 1080)));
}
