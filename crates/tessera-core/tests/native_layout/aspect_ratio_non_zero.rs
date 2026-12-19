// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn assert_contained_and_disjoint(layout: LayoutId, area: Rect, count: u64) {
    let placements = compute_layout(layout, area, &tiles(count), &LayoutOptions::default())
        .expect("valid layout geometry");
    assert_eq!(placements.len(), count as usize);

    for (i, a) in placements.iter().enumerate() {
        assert_eq!(
            area.intersection(a.frame),
            Some(a.frame),
            "{layout:?} slot not contained in area {area:?}: {:?}",
            a.frame
        );
        if layout != LayoutId::Maximized {
            for b in &placements[i + 1..] {
                assert!(
                    a.frame.intersection(b.frame).is_none(),
                    "{layout:?} produced overlapping slots: {:?} and {:?}",
                    a.frame,
                    b.frame
                );
            }
        }
    }
}

#[test]
fn tall_placements_are_contained_and_disjoint() {
    assert_contained_and_disjoint(LayoutId::Tall, rect(0, 0, 1920, 1080), 8);
}

#[test]
fn wide_placements_are_contained_and_disjoint() {
    assert_contained_and_disjoint(LayoutId::Wide, rect(0, 0, 1920, 1080), 8);
}

#[test]
fn grid_placements_are_contained_and_disjoint() {
    assert_contained_and_disjoint(LayoutId::Grid, rect(0, 0, 1920, 1080), 8);
}

#[test]
fn small_slots_are_rejected_instead_of_becoming_zero_sized() {
    use tessera_core::layout::LayoutError;
    let windows = tiles(2);
    let mut ok_cases = 0;
    let mut err_cases = 0;
    for layout in [LayoutId::Tall, LayoutId::Wide, LayoutId::Grid] {
        for (width, height) in [(1, 1), (1, 2), (2, 1)] {
            let result = compute_layout(
                layout,
                rect(0, 0, width, height),
                &windows,
                &LayoutOptions::default(),
            );
            match result {
                Err(LayoutError::DegenerateGeometry) => {
                    err_cases += 1;
                }
                Ok(placements) => {
                    ok_cases += 1;
                    assert_eq!(placements.len(), 2);
                    assert!(
                        placements[0]
                            .frame
                            .intersection(placements[1].frame)
                            .is_none(),
                        "{layout:?} {width}x{height} overlapped: {placements:?}"
                    );
                }
                Err(other) => {
                    panic!("unexpected error for {layout:?} {width}x{height}: {other:?}")
                }
            }
        }
    }
    assert!(err_cases > 0, "at least one tiny case must be rejected");
    assert!(
        ok_cases > 0,
        "at least one tiny case must succeed with non-overlapping slots"
    );
}
