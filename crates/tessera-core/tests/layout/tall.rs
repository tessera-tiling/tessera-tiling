// SPDX-License-Identifier: GPL-3.0-or-later
//! Tall layout, master pane area and partition, and the layout options that drive them.

mod native_tall_layout {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(margins: Insets, main_pane_ratio: f64) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio,
            margins,
        }
    }

    fn frames(actual: &[tessera_core::layout::Placement]) -> Vec<Rect> {
        actual.iter().map(|placement| placement.frame).collect()
    }

    #[test]
    fn single_window_fills_work_area_inside_outer_margins() {
        let actual = compute_layout(
            LayoutId::Tall,
            rect(10, 20, 301, 201),
            &tiles(1),
            &options(
                Insets {
                    top: 11,
                    right: 13,
                    bottom: 17,
                    left: 19,
                },
                0.6,
            ),
        )
        .unwrap();

        assert_eq!(frames(&actual), [rect(29, 31, 269, 173)]);
    }

    #[test]
    fn two_windows_split_area_into_master_and_secondary_columns() {
        let actual = compute_layout(
            LayoutId::Tall,
            rect(10, 20, 301, 201),
            &tiles(2),
            &options(Insets::default(), 0.6),
        )
        .unwrap();

        assert_eq!(
            frames(&actual),
            [rect(10, 20, 181, 201), rect(191, 20, 120, 201)]
        );
    }

    #[test]
    fn secondary_windows_stack_vertically_with_equal_heights_when_divisible() {
        let actual = compute_layout(
            LayoutId::Tall,
            rect(7, 13, 301, 204),
            &tiles(4),
            &options(Insets::default(), 0.6),
        )
        .unwrap();

        assert_eq!(
            frames(&actual),
            [
                rect(7, 13, 181, 204),
                rect(188, 13, 120, 68),
                rect(188, 81, 120, 68),
                rect(188, 149, 120, 68),
            ]
        );
    }

    #[test]
    fn odd_remainders_are_distributed_cumulatively_without_pixel_drift() {
        for (height, count, expected_heights) in [
            (10, 4, &[3, 4, 3][..]),
            (11, 5, &[3, 3, 2, 3][..]),
            (13, 6, &[3, 2, 3, 2, 3][..]),
        ] {
            let area = rect(17, -9, 301, height);
            let count = count as u64;
            let actual = compute_layout(
                LayoutId::Tall,
                area,
                &tiles(count),
                &options(Insets::default(), 0.6),
            )
            .unwrap();

            let stack = &actual[1..];
            assert_eq!(stack.len(), expected_heights.len());
            let mut next_y = area.y();
            let mut covered_height = 0;
            for (placement, expected_height) in stack.iter().zip(expected_heights) {
                assert_eq!(placement.frame.x(), 198);
                assert_eq!(placement.frame.y(), next_y);
                assert_eq!(placement.frame.height(), *expected_height);
                next_y += *expected_height as i32;
                covered_height += *expected_height;
            }
            assert_eq!(covered_height, height);
            assert_eq!(next_y, area.y() + height as i32);

            let repeated = compute_layout(
                LayoutId::Tall,
                area,
                &tiles(count),
                &options(Insets::default(), 0.6),
            )
            .unwrap();
            assert_eq!(repeated, actual);
        }
    }
}

