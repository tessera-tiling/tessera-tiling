// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus tracking: active window, clean initialisation, empty lists, monocle focus.

mod native_active_window_tracking {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);

    fn state_with_windows(ids: &[u64]) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, Rect::new(0, 0, 1200, 800).unwrap());
        state.windows = ids
            .iter()
            .copied()
            .map(|id| (WindowId::new(id), window(id)))
            .collect();
        state
            .areas
            .entry((state.workspace, OUTPUT))
            .or_default()
            .rank = ids.iter().copied().map(WindowId::new).collect();
        state
            .record_focus(ids.first().copied().map(WindowId::new))
            .expect("focus a known window");
        state
    }

    #[test]
    fn setting_focus_updates_active_window_in_model_state() {
        let mut state = state_with_windows(&[1, 2]);

        apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(2))))
            .expect("focusing registered window succeeds");

        assert_eq!(state.active_window(), Some(WindowId::new(2)));
    }

    #[test]
    fn switching_layout_preserves_active_window_identifier() {
        let mut state = state_with_windows(&[1, 2]);
        state
            .record_focus(Some(WindowId::new(2)))
            .expect("focus a known window");

        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide))
            .expect("layout selection succeeds");

        assert_eq!(state.active_window(), Some(WindowId::new(2)));
    }

    #[test]
    fn adding_window_with_new_windows_to_main_keeps_active_window_unchanged() {
        let mut state = state_with_windows(&[1]);
        state.update_policy(|policy| policy.new_windows_to_main = true);

        apply_command(&mut state, Command::AddWindow(Box::new(window(2))))
            .expect("adding window succeeds");

        assert_eq!(
            state.area_members(state.workspace, OUTPUT).first().copied(),
            Some(WindowId::new(2))
        );
        assert_eq!(state.active_window(), Some(WindowId::new(1)));
    }

    #[test]
    fn removing_non_active_window_preserves_active_window_identifier() {
        let mut state = state_with_windows(&[1, 2]);
        state
            .record_focus(Some(WindowId::new(2)))
            .expect("focus a known window");

        apply_command(&mut state, Command::RemoveWindow(WindowId::new(1)))
            .expect("removing non-active window succeeds");

        assert_eq!(state.active_window(), Some(WindowId::new(2)));
    }
}

mod native_clean_init {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    #[test]
    fn clearing_workspace_removes_tracked_windows_and_focus() {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1280, 800).unwrap());
        state
            .windows
            .extend([(WindowId::new(1), window(1)), (WindowId::new(2), window(2))]);
        state.record_focus(Some(WindowId::new(1))).unwrap();

        apply_command(&mut state, Command::RemoveWindow(WindowId::new(1))).unwrap();
        apply_command(&mut state, Command::RemoveWindow(WindowId::new(2))).unwrap();

        assert!(state.windows.is_empty());
        assert_eq!(state.active_window(), None);
        assert!(
            state
                .areas
                .values()
                .all(|area| area.focus_history.current.is_none()
                    && area.focus_history.previous.is_none())
        );
    }
}

mod native_empty_snapshot_list {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::{Command, Direction, Effect};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session};

    const AREA: Rect = Rect::new(0, 0, 1200, 800).unwrap();
    const OUTPUT: OutputId = OutputId::new(0);

    use crate::model::windows::window;

    #[test]
    fn empty_model_has_no_focused_window() {
        let state = Session::default();

        assert_eq!(state.active_window(), None);
    }

    #[test]
    fn focus_operations_on_empty_model_are_safe_noops() {
        let mut state = Session::default();

        for direction in [
            Direction::Clockwise,
            Direction::CounterClockwise,
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ] {
            assert_eq!(
                apply_command(&mut state, Command::Focus(direction)).expect("empty focus is safe"),
                Vec::<Effect>::new()
            );
        }
        assert!(apply_command(&mut state, Command::FocusMain).is_err());
        assert_eq!(
            apply_command(&mut state, Command::SetActiveWindow(None))
                .expect("clearing focus on empty model is safe"),
            Vec::<Effect>::new()
        );
        assert_eq!(state.active_window(), None);
    }

    #[test]
    fn adding_window_preserves_model_and_updates_snapshot_list() {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, AREA);
        let snapshot = window(1);

        apply_command(&mut state, Command::AddWindow(Box::new(snapshot.clone())))
            .expect("window is added");

        assert_eq!(
            state.windows,
            std::collections::BTreeMap::from([(snapshot.id(), snapshot)])
        );
        assert_eq!(state.window(WindowId::new(1)), Some(&window(1)));
        assert_eq!(state.active_window(), None);
    }
}

