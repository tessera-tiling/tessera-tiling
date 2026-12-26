// SPDX-License-Identifier: GPL-3.0-or-later
//! Master slot width and height, and the master count.

mod native_master_slot_height {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(margins: Insets, main_pane_ratio: f64) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio,
            margins,
        }
    }

    #[test]
    fn tall_master_height_strictly_equals_usable_screen_height_minus_outer_margins() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(0, 0, 1920, 1080),
                Insets {
                    top: 25,
                    right: 15,
                    bottom: 35,
                    left: 15,
                },
            ),
            (
                rect(-1920, 100, 1920, 1000),
                Insets {
                    top: 40,
                    right: 0,
                    bottom: 60,
                    left: 0,
                },
            ),
            (
                rect(100, 200, 800, 600),
                Insets {
                    top: 12,
                    right: 18,
                    bottom: 24,
                    left: 30,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.5);
            let actual = compute_layout(LayoutId::Tall, area, &tiles(1), &opts).unwrap();
            assert_eq!(actual.len(), 1);

            let master = actual[0];
            let expected_usable_height = area.height() - margins.top - margins.bottom;
            assert_eq!(
                master.frame.height(),
                expected_usable_height,
                "master window height must strictly equal usable height minus margins"
            );
        }
    }

    #[test]
    fn adding_one_to_fifty_secondary_windows_preserves_master_height() {
        let area = rect(0, 0, 2560, 1440);
        let margins = Insets {
            top: 30,
            right: 20,
            bottom: 50,
            left: 20,
        };
        let opts = options(margins, 0.5);
        let expected_usable_height = area.height() - margins.top - margins.bottom;

        // Single window (only master)
        let single = compute_layout(LayoutId::Tall, area, &tiles(1), &opts).unwrap();
        assert_eq!(single[0].frame.height(), expected_usable_height);

        // Adding 1 to 50 secondary windows (total windows 2..=51)
        for secondary_count in 1..=50 {
            let total_count = 1 + secondary_count;
            let actual = compute_layout(LayoutId::Tall, area, &tiles(total_count), &opts).unwrap();
            assert_eq!(actual.len(), total_count as usize);

            let master = actual[0];
            assert_eq!(
                master.window,
                WindowId::new(1),
                "first placement must be master window"
            );
            assert_eq!(
                master.frame.height(),
                expected_usable_height,
                "master height must never change when adding secondary windows (secondary count = {})",
                secondary_count
            );
            assert_eq!(
                master.frame.height(),
                single[0].frame.height(),
                "master height must match single-window baseline"
            );
        }
    }

    #[test]
    fn master_window_y_strictly_equals_top_work_area_margin_offset() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(0, 32, 1920, 1048),
                Insets {
                    top: 18,
                    right: 10,
                    bottom: 22,
                    left: 10,
                },
            ),
            (
                rect(-1920, -500, 1920, 1200),
                Insets {
                    top: 45,
                    right: 30,
                    bottom: 15,
                    left: 30,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.5);
            let expected_top_y = area.y() + margins.top as i32;

            for secondary_count in 0..=50 {
                let total_count = 1 + secondary_count;
                let actual =
                    compute_layout(LayoutId::Tall, area, &tiles(total_count), &opts).unwrap();
                let master = actual[0];

                assert_eq!(
                    master.frame.y(),
                    expected_top_y,
                    "master window y must strictly equal top work area margin offset for total_count = {}",
                    total_count
                );
            }
        }
    }

    #[test]
    fn master_window_bottom_edge_strictly_aligns_with_bottom_work_area_margin() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(0, 0, 1920, 1080),
                Insets {
                    top: 20,
                    right: 15,
                    bottom: 40,
                    left: 15,
                },
            ),
            (
                rect(100, 50, 1600, 900),
                Insets {
                    top: 10,
                    right: 10,
                    bottom: 25,
                    left: 10,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.5);
            let expected_bottom_edge = area.y() + area.height() as i32 - margins.bottom as i32;

            for secondary_count in 0..=50 {
                let total_count = 1 + secondary_count;
                let actual =
                    compute_layout(LayoutId::Tall, area, &tiles(total_count), &opts).unwrap();
                let master = actual[0];
                let actual_bottom_edge = master.frame.y() + master.frame.height() as i32;

                assert_eq!(
                    actual_bottom_edge, expected_bottom_edge,
                    "master window bottom edge must strictly align with bottom work area margin for total_count = {}",
                    total_count
                );
            }
        }
    }

    #[test]
    fn master_slot_height_invariants_across_ratios_and_secondary_counts() {
        let area = rect(50, 100, 1800, 1000);
        let margins = Insets {
            top: 28,
            right: 14,
            bottom: 36,
            left: 14,
        };
        let ratios = [0.1, 0.25, 0.5, 0.75, 0.9];

        let expected_height = area.height() - margins.top - margins.bottom;
        let expected_top = area.y() + margins.top as i32;
        let expected_bottom = area.y() + area.height() as i32 - margins.bottom as i32;

        for ratio in ratios {
            let opts = options(margins, ratio);

            for secondary_count in [0, 1, 5, 10, 25, 50] {
                let total = 1 + secondary_count;
                let actual = compute_layout(LayoutId::Tall, area, &tiles(total), &opts).unwrap();
                let master = actual[0];

                assert_eq!(master.frame.height(), expected_height);
                assert_eq!(master.frame.y(), expected_top);
                assert_eq!(
                    master.frame.y() + master.frame.height() as i32,
                    expected_bottom
                );
            }
        }
    }
}