mod native_master_pane_area {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(main_pane_ratio: f64) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio,
            margins: Insets::default(),
        }
    }

    fn area(r: Rect) -> u64 {
        u64::from(r.width()) * u64::from(r.height())
    }

    #[test]
    fn zero_margins_master_area_proportion_strictly_approximates_split_ratio() {
        let ratios = [0.2, 0.25, 0.33, 0.4, 0.5, 0.6, 0.67, 0.75, 0.8];
        let layouts = [LayoutId::Tall, LayoutId::TallRight, LayoutId::Wide];
        let screens = [
            rect(0, 0, 1000, 1000),
            rect(0, 0, 1920, 1080),
            rect(100, 50, 2560, 1440),
            rect(-1920, 0, 1366, 768),
            rect(50, -50, 800, 600),
        ];

        for layout in layouts {
            for screen in screens {
                for &ratio in &ratios {
                    for win_count in [2, 3, 5] {
                        let placements =
                            compute_layout(layout, screen, &tiles(win_count), &options(ratio))
                                .expect("layout computation must succeed");
                        let master = placements[0].frame;
                        let master_area = area(master);
                        let total_area = area(screen);
                        let observed_ratio = master_area as f64 / total_area as f64;

                        let min_dim = screen.width().min(screen.height()) as f64;
                        let max_error = (1.0 / min_dim) + 1e-6;

                        assert!(
                            (observed_ratio - ratio).abs() <= max_error,
                            "layout {layout:?} on screen {screen:?} with ratio {ratio} and {win_count} windows: \
                         observed {observed_ratio} deviates from expected {ratio} by more than {max_error}"
                        );
                    }
                }
            }
        }
    }

    /// Rows: (ratio, exact master fraction numerator/denominator, screens, window counts).
    /// Master area must equal num/den of the screen exactly and the secondary panes the rest.
    #[test]
    fn exact_ratio_rows_yield_exact_master_and_secondary_area_fractions() {
        type Row = (f64, u64, u64, [Rect; 5], &'static [u64]);
        let rows: [Row; 2] = [
            (
                0.5,
                1,
                2,
                [
                    rect(0, 0, 1000, 1000),
                    rect(0, 0, 1920, 1080),
                    rect(50, -20, 2560, 1440),
                    rect(0, 0, 1280, 800),
                    rect(100, 200, 800, 600),
                ],
                &[2, 3, 4, 5, 6],
            ),
            (
                0.3,
                3,
                10,
                [
                    rect(0, 0, 1000, 1000),
                    rect(0, 0, 1920, 1080),
                    rect(10, 20, 2560, 1440),
                    rect(-500, 100, 1280, 720),
                    rect(0, 0, 800, 600),
                ],
                &[2, 3, 4, 5],
            ),
        ];

        for (ratio, num, den, screens, counts) in rows {
            for layout in [LayoutId::Tall, LayoutId::TallRight, LayoutId::Wide] {
                for screen in screens {
                    for &win_count in counts {
                        let placements =
                            compute_layout(layout, screen, &tiles(win_count), &options(ratio))
                                .expect("layout computation must succeed");
                        let master_area = area(placements[0].frame);
                        let secondary_area: u64 =
                            placements[1..].iter().map(|p| area(p.frame)).sum();
                        let total_area = area(screen);
                        let ctx = format!(
                            "layout {layout:?} on screen {screen:?} with {win_count} windows at ratio {ratio}"
                        );

                        assert_eq!(master_area * den, total_area * num, "master area: {ctx}");
                        assert_eq!(
                            secondary_area * den,
                            total_area * (den - num),
                            "secondary area: {ctx}"
                        );
                        let prop = master_area as f64 / total_area as f64;
                        assert!((prop - ratio).abs() < 1e-9, "float proportion: {ctx}");
                    }
                }
            }
        }
    }

    #[test]
    fn secondary_area_accounts_for_remaining_one_minus_r_proportion_accurately() {
        let ratios = [0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 0.75, 0.8];
        let layouts = [LayoutId::Tall, LayoutId::TallRight, LayoutId::Wide];
        let screens = [
            rect(0, 0, 1000, 1000),
            rect(0, 0, 1920, 1080),
            rect(50, 50, 1366, 768),
            rect(0, 0, 800, 600),
        ];

        for layout in layouts {
            for screen in screens {
                for &ratio in &ratios {
                    for win_count in [2, 3, 5, 8] {
                        let placements =
                            compute_layout(layout, screen, &tiles(win_count), &options(ratio))
                                .expect("layout computation must succeed");

                        let master_area = area(placements[0].frame);
                        let secondary_area: u64 =
                            placements[1..].iter().map(|p| area(p.frame)).sum();
                        let total_area = area(screen);

                        // 1. Pixel area conservation: master + secondary == total area
                        assert_eq!(
                            master_area + secondary_area,
                            total_area,
                            "layout {layout:?} must conserve pixels exactly between master and secondary panes"
                        );

                        // 2. Secondary area proportion accounts for (1.0 - ratio) accurately
                        let expected_secondary_ratio = 1.0 - ratio;
                        let observed_secondary_ratio = secondary_area as f64 / total_area as f64;

                        let min_dim = screen.width().min(screen.height()) as f64;
                        let max_error = (1.0 / min_dim) + 1e-6;

                        assert!(
                            (observed_secondary_ratio - expected_secondary_ratio).abs()
                                <= max_error,
                            "layout {layout:?} on screen {screen:?} with {win_count} windows: \
                         secondary ratio {observed_secondary_ratio} deviates from {expected_secondary_ratio} by > {max_error}"
                        );
                    }
                }
            }
        }
    }
}

mod native_master_partition {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    #[test]
    fn tall_master_width_is_half_of_standard_and_ultrawide_work_areas() {
        let options = LayoutOptions {
            margins: Insets {
                top: 10,
                right: 20,
                bottom: 30,
                left: 40,
            },
            ..LayoutOptions::default()
        };

        for (display, expected_master_width) in [
            (rect(0, 0, 1920, 1080), 930),
            (rect(0, 0, 3440, 1440), 1690),
        ] {
            let placements = compute_layout(LayoutId::Tall, display, &tiles(2), &options)
                .expect("two-pane tall layout should succeed");
            let master = &placements[0].frame;
            let secondary = &placements[1].frame;

            assert_eq!(master.width(), expected_master_width);
            assert_eq!(secondary.x(), master.x() + master.width() as i32);
            assert_eq!(
                master.width() + secondary.width(),
                display.width() - options.margins.left - options.margins.right
            );
            assert_eq!(master.x(), display.x() + options.margins.left as i32);
            assert_eq!(master.y(), display.y() + options.margins.top as i32);
            assert_eq!(
                master.height(),
                display.height() - options.margins.top - options.margins.bottom
            );
        }
    }

