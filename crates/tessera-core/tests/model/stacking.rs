// SPDX-License-Identifier: GPL-3.0-or-later
//! Fullscreen, stacking and window order.

mod native_fullscreen {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, Placement, WindowId};
    use tessera_core::model::{OutputId, Session};
    use tessera_core::observed::Observed;

    use crate::model::windows::window;

    fn scene(count: u64) -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1200, 800).unwrap());
        state
            .windows
            .extend((1..=count).map(|id| (WindowId::new(id), window(id))));
        state
    }

    fn placements(state: &Session) -> Vec<Placement> {
        state.placements_for_output(OutputId::new(0)).unwrap()
    }

    #[test]
    fn fullscreen_window_is_excluded_from_tiling() {
        let mut state = scene(1);
        let window = state.window_mut(WindowId::new(1)).unwrap();
        assert!(window.placement().is_tiled());
        window.observed.fullscreen = Observed::Known(true);
        assert!(!window.placement().is_tiled());
        assert!(state.tiled_window_ids(OutputId::new(0)).is_empty());
        assert!(placements(&state).is_empty());
    }

    #[test]
    fn siblings_tile_as_if_fullscreen_window_were_absent() {
        for excluded in 1..=4 {
            let mut state = scene(4);
            state
                .window_mut(WindowId::new(excluded))
                .unwrap()
                .observed
                .fullscreen = Observed::Known(true);
            let mut without_window = state.clone();
            without_window.windows.remove(&WindowId::new(excluded));

            let actual = placements(&state);
            assert!(!actual.iter().any(|p| p.window == WindowId::new(excluded)));
            assert_eq!(actual, placements(&without_window));
            assert_eq!(actual.len(), 3);
        }
    }

    #[test]
    fn leaving_fullscreen_restores_tiling_participation() {
        let mut state = scene(2);
        let original = placements(&state);
        state
            .window_mut(WindowId::new(1))
            .unwrap()
            .observed
            .fullscreen = Observed::Known(true);
        assert_eq!(
            placements(&state),
            vec![Placement {
                window: WindowId::new(2),
                frame: Rect::new(0, 0, 1200, 800).unwrap(),
            }]
        );

        let restored = state.window_mut(WindowId::new(1)).unwrap();
        restored.observed.fullscreen = Observed::Known(false);
        assert!(restored.placement().is_tiled());
        assert_eq!(
            state.tiled_window_ids(OutputId::new(0)),
            [WindowId::new(1), WindowId::new(2)]
        );
        assert_eq!(placements(&state), original);
    }

    #[test]
    fn fullscreen_toggle_preserves_multi_window_geometry_across_layouts() {
        for layout in [LayoutId::Tall, LayoutId::Wide, LayoutId::Column] {
            let mut state = scene(4);
            state.set_output_layout(OutputId::new(0), layout);
            let original = placements(&state);
            assert_eq!(original.len(), 4);

            state
                .window_mut(WindowId::new(2))
                .unwrap()
                .observed
                .fullscreen = Observed::Known(true);
            let mut without_window = state.clone();
            without_window.windows.remove(&WindowId::new(2));
            assert_eq!(placements(&state), placements(&without_window));
            assert_ne!(placements(&state), original);

            state
                .window_mut(WindowId::new(2))
                .unwrap()
                .observed
                .fullscreen = Observed::Known(false);
            assert_eq!(placements(&state), original);
        }
    }
}

mod native_stack_reorder {
    //! Contract tests for window stack reordering.

    use tessera_core::commands::{Command, Direction, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);

