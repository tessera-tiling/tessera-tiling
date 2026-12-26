// SPDX-License-Identifier: GPL-3.0-or-later
//! Column and maximized layouts: how windows split the work area.

mod native_column_layout {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options() -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 1.0 / 3.0,
            margins: Insets::default(),
        }
    }

    fn frames(area: Rect, count: u64) -> Vec<Rect> {
        compute_layout(LayoutId::ThreeColumnLeft, area, &tiles(count), &options())
            .expect("three-column layout should succeed")
            .into_iter()
            .map(|placement| placement.frame)
            .collect()
    }

    #[test]
    fn three_windows_split_work_area_into_equal_vertical_columns() {
        assert_eq!(
            frames(rect(13, -7, 900, 600), 3),
            [
                rect(13, -7, 300, 600),
                rect(313, -7, 300, 600),
                rect(613, -7, 300, 600),
            ]
        );
    }

    #[test]
    fn additional_windows_stack_vertically_inside_each_column() {
        assert_eq!(
            frames(rect(13, -7, 900, 600), 6),
            [
                rect(13, -7, 300, 600),
                rect(313, -7, 300, 200),
                rect(313, 193, 300, 200),
                rect(313, 393, 300, 200),
                rect(613, -7, 300, 300),
                rect(613, 293, 300, 300),
            ]
        );
    }

    #[test]
    fn column_width_remainder_pixels_go_to_leftmost_columns() {
        assert_eq!(
            frames(rect(-20, 5, 902, 600), 3),
            [
                rect(-20, 5, 301, 600),
                rect(281, 5, 301, 600),
                rect(582, 5, 300, 600),
            ]
        );
    }

    #[test]
    fn empty_and_single_window_inputs_are_handled_cleanly() {
        let area = rect(10, 20, 901, 701);
        assert!(frames(area, 0).is_empty());
        assert_eq!(frames(area, 1), [area]);
    }
}

mod native_full_layout {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{
        LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId, compute_layout,
        compute_layout_with_margins,
    };

    use crate::layout::geometry::tiles_of;
    use crate::layout::rects::rect;

    fn options(margins: Insets) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins,
        }
    }

    #[test]
    fn active_window_remains_on_top_by_occupying_last_stacking_slot() {
        let mut state = tessera_core::model::Session::default();
        let output = tessera_core::model::OutputId::new(0);
        state.set_work_area(output, rect(0, 0, 900, 600));
        state.set_output_layout(output, LayoutId::Maximized);
        state.windows = [41, 17, 23]
            .into_iter()
            .map(|id| {
                let mut w = tessera_core::observed::Window::new(
                    WindowId::new(id),
                    output,
                    tessera_core::model::WorkspaceId::new(0),
                );
                w.observed.client = tessera_core::geometry::Rect::new(0, 0, 100, 100);
                (w.id(), w)
            })
            .collect();
        state
            .areas
            .entry((tessera_core::model::WorkspaceId::new(0), output))
            .or_default()
            .rank = vec![WindowId::new(41), WindowId::new(17), WindowId::new(23)];
        state
            .record_focus(Some(WindowId::new(23)))
            .expect("focus a known window");

        let placements = state.placements_for_output(output).unwrap();
        assert_eq!(
            placements
                .iter()
                .map(|placement| placement.window)
                .collect::<Vec<_>>(),
            [WindowId::new(41), WindowId::new(17), WindowId::new(23)]
        );
        assert_eq!(
            placements.last().unwrap().window,
            state.active_window().unwrap()
        );
    }

    #[test]
    fn every_window_covers_identical_full_work_area_in_input_order() {
        let area = rect(-37, 19, 1379, 821);
        let windows = tiles_of(&[8, 3, 21, 5]);
        let actual = compute_layout(
            LayoutId::Maximized,
            area,
            &windows,
            &options(Insets::default()),
        )
        .unwrap();

        assert_eq!(actual.len(), windows.len());
        for (placement, window) in actual.iter().zip(&windows) {
            assert_eq!(placement.window, window.window);
            assert_eq!(placement.frame, area);
        }
    }

    #[test]
    fn outer_and_frame_margins_apply_equally_to_every_stacked_window() {
        let area = rect(10, 20, 300, 200);
        let windows = tiles_of(&[11, 22, 33]);
        let outer = Insets {
            top: 11,
            right: 13,
            bottom: 17,
            left: 19,
        };
        let actual = compute_layout_with_margins(LayoutRequest {
            frame_margins: WindowFrameMargins {
                enabled: true,
                smart: false,
                size: 9,
            },
            global_visible_window_count: windows.len(),
            ..LayoutRequest::new(LayoutId::Maximized, area, &windows, &options(outer))
        })
        .unwrap();

        assert_eq!(actual.len(), windows.len());
        let expected = rect(38, 40, 250, 154);
        for (placement, window) in actual.iter().zip(&windows) {
            assert_eq!(placement.window, window.window);
            assert_eq!(placement.frame, expected);
        }
    }

    #[test]
    fn zero_windows_produce_no_maximized_placements() {
        let actual = compute_layout(
            LayoutId::Maximized,
            rect(0, 0, 800, 600),
            &[],
            &options(Insets::default()),
        )
        .unwrap();

        assert!(actual.is_empty());
    }
}

/// A pointer drag of a border of `column` (three windows: one main ratio, one
/// weight per window) must not move the grabbed border against the pointer.
mod grabbed_border {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    use crate::layout::rects::{RectEdges, rect};
    use crate::layout::windows::window;

    /// The edge the user grabbed lands where the pointer left it, within what the
    /// layout can give.
    const SLACK: i32 = 4;

    /// Three columns as `column` places them with ratio 0.5 and no margins:
    /// 1000 | 500 | 500.
    fn three_columns() -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), rect(0, 0, 2000, 800));
        state.set_output_layout(OutputId::new(0), LayoutId::Column);
        let slot = state.layout_slot(None);
        {
            let mut options = state
                .layouts()
                .get(&slot)
                .cloned()
                .unwrap_or_default()
                .options;
            options.main_pane_ratio = 0.5;
            tessera_core::commands::apply_command(
                &mut state,
                tessera_core::commands::Command::RestoreSlotOptions {
                    workspace: slot.workspace,
                    output: slot.output,
                    options,
                },
            )
            .unwrap();
        }
        for id in 1..=3 {
            apply_command(&mut state, Command::AddWindow(Box::new(window(id)))).unwrap();
        }
        state
    }

    fn frames(state: &Session) -> Vec<Rect> {
        state
            .placements_for_output(OutputId::new(0))
            .expect("column layout should succeed")
            .iter()
            .map(|placement| placement.frame)
            .collect()
    }

    #[test]
    fn dragging_the_right_border_of_the_middle_column_outwards_moves_it_outwards() {
        let mut state = three_columns();
        assert_eq!(
            frames(&state),
            [
                rect(0, 0, 1000, 800),
                rect(1000, 0, 500, 800),
                rect(1500, 0, 500, 800),
            ]
        );

        // The border between the middle and the last column, 80px to the right.
        assert!(
            state.resize_line_weights(WindowId::new(2), rect(1000, 0, 580, 800)),
            "the drag must move a weight"
        );

        let frames = frames(&state);
        assert!(
            (frames[1].right() - 1580).abs() <= SLACK,
            "the grabbed border follows the pointer to 1580: {frames:?}"
        );
    }
}