    #[test]
    fn wide_master_and_secondary_rows_partition_work_area_without_drift() {
        let area = rect(-17, 23, 1001, 801);
        let options = LayoutOptions {
            main_pane_ratio: 0.5,
            margins: Insets {
                top: 11,
                right: 13,
                bottom: 17,
                left: 19,
            },
            ..LayoutOptions::default()
        };
        let placements = compute_layout(LayoutId::Wide, area, &tiles(2), &options)
            .expect("two-row wide layout should succeed");
        let work_y = area.y() + options.margins.top as i32;
        let work_height = area.height() - options.margins.top - options.margins.bottom;

        assert_eq!(placements[0].frame.y(), work_y);
        assert_eq!(placements[0].frame.height(), 387);
        assert_eq!(placements[1].frame.y(), work_y + 387);
        assert_eq!(
            placements[0].frame.height() + placements[1].frame.height(),
            work_height
        );
        assert_eq!(
            placements[1].frame.y() + placements[1].frame.height() as i32,
            work_y + work_height as i32
        );
        assert_eq!(
            placements[0].frame.x(),
            area.x() + options.margins.left as i32
        );
        assert_eq!(
            placements[0].frame.width(),
            area.width() - options.margins.left - options.margins.right
        );
    }

    #[test]
    fn wide_fractional_column_boundaries_round_cumulatively_without_pixel_drift() {
        let area = rect(7, -5, 10, 9);
        let options = LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            ..LayoutOptions::default()
        };
        let placements = compute_layout(LayoutId::Wide, area, &tiles(5), &options)
            .expect("wide layout with fractional boundaries should succeed");
        let columns = &placements[1..];
        let expected_widths = [3, 2, 3, 2];
        let mut edge = area.x();

        for (placement, expected_width) in columns.iter().zip(expected_widths) {
            assert_eq!(placement.frame.x(), edge);
            assert_eq!(placement.frame.width(), expected_width);
            edge += expected_width as i32;
        }

        assert_eq!(edge, area.x() + area.width() as i32);
    }
}

mod native_layout_options_default {
    use tessera_core::layout::LayoutOptions;

    #[test]
    fn default_options_use_standard_main_pane_ratio() {
        assert_eq!(LayoutOptions::default().main_pane_ratio, 0.5);
    }

    #[test]
    fn default_options_use_standard_main_pane_count() {
        assert_eq!(LayoutOptions::default().main_pane_count, 1);
    }

    #[test]
    fn cloned_options_are_identical_and_independent() {
        let original = LayoutOptions::default();
        let mut cloned = original;

        assert_eq!(cloned, original);
        cloned.main_pane_ratio = 0.75;

        assert_eq!(original.main_pane_ratio, 0.5);
        assert_eq!(cloned.main_pane_ratio, 0.75);
    }

    #[test]
    fn debug_output_shows_clear_option_values() {
        let options = LayoutOptions::default();

        assert_eq!(
            format!("{options:?}"),
            "LayoutOptions { main_pane_count: 1, main_pane_ratio: 0.5, margins: Insets { top: 0, right: 0, bottom: 0, left: 0 } }"
        );
    }
}

mod native_layout_options_mutation {
    use tessera_core::commands::{Command, MAX_MAIN_RATIO, MIN_MAIN_RATIO, apply_command};
    use tessera_core::layout::LayoutOptions;
    use tessera_core::model::Session;

    #[test]
    fn setting_main_pane_ratio_updates_ratio_field() {
        let mut state = Session::default();

        apply_command(&mut state, Command::SetMainPaneRatio(0.7)).expect("set ratio");

        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.7);
    }

    #[test]
    fn increasing_main_pane_count_updates_count_field() {
        let mut state = Session::default();

        apply_command(&mut state, Command::IncreaseMainPaneCount).expect("increase count");

        assert_eq!(state.shared_layout().options.main_pane_count, 2);
    }

    #[test]
    fn setting_main_pane_ratio_clamps_out_of_bounds_values() {
        let mut state = Session::default();

        apply_command(&mut state, Command::SetMainPaneRatio(-1.0)).expect("set low ratio");
        assert_eq!(
            state.shared_layout().options.main_pane_ratio,
            MIN_MAIN_RATIO
        );

        apply_command(&mut state, Command::SetMainPaneRatio(2.0)).expect("set high ratio");
        assert_eq!(
            state.shared_layout().options.main_pane_ratio,
            MAX_MAIN_RATIO
        );
    }

    #[test]
    fn decreasing_main_pane_count_does_not_go_below_one() {
        let mut state = Session::default();

        apply_command(&mut state, Command::DecreaseMainPaneCount).expect_err("count is at minimum");

        assert_eq!(
            state.shared_layout().options.main_pane_count,
            LayoutOptions::default().main_pane_count
        );
        assert_eq!(state.shared_layout().options.main_pane_count, 1);
    }
}