mod native_master_slot_width {
    use tessera_core::geometry::Insets;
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

    #[test]
    fn wide_master_width_strictly_equals_usable_screen_width_minus_outer_margins() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(0, 0, 1920, 1080),
                Insets {
                    top: 20,
                    right: 30,
                    bottom: 20,
                    left: 30,
                },
            ),
            (
                rect(0, 0, 3440, 1440),
                Insets {
                    top: 15,
                    right: 45,
                    bottom: 25,
                    left: 35,
                },
            ),
            (
                rect(-1920, 100, 1920, 1200),
                Insets {
                    top: 10,
                    right: 18,
                    bottom: 12,
                    left: 22,
                },
            ),
            (
                rect(143, -77, 1366, 768),
                Insets {
                    top: 50,
                    right: 73,
                    bottom: 40,
                    left: 61,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.5);
            let expected_usable_width = area.width() - margins.left - margins.right;

            let placements_single = compute_layout(LayoutId::Wide, area, &tiles(1), &opts)
                .expect("single window wide layout should succeed");
            assert_eq!(
                placements_single[0].frame.width(),
                expected_usable_width,
                "master width for single window must match usable width exactly"
            );

            for secondary in 1..=5 {
                let placements = compute_layout(LayoutId::Wide, area, &tiles(1 + secondary), &opts)
                    .expect("wide layout with secondary windows should succeed");
                assert_eq!(
                    placements[0].frame.width(),
                    expected_usable_width,
                    "master width with {secondary} secondary windows must match usable width exactly"
                );
            }
        }
    }

    #[test]
    fn adding_one_to_fifty_secondary_windows_preserves_master_width() {
        let area = rect(-50, 80, 2560, 1440);
        let margins = Insets {
            top: 24,
            right: 36,
            bottom: 28,
            left: 44,
        };
        let opts = options(margins, 0.6);
        let expected_usable_width = area.width() - margins.left - margins.right;

        let single = compute_layout(LayoutId::Wide, area, &tiles(1), &opts)
            .expect("single window wide layout should succeed");
        let baseline_master_width = single[0].frame.width();
        assert_eq!(baseline_master_width, expected_usable_width);

        for secondary_count in 1..=50 {
            let total_windows = 1 + secondary_count;
            let placements = compute_layout(LayoutId::Wide, area, &tiles(total_windows), &opts)
                .expect("wide layout evaluation should succeed");

            assert_eq!(
                placements[0].frame.width(),
                baseline_master_width,
                "master width must remain strictly invariant when secondary window count is {secondary_count}"
            );
        }
    }

    #[test]
    fn master_window_x_coordinate_equals_left_work_area_margin_offset() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(100, 200, 1920, 1080),
                Insets {
                    top: 10,
                    right: 20,
                    bottom: 10,
                    left: 30,
                },
            ),
            (
                rect(-1440, 50, 1440, 900),
                Insets {
                    top: 0,
                    right: 15,
                    bottom: 0,
                    left: 45,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.5);
            let expected_x = area.x() + margins.left as i32;

            for secondary_count in 0..=50 {
                let total_windows = 1 + secondary_count;
                let placements = compute_layout(LayoutId::Wide, area, &tiles(total_windows), &opts)
                    .expect("wide layout should succeed");

                assert_eq!(
                    placements[0].frame.x(),
                    expected_x,
                    "master x coordinate with {secondary_count} secondaries must strictly match left offset"
                );
            }
        }
    }

    #[test]
    fn master_window_right_edge_strictly_aligns_with_right_work_area_margin() {
        let test_cases = [
            (rect(0, 0, 1920, 1080), Insets::default()),
            (
                rect(50, -30, 2560, 1440),
                Insets {
                    top: 12,
                    right: 64,
                    bottom: 18,
                    left: 32,
                },
            ),
            (
                rect(-1920, 0, 1920, 1080),
                Insets {
                    top: 5,
                    right: 27,
                    bottom: 5,
                    left: 19,
                },
            ),
        ];

        for (area, margins) in test_cases {
            let opts = options(margins, 0.45);
            let expected_right_edge =
                (area.x() as i64) + (area.width() as i64) - (margins.right as i64);

            for secondary_count in 0..=50 {
                let total_windows = 1 + secondary_count;
                let placements = compute_layout(LayoutId::Wide, area, &tiles(total_windows), &opts)
                    .expect("wide layout should succeed");

                let master = placements[0].frame;
                let actual_right_edge = (master.x() as i64) + (master.width() as i64);

                assert_eq!(
                    actual_right_edge, expected_right_edge,
                    "master right edge with {secondary_count} secondaries must strictly align with right work area margin"
                );
            }
        }
    }

    #[test]
    fn master_slot_width_invariants_across_ratios_and_secondary_counts() {
        let area = rect(120, 45, 3840, 2160);
        let margins = Insets {
            top: 16,
            right: 48,
            bottom: 24,
            left: 36,
        };
        let expected_x = area.x() + margins.left as i32;
        let expected_width = area.width() - margins.left - margins.right;
        let expected_right = (area.x() as i64) + (area.width() as i64) - (margins.right as i64);

        for ratio in [0.2, 0.33, 0.5, 0.75, 0.85] {
            let opts = options(margins, ratio);

            for secondary_count in 0..=50 {
                let placements =
                    compute_layout(LayoutId::Wide, area, &tiles(1 + secondary_count), &opts)
                        .expect("wide layout should succeed");

                let master = placements[0].frame;
                assert_eq!(master.x(), expected_x);
                assert_eq!(master.width(), expected_width);
                assert_eq!(
                    (master.x() as i64) + (master.width() as i64),
                    expected_right
                );
            }
        }
    }
}

