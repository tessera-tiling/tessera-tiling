// SPDX-License-Identifier: GPL-3.0-or-later
//! Main-pane ratios: steps, monotonicity and area scaling.

mod native_ratio_steps {
    //! Stepwise master-ratio adjustment and boundary tests.

    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;

    const OUTPUT: OutputId = OutputId::new(0);

    fn state_with_windows() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, Rect::new(0, 0, 1600, 900).unwrap());
        state.windows = (1..=2)
            .map(|id| {
                let mut w = Window::new(WindowId::new(id), OUTPUT, WorkspaceId::new(0));
                w.observed.identity.instance = "test".into();
                w.observed.identity.class = "Test".into();
                w.observed.client = Rect::new(0, 0, 400, 300);
                (w.id(), w)
            })
            .collect();
        state
            .record_focus(Some(WindowId::new(1)))
            .expect("focus a known window");
        state
    }

    #[test]
    fn adjust_ratio_increments_master_ratio_step_by_step() {
        let mut state = state_with_windows();

        for (expected, command) in [
            (0.55, Command::ExpandMain),
            (0.60, Command::ExpandMain),
            (0.65, Command::ExpandMain),
        ] {
            apply_command(&mut state, command).unwrap();
            assert!((state.shared_layout().options.main_pane_ratio - expected).abs() < 1e-12);
        }
    }
    #[test]
    fn adjust_ratio_clamps_repeated_increments_at_maximum() {
        let mut state = state_with_windows();

        for _ in 0..12 {
            apply_command(&mut state, Command::ExpandMain).unwrap();
        }

        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.95);
    }

    #[test]
    fn adjust_ratio_decrements_master_ratio_step_by_step() {
        let mut state = state_with_windows();

        for (expected, command) in [
            (0.45, Command::ShrinkMain),
            (0.40, Command::ShrinkMain),
            (0.35, Command::ShrinkMain),
        ] {
            apply_command(&mut state, command).unwrap();
            assert!((state.shared_layout().options.main_pane_ratio - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn adjust_ratio_clamps_repeated_decrements_at_minimum() {
        let mut state = state_with_windows();

        for _ in 0..12 {
            apply_command(&mut state, Command::ShrinkMain).unwrap();
        }

        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.05);
    }
}

mod native_ratios {
    //! Contract tests for adjustable master-pane ratios and tiling geometry.

    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    const OUTPUT: OutputId = OutputId::new(0);

    use crate::layout::rects::rect;
    use crate::layout::windows::window;

    fn state_with_windows(count: u64) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, rect(0, 0, 2000, 1000));
        state.set_output_layout(OUTPUT, LayoutId::Tall);
        state.windows = (1..=count)
            .map(|id| {
                let w = window(id);
                (w.id(), w)
            })
            .collect();
        state
            .record_focus((count > 0).then_some(WindowId::new(1)))
            .expect("focus a known window");
        state
    }

    fn frame_of(state: &Session, id: u64) -> Rect {
        state
            .placements_for_output(OUTPUT)
            .expect("layout must succeed")
            .into_iter()
            .find(|placement| placement.window == WindowId::new(id))
            .expect("window must be tiled")
            .frame
    }

    #[test]
    fn ratio_clamping_keeps_master_split_inside_open_unit_interval() {
        let mut state = state_with_windows(2);

        apply_command(&mut state, Command::SetMainPaneRatio(0.0)).unwrap();
        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.05);
        apply_command(&mut state, Command::SetMainPaneRatio(1.0)).unwrap();
        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.95);

        for (ratio, expected) in [(0.01, 0.05), (0.99, 0.95), (0.6, 0.6)] {
            apply_command(&mut state, Command::SetMainPaneRatio(ratio)).unwrap();
            assert_eq!(state.shared_layout().options.main_pane_ratio, expected);
        }
    }

    #[test]
    fn main_ratio_adjustments_apply_configured_increment_and_decrement() {
        let mut state = state_with_windows(2);
        state.set_resize_step(0.12).unwrap();

        apply_command(&mut state, Command::ExpandMain).unwrap();
        assert!((state.shared_layout().options.main_pane_ratio - 0.62).abs() < 1e-9);
        apply_command(&mut state, Command::ShrinkMain).unwrap();
        assert!((state.shared_layout().options.main_pane_ratio - 0.5).abs() < 1e-9);
    }

    #[test]
    fn resizing_master_area_redistributes_stack_windows_and_remaining_space() {
        let mut state = state_with_windows(4);
        state.set_work_area(OUTPUT, rect(0, 0, 1600, 900));

        let before_main = frame_of(&state, 1);
        let before_stack_a = frame_of(&state, 2);
        let before_stack_b = frame_of(&state, 3);
        let before_stack_c = frame_of(&state, 4);
        assert_eq!(before_main, rect(0, 0, 800, 900));
        assert_eq!(before_stack_a, Rect::new(800, 0, 800, 300).unwrap());
        assert_eq!(before_stack_b, Rect::new(800, 300, 800, 300).unwrap());
        assert_eq!(before_stack_c, Rect::new(800, 600, 800, 300).unwrap());

        apply_command(&mut state, Command::SetMainPaneRatio(0.6)).unwrap();

        assert_eq!(frame_of(&state, 1), rect(0, 0, 960, 900));
        assert_eq!(frame_of(&state, 2), Rect::new(960, 0, 640, 300).unwrap());
        assert_eq!(frame_of(&state, 3), Rect::new(960, 300, 640, 300).unwrap());
        assert_eq!(frame_of(&state, 4), Rect::new(960, 600, 640, 300).unwrap());
    }

    #[test]
    fn selecting_unvisited_layout_resets_ratio_to_default_split_proportion() {
        let mut state = state_with_windows(2);
        apply_command(&mut state, Command::SetMainPaneRatio(0.7)).unwrap();
        assert_eq!(frame_of(&state, 1).width(), 1400);

        apply_command(&mut state, Command::SelectLayout(LayoutId::Column)).unwrap();

        assert_eq!(state.shared_layout().options.main_pane_ratio, 0.5);
        assert_eq!(frame_of(&state, 1).width(), 1000);
        assert_eq!(frame_of(&state, 2).width(), 1000);
    }
}