mod native_focus {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::{Command, Direction, Effect};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);

    fn state_with_windows(count: u64) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, Rect::new(0, 0, 1200, 900).unwrap());
        state.windows = (1..=count)
            .map(|id| (WindowId::new(id), window(id)))
            .collect();
        state
            .record_focus((count > 0).then(|| WindowId::new(1)))
            .expect("focus a known window");
        state
    }

    #[test]
    fn sequential_focus_moves_forward_and_backward_with_wraparound() {
        let mut state = state_with_windows(3);
        for (direction, id) in [
            (Direction::Clockwise, 2),
            (Direction::Clockwise, 3),
            (Direction::Clockwise, 1),
            (Direction::CounterClockwise, 3),
            (Direction::CounterClockwise, 2),
        ] {
            let effects = apply_command(&mut state, Command::Focus(direction)).unwrap();
            assert_eq!(
                effects,
                vec![Effect::FocusWindow {
                    window: WindowId::new(id)
                }]
            );
            assert_eq!(state.active_window(), Some(WindowId::new(id)));
        }
    }

    #[test]
    fn directional_swaps_choose_closest_spatial_neighbor_in_each_direction() {
        // Grid of 9 windows fills three columns top to bottom; window 5 sits in the middle.
        for (direction, neighbor) in [
            (Direction::Up, 4),
            (Direction::Down, 6),
            (Direction::Left, 2),
            (Direction::Right, 8),
        ] {
            let neighbor = WindowId::new(neighbor);
            let mut state = state_with_windows(9);
            state.set_output_layout(OUTPUT, LayoutId::Grid);
            state
                .record_focus(Some(WindowId::new(5)))
                .expect("focus a known window");

            let before = state.placements_for_output(OUTPUT).unwrap();
            let frame_of =
                |id: WindowId| before.iter().find(|item| item.window == id).unwrap().frame;
            let (current, neighbor_frame) = (frame_of(WindowId::new(5)), frame_of(neighbor));
            let effects = apply_command(&mut state, Command::SwapFocused { direction }).unwrap();

            assert!(effects.iter().any(|effect| matches!(effect, Effect::ApplyFrames { placements, .. }
            if placements.iter().any(|item| item.window == WindowId::new(5) && item.frame == neighbor_frame))), "{direction:?}");
            assert!(
                effects.iter().any(
                    |effect| matches!(effect, Effect::ApplyFrames { placements, .. }
            if placements.iter().any(|item| item.window == neighbor && item.frame == current))
                ),
                "{direction:?}"
            );
        }
    }

    #[test]
    fn removing_focused_first_window_allows_focus_to_advance_to_nearest_sibling() {
        let mut state = state_with_windows(3);
        let removed = WindowId::new(1);

        apply_command(&mut state, Command::RemoveWindow(removed)).unwrap();
        assert_eq!(state.active_window(), None);
        assert!(state.window(removed).is_none());

        let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
        assert_eq!(
            effects,
            vec![Effect::FocusWindow {
                window: WindowId::new(2)
            }]
        );
        assert_eq!(state.active_window(), Some(WindowId::new(2)));
    }
}

mod native_monocle_focus {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::{Command, Direction, Effect};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);
    const WORK_AREA: Rect = Rect::new(0, 0, 1200, 900).unwrap();

    fn state_with_windows() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, WORK_AREA);
        state.set_output_layout(OUTPUT, LayoutId::Maximized);
        state.windows = (1..=4).map(|id| (WindowId::new(id), window(id))).collect();
        state
            .record_focus(Some(WindowId::new(1)))
            .expect("focus a known window");
        state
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
    fn counter_clockwise_focus_walks_the_stack_and_keeps_the_order() {
        let mut state = state_with_windows();

        for id in [4, 3, 2, 1, 4] {
            let effects =
                apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
            assert_eq!(
                effects,
                vec![Effect::FocusWindow {
                    window: WindowId::new(id)
                }]
            );
            assert_eq!(state.active_window(), Some(WindowId::new(id)));
            assert_eq!(placement_order(&state).last(), Some(&WindowId::new(4)));
        }
    }

    #[test]
    fn obscured_windows_keep_state_and_dimensions_while_behind_active_window() {
        let mut state = state_with_windows();
        let initial: Vec<_> = state
            .windows
            .values()
            .map(|snapshot| (snapshot.id(), snapshot.clone()))
            .collect();

        apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();

        assert_eq!(
            placement_order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );
        assert_eq!(
            state.windows,
            initial
                .into_iter()
                .collect::<std::collections::BTreeMap<_, _>>()
        );
        let placements = state.placements_for_output(OUTPUT).unwrap();
        assert!(
            placements
                .iter()
                .all(|placement| placement.frame == WORK_AREA)
        );
    }

    #[test]
    fn closing_the_focused_window_clears_the_focus() {
        let mut state = state_with_windows();
        apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
        assert_eq!(state.active_window(), Some(WindowId::new(4)));
        assert_eq!(
            placement_order(&state).last(),
            state.active_window().as_ref()
        );

        let effects = apply_command(&mut state, Command::RemoveWindow(WindowId::new(4))).unwrap();
        assert_eq!(state.active_window(), None);
        assert!(state.window(WindowId::new(4)).is_none());
        assert_eq!(
            placement_order(&state),
            [WindowId::new(1), WindowId::new(2), WindowId::new(3)]
        );
        assert!(effects.iter().any(|effect| matches!(effect, Effect::ApplyFrames { output, placements } if *output == OUTPUT && placements.iter().any(|placement| placement.window == WindowId::new(3) && placement.frame == WORK_AREA))));

        let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
        assert_eq!(
            effects,
            vec![Effect::FocusWindow {
                window: WindowId::new(1)
            }]
        );
        assert_eq!(state.active_window(), Some(WindowId::new(1)));
        assert_eq!(placement_order(&state).last(), Some(&WindowId::new(3)));
    }

    #[test]
    fn focus_navigation_wraps_both_directions_across_all_windows() {
        let mut state = state_with_windows();
        state
            .record_focus(Some(WindowId::new(4)))
            .expect("focus a known window");

        let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
        assert_eq!(
            effects,
            vec![Effect::FocusWindow {
                window: WindowId::new(1)
            }]
        );
        assert_eq!(state.active_window(), Some(WindowId::new(1)));

        let effects =
            apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
        assert_eq!(
            effects,
            vec![Effect::FocusWindow {
                window: WindowId::new(4)
            }]
        );
        assert_eq!(state.active_window(), Some(WindowId::new(4)));
        assert_eq!(
            placement_order(&state),
            [
                WindowId::new(1),
                WindowId::new(2),
                WindowId::new(3),
                WindowId::new(4)
            ]
        );
    }
}
