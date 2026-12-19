// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, compute_layout};

use super::layout_fixtures::{tiles, tiles_of};
use crate::native_layout::rects::rect;

fn options(margins: Insets) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    }
}

#[test]
fn every_placement_frame_equals_work_area_inset_for_any_n_1_to_20() {
    let test_work_areas = [
        (rect(0, 0, 1920, 1080), Insets::default()),
        (
            rect(0, 0, 1920, 1080),
            Insets {
                top: 24,
                right: 16,
                bottom: 32,
                left: 16,
            },
        ),
        (
            rect(-1920, 100, 1440, 900),
            Insets {
                top: 10,
                right: 20,
                bottom: 30,
                left: 40,
            },
        ),
        (
            rect(250, 150, 800, 600),
            Insets {
                top: 5,
                right: 5,
                bottom: 5,
                left: 5,
            },
        ),
    ];

    for (work_area, margins) in test_work_areas {
        let expected_frame = work_area
            .inset(margins)
            .expect("work area inset must be non-empty");
        let opts = options(margins);

        for n in 1..=20 {
            let windows = tiles(n as u64);
            let placements = compute_layout(LayoutId::Maximized, work_area, &windows, &opts)
                .expect("maximized layout must succeed");

            assert_eq!(
                placements.len(),
                n,
                "placement count must match window count for N={n}"
            );

            for (i, placement) in placements.iter().enumerate() {
                assert_eq!(
                    placement.frame, expected_frame,
                    "placement[{i}] frame must strictly equal work_area.inset(...) for N={n}"
                );
            }
        }
    }
}

#[test]
fn all_placements_have_bitwise_identical_coordinates_and_dimensions() {
    let test_cases = [
        rect(0, 0, 2560, 1440),
        rect(-1000, -500, 1366, 768),
        rect(120, 80, 1024, 768),
        rect(1, 1, 3840, 2160),
    ];

    let margins = Insets {
        top: 12,
        right: 18,
        bottom: 24,
        left: 30,
    };
    let opts = options(margins);

    for work_area in test_cases {
        let expected = work_area.inset(margins).unwrap();

        for n in 1..=20 {
            let windows = tiles(n as u64);
            let placements = compute_layout(LayoutId::Maximized, work_area, &windows, &opts)
                .expect("compute_layout failed");

            let target_x = expected.x();
            let target_y = expected.y();
            let target_width = expected.width();
            let target_height = expected.height();

            for (i, p) in placements.iter().enumerate() {
                assert_eq!(p.frame.x(), target_x, "x mismatch at index {i} for N={n}");
                assert_eq!(p.frame.y(), target_y, "y mismatch at index {i} for N={n}");
                assert_eq!(
                    p.frame.width(),
                    target_width,
                    "width mismatch at index {i} for N={n}"
                );
                assert_eq!(
                    p.frame.height(),
                    target_height,
                    "height mismatch at index {i} for N={n}"
                );

                // Bitwise comparison across all slots
                let first = placements[0].frame;
                assert_eq!(p.frame.x(), first.x());
                assert_eq!(p.frame.y(), first.y());
                assert_eq!(p.frame.width(), first.width());
                assert_eq!(p.frame.height(), first.height());
            }
        }
    }
}

#[test]
fn changing_work_area_dimensions_propagates_to_all_slots_identically() {
    let margins = Insets {
        top: 15,
        right: 25,
        bottom: 35,
        left: 45,
    };
    let opts = options(margins);

    let area_sequence = [
        rect(0, 0, 1920, 1080),
        rect(100, 50, 2560, 1440),
        rect(-1920, 0, 1366, 768),
        rect(500, 300, 800, 600),
        rect(-50, -50, 3840, 2160),
    ];

    for n in [1, 2, 5, 10, 20] {
        let windows = tiles(n as u64);

        for &work_area in &area_sequence {
            let expected_frame = work_area
                .inset(margins)
                .expect("work area inset must be non-empty");

            let placements = compute_layout(LayoutId::Maximized, work_area, &windows, &opts)
                .expect("maximized layout must compute");

            assert_eq!(placements.len(), n);
            for (idx, placement) in placements.iter().enumerate() {
                assert_eq!(
                    placement.frame, expected_frame,
                    "slot {idx} did not update to new work area geometry for N={n}"
                );
                assert_eq!(placement.frame.x(), expected_frame.x());
                assert_eq!(placement.frame.y(), expected_frame.y());
                assert_eq!(placement.frame.width(), expected_frame.width());
                assert_eq!(placement.frame.height(), expected_frame.height());
            }
        }
    }
}

#[test]
fn placements_maintain_identical_geometry_regardless_of_window_insertion_order() {
    let work_area = rect(0, 0, 1920, 1080);
    let margins = Insets {
        top: 20,
        right: 20,
        bottom: 20,
        left: 20,
    };
    let opts = options(margins);
    let expected_frame = work_area.inset(margins).unwrap();

    let order_ascending = [10, 20, 30, 40, 50, 60, 70, 80];
    let order_descending = [80, 70, 60, 50, 40, 30, 20, 10];
    let order_interleaved = [30, 70, 10, 80, 20, 60, 40, 50];
    let order_prime_scramble = [50, 10, 70, 30, 80, 20, 40, 60];

    let orders = [
        &order_ascending[..],
        &order_descending[..],
        &order_interleaved[..],
        &order_prime_scramble[..],
    ];

    for order in orders {
        let windows = tiles_of(order);
        let placements = compute_layout(LayoutId::Maximized, work_area, &windows, &opts)
            .expect("maximized layout must succeed");

        assert_eq!(placements.len(), order.len());

        for (i, (placement, &expected_window_id)) in placements.iter().zip(order).enumerate() {
            assert_eq!(
                placement.window,
                WindowId::new(expected_window_id),
                "window identity must follow input order at slot {i}"
            );
            assert_eq!(
                placement.frame, expected_frame,
                "window {expected_window_id} frame must equal expected frame regardless of order"
            );
            assert_eq!(placement.frame.x(), expected_frame.x());
            assert_eq!(placement.frame.y(), expected_frame.y());
            assert_eq!(placement.frame.width(), expected_frame.width());
            assert_eq!(placement.frame.height(), expected_frame.height());
        }
    }
}