mod native_layout_ratios_monotonicity {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{
        LayoutId, LayoutOptions, Placement, WindowId, WindowTile, compute_layout,
    };

    fn area(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(x, y, width, height).expect("test area must be non-empty")
    }

    fn windows(count: u64) -> Vec<WindowTile> {
        (1..=count)
            .map(|id| WindowTile {
                window: WindowId::new(id),
            })
            .collect()
    }

    fn layout(layout: LayoutId, work_area: Rect, ratio: f64) -> Vec<Placement> {
        compute_layout(
            layout,
            work_area,
            &windows(3),
            &LayoutOptions {
                main_pane_count: 1,
                main_pane_ratio: ratio,
                margins: Insets::default(),
            },
        )
        .expect("valid ratio layout")
    }

    fn frame_area(frame: Rect) -> u64 {
        u64::from(frame.width()) * u64::from(frame.height())
    }

    #[test]
    fn increasing_ratio_strictly_increases_tall_master_column_width() {
        let work_area = area(-37, 19, 1001, 701);
        let narrow = layout(LayoutId::Tall, work_area, 0.35);
        let wide = layout(LayoutId::Tall, work_area, 0.65);

        assert!(narrow[0].frame.width() < wide[0].frame.width());
        assert_eq!(narrow[0].frame.height(), work_area.height());
        assert_eq!(wide[0].frame.height(), work_area.height());
    }

    #[test]
    fn increasing_ratio_strictly_increases_wide_master_row_height() {
        let work_area = area(23, -41, 1001, 701);
        let short = layout(LayoutId::Wide, work_area, 0.35);
        let tall = layout(LayoutId::Wide, work_area, 0.65);

        assert!(short[0].frame.height() < tall[0].frame.height());
        assert_eq!(short[0].frame.width(), work_area.width());
        assert_eq!(tall[0].frame.width(), work_area.width());
    }