    fn state_with_windows() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, Rect::new(0, 0, 1600, 900).unwrap());
        state.windows = [window(1), window(2), window(3), window(4)]
            .into_iter()
            .map(|w| (w.id(), w))
            .collect();
        state
            .record_focus(Some(WindowId::new(1)))
            .expect("focus a known window");
        state
    }

    fn order(state: &Session) -> Vec<WindowId> {
        state.area_members(state.workspace, OUTPUT)
    }

    #[test]
    fn swap_main_exchanges_focused_window_slot_with_master_slot() {
        let mut state = state_with_windows();
        let focused = WindowId::new(3);
        state
            .record_focus(Some(focused))
            .expect("focus a known window");

        apply_command(&mut state, Command::SwapMain).unwrap();

        assert_eq!(
            order(&state),
            [
                WindowId::new(3),
                WindowId::new(2),
                WindowId::new(1),
                WindowId::new(4)
            ]
        );
        assert_eq!(state.active_window(), Some(focused));
    }

    #[test]
    fn swap_next_and_previous_shift_focused_window_cyclically() {
        let mut state = state_with_windows();
        let focused = WindowId::new(1);

        apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(2),
                WindowId::new(1),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );
        apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );

        apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(4),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(1)
            ]
        );
        apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );
        assert_eq!(state.active_window(), Some(focused));
    }

    #[test]
    fn stack_rotations_reorder_secondary_windows_forward_and_backward() {
        let mut state = state_with_windows();
        let focused = WindowId::new(3);
        state
            .record_focus(Some(focused))
            .expect("focus a known window");

        apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(4),
                WindowId::new(3)
            ]
        );
        apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
        assert_eq!(
            order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );
    }

    #[test]
    fn reordering_preserves_window_identity_and_float_state() {
        let mut state = state_with_windows();
        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .model
            .floating_by_user = Some(true);
        state
            .window_mut(WindowId::new(4))
            .unwrap()
            .model
            .floating_by_user = Some(true);
        let initial: Vec<_> = state
            .windows
            .values()
            .map(|snapshot| (snapshot.id(), snapshot.is_floating()))
            .collect();

        apply_command(&mut state, Command::SwapMain).unwrap();
        apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();

        let mut actual: Vec<_> = state
            .windows
            .values()
            .map(|snapshot| (snapshot.id(), snapshot.is_floating()))
            .collect();
        let mut expected = initial;
        actual.sort_unstable_by_key(|(id, _)| *id);
        expected.sort_unstable_by_key(|(id, _)| *id);
        assert_eq!(actual, expected);
    }
}

mod native_order_stability {
    use tessera_core::commands::{Command, Direction, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);
    const WINDOW_IDS: [u64; 4] = [40, 10, 30, 20];

    fn state_with_windows() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, Rect::new(0, 0, 1600, 900).unwrap());
        state.set_output_layout(OutputId::new(0), LayoutId::Grid);
        state.windows = WINDOW_IDS
            .into_iter()
            .map(|id| (WindowId::new(id), window(id)))
            .collect();
        state
            .areas
            .entry((state.workspace, OUTPUT))
            .or_default()
            .rank = WINDOW_IDS.into_iter().map(WindowId::new).collect();
        state
            .record_focus(Some(WindowId::new(WINDOW_IDS[0])))
            .expect("focus a known window");
        state
    }

    fn stack_order(state: &Session) -> Vec<WindowId> {
        state.area_members(state.workspace, OUTPUT)
    }

    fn placement_order(state: &Session) -> Vec<WindowId> {
        state
            .placements_for_output(OUTPUT)
            .unwrap()
            .into_iter()
            .map(|placement| placement.window)
            .collect()
    }

    #[test]
    fn re_layouts_preserve_window_insertion_order_without_reordering() {
        let mut state = state_with_windows();
        let expected = stack_order(&state);
        assert_eq!(placement_order(&state), expected);

        for layout in [
            LayoutId::Tall,
            LayoutId::Grid,
            LayoutId::TwoPane,
            LayoutId::Wide,
        ] {
            state.set_output_layout(OutputId::new(0), layout);
            assert_eq!(stack_order(&state), expected);
            assert_eq!(placement_order(&state), expected);
        }
    }

    #[test]
    fn updating_window_metadata_does_not_change_its_layout_index() {
        let mut state = state_with_windows();
        let expected = placement_order(&state);
        let updated_window = WindowId::new(WINDOW_IDS[2]);

        let snapshot = state.window_mut(updated_window).unwrap();
        snapshot.observed.identity.instance = "renamed-app".into();
        snapshot.observed.identity.class = "RenamedClass".into();

        assert_eq!(placement_order(&state), expected);
        assert_eq!(stack_order(&state), WINDOW_IDS.map(WindowId::new));
    }

    #[test]
    fn focus_changes_preserve_stack_order_unless_reordering_is_commanded() {
        let mut state = state_with_windows();
        let expected = stack_order(&state);

        apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
        apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
        state
            .record_focus(Some(WindowId::new(WINDOW_IDS[2])))
            .unwrap();
        assert_eq!(stack_order(&state), expected);
        assert_eq!(placement_order(&state), expected);

        apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
        assert_ne!(stack_order(&state), expected);
    }
}