mod native_master_count {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::error::CoreError;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, Placement, WindowId, WindowTile, compute_layout};
    use tessera_core::model::Session;

    fn placements(state: &Session) -> Vec<Placement> {
        let windows: Vec<_> = (1..=3)
            .map(|id| WindowTile {
                window: WindowId::new(id),
            })
            .collect();
        compute_layout(
            LayoutId::Tall,
            Rect::new(0, 0, 1000, 600).unwrap(),
            &windows,
            &state.effective(None).options,
        )
        .unwrap()
    }

    fn placement(id: u64, x: i32, y: i32, width: u32, height: u32) -> Placement {
        Placement {
            window: WindowId::new(id),
            frame: Rect::new(x, y, width, height).unwrap(),
        }
    }

    #[test]
    fn increasing_master_count_promotes_top_stack_window() {
        let mut state = Session::default();
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 500, 600),
                placement(2, 500, 0, 500, 300),
                placement(3, 500, 300, 500, 300),
            ]
        );
        apply_command(&mut state, Command::IncreaseMainPaneCount).unwrap();
        assert_eq!(state.effective(None).options.main_pane_count, 2);
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 500, 300),
                placement(2, 0, 300, 500, 300),
                placement(3, 500, 0, 500, 600),
            ]
        );
    }

    #[test]
    fn decreasing_master_count_demotes_bottom_master_window() {
        let mut state = Session::default();
        apply_command(&mut state, Command::IncreaseMainPaneCount).unwrap();
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 500, 300),
                placement(2, 0, 300, 500, 300),
                placement(3, 500, 0, 500, 600),
            ]
        );
        apply_command(&mut state, Command::DecreaseMainPaneCount).unwrap();
        assert_eq!(state.effective(None).options.main_pane_count, 1);
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 500, 600),
                placement(2, 500, 0, 500, 300),
                placement(3, 500, 300, 500, 300),
            ]
        );
    }

    #[test]
    fn master_count_cannot_drop_below_one() {
        let mut state = Session::default();
        assert_eq!(
            apply_command(&mut state, Command::DecreaseMainPaneCount),
            Err(CoreError::InvalidMainPaneCount)
        );
        assert_eq!(state.effective(None).options.main_pane_count, 1);
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 500, 600),
                placement(2, 500, 0, 500, 300),
                placement(3, 500, 300, 500, 300),
            ]
        );
    }

    #[test]
    fn master_count_above_window_count_uses_full_width() {
        let mut state = Session::default();
        for _ in 0..3 {
            apply_command(&mut state, Command::IncreaseMainPaneCount).unwrap();
        }
        assert_eq!(state.effective(None).options.main_pane_count, 4);
        assert_eq!(
            placements(&state),
            vec![
                placement(1, 0, 0, 1000, 200),
                placement(2, 0, 200, 1000, 200),
                placement(3, 0, 400, 1000, 200),
            ]
        );
    }
}