    #[test]
    fn secondary_area_strictly_decreases_as_ratio_increases() {
        let work_area = area(11, 29, 1001, 701);

        for layout_id in [LayoutId::Tall, LayoutId::Wide] {
            let lower_ratio = layout(layout_id, work_area, 0.35);
            let higher_ratio = layout(layout_id, work_area, 0.65);
            let lower_secondary_area: u64 =
                lower_ratio[1..].iter().map(|p| frame_area(p.frame)).sum();
            let higher_secondary_area: u64 =
                higher_ratio[1..].iter().map(|p| frame_area(p.frame)).sum();

            assert!(
                higher_secondary_area < lower_secondary_area,
                "{layout_id:?}: secondary area {higher_secondary_area} must be less than {lower_secondary_area}"
            );
        }
    }

    #[test]
    fn tall_and_wide_slots_cover_usable_area_exactly_without_gaps_or_overlap() {
        let work_area = area(-17, 31, 1001, 701);

        for layout_id in [LayoutId::Tall, LayoutId::Wide] {
            let placements = layout(layout_id, work_area, 0.63);
            let total_area: u64 = placements.iter().map(|p| frame_area(p.frame)).sum();

            assert_eq!(total_area, frame_area(work_area), "{layout_id:?}");
            for placement in &placements {
                let frame = placement.frame;
                assert!(frame.x() >= work_area.x());
                assert!(frame.y() >= work_area.y());
                assert!(
                    i64::from(frame.x()) + i64::from(frame.width())
                        <= i64::from(work_area.x()) + i64::from(work_area.width())
                );
                assert!(
                    i64::from(frame.y()) + i64::from(frame.height())
                        <= i64::from(work_area.y()) + i64::from(work_area.height())
                );
            }
            for (index, first) in placements.iter().enumerate() {
                for second in &placements[index + 1..] {
                    assert!(
                        first.frame.intersection(second.frame).is_none(),
                        "{layout_id:?}"
                    );
                }
            }
        }
    }
}

mod native_monotonic_area_scaling {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(main_pane_count: usize, main_pane_ratio: f64) -> LayoutOptions {
        LayoutOptions {
            main_pane_count,
            main_pane_ratio,
            margins: Insets::default(),
        }
    }

    #[test]
    fn enlarging_work_area_width_increases_master_column_width() {
        let opts = options(1, 0.5);
        let win_tiles = tiles(3);
        let widths = [800, 1024, 1280, 1600, 1920, 2560, 3840];

        // Layouts whose master pane is always a column, whatever the aspect ratio.
        let column_layouts = [
            LayoutId::Tall,
            LayoutId::TallRight,
            LayoutId::ThreeColumnLeft,
            LayoutId::ThreeColumnRight,
            LayoutId::WidescreenTall,
            LayoutId::WidescreenTallRight,
        ];

        for &layout in &column_layouts {
            for &h in &[600, 1080, 1440] {
                for window in widths.windows(2) {
                    let w1 = window[0];
                    let w2 = window[1];

                    let p1 = compute_layout(layout, rect(0, 0, w1, h), &win_tiles, &opts)
                        .expect("layout computation on area 1 must succeed");
                    let p2 = compute_layout(layout, rect(0, 0, w2, h), &win_tiles, &opts)
                        .expect("layout computation on area 2 must succeed");

                    let master_w1 = p1[0].frame.width();
                    let master_w2 = p2[0].frame.width();

                    assert!(
                        master_w2 > master_w1,
                        "layout {layout:?}: enlarging width from {w1} to {w2} must strictly increase master width (got {master_w1} vs {master_w2})"
                    );
                }
            }
        }

        // The two-pane layouts swap to a row split once the area turns portrait,
        // so the master column only exists while the area is landscape. The
        // comparison stays inside that regime.
        let aspect_layouts = [LayoutId::TwoPane, LayoutId::TwoPaneRight];

        for &layout in &aspect_layouts {
            for &h in &[400, 600] {
                for window in widths.windows(2) {
                    let w1 = window[0];
                    let w2 = window[1];
                    assert!(w2 > h, "the compared areas must stay landscape");

                    let p1 = compute_layout(layout, rect(0, 0, w1, h), &win_tiles, &opts)
                        .expect("layout computation on area 1 must succeed");
                    let p2 = compute_layout(layout, rect(0, 0, w2, h), &win_tiles, &opts)
                        .expect("layout computation on area 2 must succeed");

                    let master_w1 = p1[0].frame.width();
                    let master_w2 = p2[0].frame.width();

                    assert!(
                        master_w2 > master_w1,
                        "layout {layout:?}: enlarging width from {w1} to {w2} must strictly increase master width (got {master_w1} vs {master_w2})"
                    );
                }
            }
        }
    }