mod native_window_order_inversion {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, compute_layout};

    use crate::model::rects::rect;

    fn options(margins: Insets) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.6,
            margins,
        }
    }

    fn placements(ids: &[u64], margins: Insets) -> Vec<tessera_core::layout::Placement> {
        compute_layout(
            LayoutId::Tall,
            rect(-40, 15, 301, 204),
            &crate::model::geometry::tiles_of(ids),
            &options(margins),
        )
        .expect("Tall layout must fit the test area")
    }

    #[test]
    fn reversing_input_exchanges_master_and_bottom_stack_windows() {
        let forward = placements(&[1, 2, 3, 4], Insets::default());
        let reversed = placements(&[4, 3, 2, 1], Insets::default());

        assert_eq!(forward[0].window, WindowId::new(1));
        assert_eq!(forward[3].window, WindowId::new(4));
        assert_eq!(forward[0].frame, reversed[0].frame);
        assert_eq!(forward[3].frame, reversed[3].frame);
        assert_eq!(reversed[0].window, forward[3].window);
        assert_eq!(reversed[3].window, forward[0].window);
    }

    #[test]
    fn reversing_input_reverses_intermediate_stack_window_placements() {
        let forward = placements(&[1, 2, 3, 4], Insets::default());
        let reversed = placements(&[4, 3, 2, 1], Insets::default());

        assert_eq!(reversed[1].frame, forward[1].frame);
        assert_eq!(reversed[1].window, forward[2].window);
        assert_eq!(reversed[2].frame, forward[2].frame);
        assert_eq!(reversed[2].window, forward[1].window);
    }

    #[test]
    fn reversing_input_preserves_slot_geometry_and_margins() {
        let margins = Insets {
            top: 7,
            right: 11,
            bottom: 13,
            left: 17,
        };
        let forward = placements(&[1, 2, 3, 4], margins);
        let reversed = placements(&[4, 3, 2, 1], margins);

        assert_eq!(
            forward
                .iter()
                .map(|placement| placement.frame)
                .collect::<Vec<_>>(),
            reversed
                .iter()
                .map(|placement| placement.frame)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            forward
                .iter()
                .map(|placement| placement.window)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4].map(WindowId::new)
        );
        assert_eq!(
            reversed
                .iter()
                .map(|placement| placement.window)
                .collect::<Vec<_>>(),
            [4, 3, 2, 1].map(WindowId::new)
        );
    }

    #[test]
    fn reversing_two_windows_swaps_ids_but_keeps_master_and_stack_frames() {
        let forward = placements(&[1, 2], Insets::default());
        let reversed = placements(&[2, 1], Insets::default());

        assert_eq!(forward[0].frame, reversed[0].frame);
        assert_eq!(forward[1].frame, reversed[1].frame);
        assert_eq!(forward[0].window, reversed[1].window);
        assert_eq!(forward[1].window, reversed[0].window);
    }
}
