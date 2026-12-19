// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, Placement, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn placements(layout: LayoutId, area: Rect, count: usize) -> Vec<Placement> {
    compute_layout(
        layout,
        area,
        &tiles(count as u64),
        &LayoutOptions::default(),
    )
    .expect("test layout request should succeed")
}

fn assert_no_intersections(layout: LayoutId, counts: &[usize]) {
    let area = rect(13, -7, 1001, 803);
    for &count in counts {
        let placed = placements(layout, area, count);
        assert_eq!(placed.len(), count, "{layout:?} with {count} windows");
        let mut covered = 0_u64;
        for (index, first) in placed.iter().enumerate() {
            assert_eq!(area.intersection(first.frame), Some(first.frame));
            covered += u64::from(first.frame.width()) * u64::from(first.frame.height());
            for second in placed.iter().skip(index + 1) {
                assert!(
                    first.frame.intersection(second.frame).is_none(),
                    "{layout:?} with {count} windows: {:?} intersects {:?}",
                    first.frame,
                    second.frame
                );
            }
        }
        if count > 0 {
            assert_eq!(covered, u64::from(area.width()) * u64::from(area.height()));
        }
    }
}

fn right(frame: Rect) -> i64 {
    i64::from(frame.x()) + i64::from(frame.width())
}

fn bottom(frame: Rect) -> i64 {
    i64::from(frame.y()) + i64::from(frame.height())
}

#[test]
fn tall_layout_has_no_overlapping_placement_pairs_for_window_counts() {
    assert_no_intersections(LayoutId::Tall, &[0, 1, 2, 3, 4, 5, 8, 13, 32]);
}

#[test]
fn wide_layout_has_no_intersecting_placement_pairs_for_window_counts() {
    assert_no_intersections(LayoutId::Wide, &[0, 1, 2, 3, 4, 5, 8, 13, 32]);
}

#[test]
fn grid_layout_has_no_intersecting_placement_pairs_for_window_counts() {
    assert_no_intersections(LayoutId::Grid, &[0, 1, 2, 3, 4, 5, 7, 8, 9, 13, 32]);
}

#[test]
fn adjacent_tall_wide_and_grid_placements_share_exact_boundaries() {
    let area = rect(13, -7, 1001, 803);
    for (layout, count) in [
        (LayoutId::Tall, 5),
        (LayoutId::Wide, 5),
        (LayoutId::Grid, 7),
    ] {
        let placed = placements(layout, area, count);
        assert_eq!(placed.len(), count, "{layout:?}");
        let mut covered = 0_u64;
        for (index, first) in placed.iter().enumerate() {
            let a = first.frame;
            assert_eq!(area.intersection(a), Some(a));
            covered += u64::from(a.width()) * u64::from(a.height());
            for second in placed.iter().skip(index + 1) {
                let b = second.frame;
                assert!(a.intersection(b).is_none(), "{layout:?}: {a:?}, {b:?}");
                let horizontally_adjacent = (right(a) == i64::from(b.x())
                    || right(b) == i64::from(a.x()))
                    && i64::from(a.y()) < bottom(b)
                    && i64::from(b.y()) < bottom(a);
                let vertically_adjacent = (bottom(a) == i64::from(b.y())
                    || bottom(b) == i64::from(a.y()))
                    && i64::from(a.x()) < right(b)
                    && i64::from(b.x()) < right(a);
                if horizontally_adjacent {
                    assert!(right(a) == i64::from(b.x()) || right(b) == i64::from(a.x()));
                }
                if vertically_adjacent {
                    assert!(bottom(a) == i64::from(b.y()) || bottom(b) == i64::from(a.y()));
                }
            }
        }
        assert_eq!(
            covered,
            u64::from(area.width()) * u64::from(area.height()),
            "{layout:?} leaves gaps or overlaps"
        );
    }
}