    #[test]
    fn enlarging_work_area_height_increases_master_column_height() {
        let widths = [1024, 1920, 2560];

        let wide_layouts = [LayoutId::Wide, LayoutId::Row];
        let win_tiles_3 = tiles(3);
        let opts = options(1, 0.5);

        for &layout in &wide_layouts {
            for &w in &widths {
                let heights = [600, 720, 900, 1080, 1440, 2160];
                for window in heights.windows(2) {
                    let h1 = window[0];
                    let h2 = window[1];

                    let p1 = compute_layout(layout, rect(0, 0, w, h1), &win_tiles_3, &opts)
                        .expect("layout computation on area 1 must succeed");
                    let p2 = compute_layout(layout, rect(0, 0, w, h2), &win_tiles_3, &opts)
                        .expect("layout computation on area 2 must succeed");

                    let master_h1 = p1[0].frame.height();
                    let master_h2 = p2[0].frame.height();

                    assert!(
                        master_h2 > master_h1,
                        "layout {layout:?}: enlarging height from {h1} to {h2} must strictly increase master height (got {master_h1} vs {master_h2})"
                    );
                }
            }
        }

        let tall_layouts = [LayoutId::Tall, LayoutId::TallRight];
        let opts_2_masters = options(2, 0.5);
        let win_tiles_4 = tiles(4);

        for &layout in &tall_layouts {
            for &w in &widths {
                let heights = [600, 800, 1080, 1440, 2160];
                for window in heights.windows(2) {
                    let h1 = window[0];
                    let h2 = window[1];

                    let p1 =
                        compute_layout(layout, rect(0, 0, w, h1), &win_tiles_4, &opts_2_masters)
                            .expect("layout computation on area 1 must succeed");
                    let p2 =
                        compute_layout(layout, rect(0, 0, w, h2), &win_tiles_4, &opts_2_masters)
                            .expect("layout computation on area 2 must succeed");

                    for master_idx in 0..2 {
                        let master_h1 = p1[master_idx].frame.height();
                        let master_h2 = p2[master_idx].frame.height();

                        assert!(
                            master_h2 > master_h1,
                            "layout {layout:?}: master {master_idx} height must increase when work area height increases from {h1} to {h2} (got {master_h1} vs {master_h2})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn enlarging_work_area_dimensions_strictly_increases_all_individual_slot_areas() {
        let layouts = [
            LayoutId::Tall,
            LayoutId::TallRight,
            LayoutId::Wide,
            LayoutId::TwoPane,
            LayoutId::ThreeColumnLeft,
            LayoutId::Column,
            LayoutId::Row,
            LayoutId::Grid,
            LayoutId::Bsp,
        ];

        let dimension_steps = [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ];

        let opts = options(1, 0.5);

        for &layout in &layouts {
            for count in [1, 2, 3, 5] {
                let win_tiles = tiles(count as u64);

                for window in dimension_steps.windows(2) {
                    let (w1, h1) = window[0];
                    let (w2, h2) = window[1];

                    let p1 = compute_layout(layout, rect(0, 0, w1, h1), &win_tiles, &opts)
                        .expect("layout 1 must succeed");
                    let p2 = compute_layout(layout, rect(0, 0, w2, h2), &win_tiles, &opts)
                        .expect("layout 2 must succeed");

                    assert_eq!(p1.len(), count);
                    assert_eq!(p2.len(), count);

                    for i in 0..count {
                        let area1 =
                            u64::from(p1[i].frame.width()) * u64::from(p1[i].frame.height());
                        let area2 =
                            u64::from(p2[i].frame.width()) * u64::from(p2[i].frame.height());

                        assert!(
                            area2 > area1,
                            "layout {layout:?}, window {i}/{count}: enlarging dimensions ({w1}x{h1}) -> ({w2}x{h2}) must strictly increase slot area (got {area1} vs {area2})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn scaling_factor_preserves_relative_proportion_between_master_and_stack_panes() {
        let layouts = [
            LayoutId::Tall,
            LayoutId::TallRight,
            LayoutId::Wide,
            LayoutId::TwoPane,
        ];

        let base_dimensions = [(960, 540), (1280, 720), (1920, 1080)];

        let scale_factors = [2u32, 3u32, 4u32];
        let win_tiles = tiles(3);
        let opts = options(1, 0.5);

        for &layout in &layouts {
            for &(base_w, base_h) in &base_dimensions {
                let base_placements =
                    compute_layout(layout, rect(0, 0, base_w, base_h), &win_tiles, &opts)
                        .expect("base layout must succeed");

                let master_area_base = u64::from(base_placements[0].frame.width())
                    * u64::from(base_placements[0].frame.height());
                let stack_area_base: u64 = base_placements[1..]
                    .iter()
                    .map(|p| u64::from(p.frame.width()) * u64::from(p.frame.height()))
                    .sum();

                let base_ratio =
                    master_area_base as f64 / (master_area_base + stack_area_base) as f64;

                for &k in &scale_factors {
                    let scaled_w = base_w * k;
                    let scaled_h = base_h * k;

                    let scaled_placements =
                        compute_layout(layout, rect(0, 0, scaled_w, scaled_h), &win_tiles, &opts)
                            .expect("scaled layout must succeed");

                    let master_area_scaled = u64::from(scaled_placements[0].frame.width())
                        * u64::from(scaled_placements[0].frame.height());
                    let stack_area_scaled: u64 = scaled_placements[1..]
                        .iter()
                        .map(|p| u64::from(p.frame.width()) * u64::from(p.frame.height()))
                        .sum();

                    let scaled_ratio =
                        master_area_scaled as f64 / (master_area_scaled + stack_area_scaled) as f64;

                    let diff = (scaled_ratio - base_ratio).abs();
                    assert!(
                        diff < 0.005,
                        "layout {layout:?}, scale {k}x from {base_w}x{base_h}: master proportion difference {diff} exceeds threshold (base={base_ratio}, scaled={scaled_ratio})"
                    );

                    for stack_idx in 1..win_tiles.len() {
                        let base_stack_slot = u64::from(base_placements[stack_idx].frame.width())
                            * u64::from(base_placements[stack_idx].frame.height());
                        let scaled_stack_slot =
                            u64::from(scaled_placements[stack_idx].frame.width())
                                * u64::from(scaled_placements[stack_idx].frame.height());

                        let base_slot_prop =
                            base_stack_slot as f64 / (master_area_base + stack_area_base) as f64;
                        let scaled_slot_prop = scaled_stack_slot as f64
                            / (master_area_scaled + stack_area_scaled) as f64;

                        let slot_diff = (scaled_slot_prop - base_slot_prop).abs();
                        assert!(
                            slot_diff < 0.005,
                            "layout {layout:?}, slot {stack_idx}, scale {k}x: slot proportion difference {slot_diff} exceeds threshold (base={base_slot_prop}, scaled={scaled_slot_prop})"
                        );
                    }
                }
            }
        }
    }
}
