// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;

fn area(height: u32) -> Rect {
    Rect::new(-17, 23, 1001, height).expect("test area must be non-empty")
}

fn layout(height: u32, count: usize) -> Vec<tessera_core::layout::Placement> {
    compute_layout(
        LayoutId::Tall,
        area(height),
        &tiles(count as u64),
        &LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.6,
            margins: Insets::default(),
        },
    )
    .expect("layout must fit work area")
}

#[test]
fn odd_window_counts_cover_secondary_column_without_gaps_or_bottom_overrun() {
    for count in [3, 5, 7] {
        let screen = area(203);
        let placements = layout(screen.height(), count);
        let stack = &placements[1..];
        let mut next_y = screen.y();
        let mut height_sum = 0;

        for placement in stack {
            assert_eq!(placement.frame.y(), next_y);
            next_y += placement.frame.height() as i32;
            height_sum += placement.frame.height();
        }

        assert_eq!(height_sum, screen.height(), "{count} windows");
        assert_eq!(
            next_y,
            screen.y() + screen.height() as i32,
            "{count} windows"
        );
    }
}

#[test]
fn cumulative_remainder_distribution_is_deterministic_and_favors_top_windows() {
    for (height, count, expected) in [
        (203, 4, &[68, 67, 68][..]),
        (203, 6, &[41, 40, 41, 40, 41][..]),
        (203, 8, &[29, 29, 29, 29, 29, 29, 29][..]),
    ] {
        let placements = layout(height, count);
        let stack = &placements[1..];
        let heights: Vec<_> = stack
            .iter()
            .map(|placement| placement.frame.height())
            .collect();
        assert_eq!(heights, expected);
        assert_eq!(layout(height, count), placements);
    }
}

#[test]
fn one_pixel_work_area_growth_moves_each_boundary_smoothly() {
    for count in [3, 5, 7] {
        let mut previous = layout(200, count);
        for height in 201..=220 {
            let current = layout(height, count);
            let previous_stack = &previous[1..];
            let current_stack = &current[1..];

            assert_eq!(current_stack[0].frame.y(), area(height).y());
            let last = current_stack.last().expect("stack is non-empty");
            assert_eq!(
                last.frame.y() + last.frame.height() as i32,
                area(height).y() + height as i32,
                "{count} windows at height {height}"
            );
            for (before, after) in previous_stack.iter().zip(current_stack) {
                assert!(
                    (i64::from(after.frame.height()) - i64::from(before.frame.height())).abs() <= 1,
                    "{count} windows at height {height}: {} -> {}",
                    before.frame.height(),
                    after.frame.height()
                );
                assert!(
                    (i64::from(after.frame.y()) - i64::from(before.frame.y())).abs() <= 1,
                    "{count} windows at height {height}: y {} -> {}",
                    before.frame.y(),
                    after.frame.y()
                );
            }
            previous = current;
        }
    }
}
