// SPDX-License-Identifier: GPL-3.0-or-later
//! Window limit and overflow.

mod native_window_limit {
    use tessera_core::Command;
    use tessera_core::commands::{Effect, apply_command};

    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
    use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
    use tessera_core::window_limit::{
        window_limit_range, windows_to_minimize, windows_to_minimize_for_output,
    };

    fn ids(values: &[u64]) -> Vec<WindowId> {
        values.iter().copied().map(WindowId::new).collect()
    }

    fn raw(values: &[WindowId]) -> Vec<u64> {
        values.iter().map(|id| id.raw()).collect()
    }

    use crate::model::rects::rect;
    use crate::model::windows::{window, window_on};

    fn create_state(
        window_max_count: usize,
        window_count: usize,
        layout: LayoutId,
        main_pane_count: usize,
        new_windows_to_main: bool,
    ) -> Session {
        let output0 = OutputId::new(0);
        let ws0 = WorkspaceId::new(0);
        let mut state = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = window_max_count);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = new_windows_to_main);
            fixture
                .update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
            fixture
        };
        state.set_work_area(output0, rect(0, 0, 1920, 1080));
        state.set_output_layout(output0, layout);
        state.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=window_count as u64 {
            let w = window(id);
            state.windows.insert(w.id(), w);
        }
        state
    }

    #[test]
    fn none_limit_allows_unbounded_window_tiling() {
        let output0 = OutputId::new(0);
        let state = create_state(0, 10, LayoutId::Tall, 1, false);

        // `window_max_count == 0` means unlimited.
        assert_eq!(state.policy.window_max_count, 0);

        // Pure calculation returns empty range and empty minimize list
        let window_ids = ids(&(1..=10).collect::<Vec<_>>());
        assert_eq!(window_limit_range(10, 0, true, 1, false), 0..0);
        assert_eq!(window_limit_range(10, 0, false, 1, true), 0..0);
        assert!(windows_to_minimize(&window_ids, 0, true, 1, false).is_empty());
        assert!(windows_to_minimize(&window_ids, 0, false, 1, true).is_empty());

        // Evaluated for output: overflow set is completely empty
        let to_minimize = windows_to_minimize_for_output(&state, output0);
        assert!(to_minimize.is_empty());

        // All managed windows are tiled without limitation
        let placements = state
            .placements_for_output(output0)
            .expect("placements succeed");
        assert_eq!(placements.len(), 10);
        let placed_ids: Vec<u64> = placements.iter().map(|p| p.window.raw()).collect();
        assert_eq!(placed_ids, (1..=10).collect::<Vec<_>>());
    }

    #[test]
    fn some_n_limit_restricts_managed_tiled_count_to_n() {
        let output0 = OutputId::new(0);

        // (A) Non-paned layout (Grid): limit restricts to N
        // With new_windows_to_main = true, oldest at back are minimized
        let state_grid_new_to_main = create_state(3, 6, LayoutId::Grid, 1, true);
        assert_eq!(state_grid_new_to_main.policy.window_max_count, 3);
        let minimized_grid_a = windows_to_minimize_for_output(&state_grid_new_to_main, output0);
        assert_eq!(raw(&minimized_grid_a), vec![4, 5, 6]);
        let placements_grid_a = state_grid_new_to_main
            .placements_for_output(output0)
            .unwrap();
        assert_eq!(placements_grid_a.len(), 3);
        assert_eq!(
            placements_grid_a
                .iter()
                .map(|p| p.window.raw())
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        // With new_windows_to_main = false, oldest at front are minimized
        let state_grid_new_to_back = create_state(3, 6, LayoutId::Grid, 1, false);
        assert_eq!(state_grid_new_to_back.policy.window_max_count, 3);
        let minimized_grid_b = windows_to_minimize_for_output(&state_grid_new_to_back, output0);
        assert_eq!(raw(&minimized_grid_b), vec![1, 2, 3]);
        let placements_grid_b = state_grid_new_to_back
            .placements_for_output(output0)
            .unwrap();
        assert_eq!(placements_grid_b.len(), 3);
        assert_eq!(
            placements_grid_b
                .iter()
                .map(|p| p.window.raw())
                .collect::<Vec<_>>(),
            vec![4, 5, 6]
        );

        // (B) Paned layout (Tall): limit restricts to N while protecting main panes
        // limit (4) > main_pane_count (2)
        let state_tall_protect = create_state(4, 6, LayoutId::Tall, 2, false);
        assert_eq!(state_tall_protect.policy.window_max_count, 4);
        let minimized_tall_b = windows_to_minimize_for_output(&state_tall_protect, output0);
        // Main panes (1, 2) pinned; oldest secondary panes (3, 4) minimized
        assert_eq!(raw(&minimized_tall_b), vec![3, 4]);
        let placements_tall_b = state_tall_protect.placements_for_output(output0).unwrap();
        assert_eq!(placements_tall_b.len(), 4);
        assert_eq!(
            placements_tall_b
                .iter()
                .map(|p| p.window.raw())
                .collect::<Vec<_>>(),
            vec![1, 2, 5, 6]
        );

        // limit (2) <= main_pane_count (2): main panes pinned, all secondary minimized
        let state_tall_main_pinned = create_state(2, 6, LayoutId::Tall, 2, false);
        let minimized_pinned = windows_to_minimize_for_output(&state_tall_main_pinned, output0);
        assert_eq!(raw(&minimized_pinned), vec![3, 4, 5, 6]);
        let placements_pinned = state_tall_main_pinned
            .placements_for_output(output0)
            .unwrap();
        assert_eq!(placements_pinned.len(), 2);
        assert_eq!(
            placements_pinned
                .iter()
                .map(|p| p.window.raw())
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn runtime_window_limit_updates_reevaluate_active_and_overflow_sets_immediately() {
        let output0 = OutputId::new(0);
        let mut state = create_state(0, 5, LayoutId::Tall, 1, false);

        // Initial state: unlimited
        assert_eq!(state.policy.window_max_count, 0);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 5);

        state.update_policy(|policy| policy.window_max_count = 3);
        // Immediately re-evaluates: 2 windows in overflow, 3 active
        assert_eq!(
            raw(&windows_to_minimize_for_output(&state, output0)),
            vec![2, 3]
        );
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 3);

        let effects = apply_command(&mut state, Command::DecreaseWindowMaxCount)
            .expect("decrease command succeeds")
            .effects;
        assert_eq!(state.policy.window_max_count, 2);
        // Verify MinimizeWindow effects emitted for surplus windows
        let minimized_effects: Vec<u64> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        assert_eq!(minimized_effects, vec![2, 3, 4]);
        // State immediately reflects 3 overflow, 2 placed
        assert_eq!(
            raw(&windows_to_minimize_for_output(&state, output0)),
            vec![2, 3, 4]
        );
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 2);

        let effects = apply_command(&mut state, Command::IncreaseWindowMaxCount)
            .expect("increase command succeeds")
            .effects;
        assert_eq!(state.policy.window_max_count, 3);
        let minimized_effects: Vec<u64> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        assert_eq!(minimized_effects, vec![2, 3]);
        assert_eq!(
            raw(&windows_to_minimize_for_output(&state, output0)),
            vec![2, 3]
        );
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 3);

        apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap(); // 4
        apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap(); // 5
        assert_eq!(state.policy.window_max_count, 5);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 5);

        state.update_policy(|policy| policy.window_max_count = 0);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 5);
    }

    #[test]
    fn boundary_conditions_limit_zero_and_one_behave_deterministically() {
        let window_ids = ids(&[1, 2, 3, 4, 5]);

        // Boundary 1: limit = 0 is always unbounded
        for count in [0, 1, 2, 5] {
            for paned in [true, false] {
                for new_to_main in [true, false] {
                    assert_eq!(window_limit_range(count, 0, paned, 1, new_to_main), 0..0);
                    assert!(
                        windows_to_minimize(&window_ids[..count], 0, paned, 1, new_to_main)
                            .is_empty()
                    );
                }
            }
        }

        // Boundary 2: limit = 1 with 0 or 1 window -> 0 overflow
        for paned in [true, false] {
            for new_to_main in [true, false] {
                assert_eq!(window_limit_range(0, 1, paned, 1, new_to_main), 0..0);
                assert!(window_limit_range(1, 1, paned, 1, new_to_main).is_empty());
                assert!(windows_to_minimize(&window_ids[..0], 1, paned, 1, new_to_main).is_empty());
                assert!(windows_to_minimize(&window_ids[..1], 1, paned, 1, new_to_main).is_empty());
            }
        }

        // Boundary 3: limit = 1 with 2 windows -> exactly 1 window in overflow
        // Non-paned, new_windows_to_main = true: oldest at back (index 1) minimized
        assert_eq!(window_limit_range(2, 1, false, 1, true), 1..2);
        assert_eq!(
            raw(&windows_to_minimize(&window_ids[..2], 1, false, 1, true)),
            vec![2]
        );
        // Non-paned, new_windows_to_main = false: oldest at front (index 0) minimized
        assert_eq!(window_limit_range(2, 1, false, 1, false), 0..1);
        assert_eq!(
            raw(&windows_to_minimize(&window_ids[..2], 1, false, 1, false)),
            vec![1]
        );
        // Paned with main_pane_count = 1: index 0 pinned, index 1 minimized
        assert_eq!(window_limit_range(2, 1, true, 1, false), 1..2);
        assert_eq!(
            raw(&windows_to_minimize(&window_ids[..2], 1, true, 1, false)),
            vec![2]
        );

        // Boundary 4: limit = 1 with 5 windows in paned layout (main = 1) -> indices 1..5 minimized
        assert_eq!(window_limit_range(5, 1, true, 1, false), 1..5);
        assert_eq!(
            raw(&windows_to_minimize(&window_ids[..5], 1, true, 1, false)),
            vec![2, 3, 4, 5]
        );

        // Boundary 5: limit > window_count (e.g., limit = 5, count = 2) -> 0 overflow
        assert_eq!(window_limit_range(2, 5, true, 1, false), 0..0);
        assert_eq!(window_limit_range(2, 5, false, 1, true), 0..0);
        assert!(windows_to_minimize(&window_ids[..2], 5, true, 1, false).is_empty());
    }

    #[test]
    fn unpaned_layouts_select_from_the_back_or_front_by_insertion_order() {
        let windows = ids(&[1, 2, 3, 4, 5]);
        let layout = false;
        assert_eq!(
            raw(&windows_to_minimize(&windows, 3, layout, 2, false)),
            [1, 2]
        );
        assert_eq!(
            raw(&windows_to_minimize(&windows, 3, layout, 2, true)),
            [4, 5]
        );
    }

    #[test]
    fn paned_keeps_main_windows_when_limit_fits_main_count() {
        let windows = ids(&[1, 2, 3, 4]);
        // With shouldInsertAtFront = true:
        //  returns mainPaneCount..< windowCount
        assert_eq!(
            raw(&windows_to_minimize(&windows, 2, true, 2, true)),
            [3, 4]
        );

        // With shouldInsertAtFront = false:
        //  returns mainPaneCount..< windowCount (pinned main panes)
        assert_eq!(
            raw(&windows_to_minimize(&windows, 2, true, 2, false)),
            [3, 4]
        );

        // With main_pane_count = 3 (windowLimit 2 <= mainPaneCount 3):
        // returns 3..< 4, so only window 4 is minimized.
        assert_eq!(raw(&windows_to_minimize(&windows, 2, true, 3, false)), [4]);

        // When window count is below main_pane_count, nothing is minimized:
        // guard windowCount >= mainPaneCount else { return 0..< 0 }
        let two_windows = ids(&[1, 2]);
        assert!(windows_to_minimize(&two_windows, 2, true, 3, false).is_empty());
    }

    #[test]
    fn paned_minimizes_oldest_non_main_when_new_windows_are_not_inserted_at_front() {
        let windows = ids(&[1, 2, 3, 4, 5, 6]);
        assert_eq!(
            raw(&windows_to_minimize(&windows, 4, true, 2, false)),
            [3, 4]
        );
        assert_eq!(
            raw(&windows_to_minimize(&windows, 4, true, 2, true)),
            [5, 6]
        );
    }

    #[test]
    fn caller_supplied_output_workspace_order_is_preserved() {
        // The caller supplies the active output/workspace window sequence; unrelated windows never enter it.
        let output_workspace = ids(&[12, 14, 18]);
        assert_eq!(
            raw(&windows_to_minimize(&output_workspace, 2, true, 1, false)),
            [14]
        );
    }

    #[test]
    fn app_state_windows_to_minimize_for_output_respects_workspaces_and_outputs() {
        let output0 = OutputId::new(0);
        let output1 = OutputId::new(1);
        let ws0 = WorkspaceId::new(0);
        let ws1 = WorkspaceId::new(1);

        let mut state = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = 2);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = true);
            fixture
        };

        state.set_work_area(output0, rect(0, 0, 1920, 1080));
        state.set_work_area(output1, rect(1920, 0, 1920, 1080));

        state.set_output_layout(output0, LayoutId::Tall);
        state.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count: 1,
                ..LayoutOptions::default()
            },
        );

        // 4 windows on output0 workspace 0
        for id in 1..=4 {
            let w = window(id);
            state.windows.insert(w.id(), w);
        }

        // Windows on other output or workspace
        let w5 = window_on(5, output1, ws0);
        state.windows.insert(w5.id(), w5); // output 1
        let w6 = window_on(6, output0, ws1);
        state.windows.insert(w6.id(), w6); // workspace 1

        let to_minimize = windows_to_minimize_for_output(&state, output0);
        // Limit is 2, new_windows_to_main is true, so window_max_count..window_count -> indices 2..4 -> [3, 4]
        assert_eq!(raw(&to_minimize), [3, 4]);

        // For output 1, only 1 window exists <= limit 2, so none minimized
        assert!(windows_to_minimize_for_output(&state, output1).is_empty());

        // If tiling_enabled is false, none minimized
        state.update_policy(|policy| policy.tiling_enabled = false);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());

        // If window_max_count is 0, none minimized
        state.update_policy(|policy| policy.tiling_enabled = true);
        state.update_policy(|policy| policy.window_max_count = 0);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());
    }

    #[test]
    fn app_state_floating_layout_includes_floating_windows() {
        let output0 = OutputId::new(0);
        let mut state = {
            let mut fixture = Session::default();
            fixture.workspace = WorkspaceId::new(0);
            fixture.update_policy(|policy| policy.window_max_count = 2);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = false);
            fixture
        };

        state.set_work_area(output0, rect(0, 0, 1920, 1080));
        state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
        state.set_output_layout(output0, LayoutId::Floating);

        // In floating layout, floating windows are included:
        for id in 1..=3 {
            let mut w = window(id);
            w.model.set_user_float(true);
            state.windows.insert(w.id(), w);
        }

        // new_windows_to_main = false: 0..(3 - 2) -> index 0 -> [1]
        let to_minimize = windows_to_minimize_for_output(&state, output0);
        assert_eq!(raw(&to_minimize), [1]);

        // But in Tall layout, floating windows are ignored:
        state.set_output_layout(output0, LayoutId::Tall);
        assert!(windows_to_minimize_for_output(&state, output0).is_empty());
    }

    #[test]
    fn window_limit_skips_an_undetermined_window_in_every_layout() {
        use tessera_core::observed::{Observed, Unobserved};
        let output0 = OutputId::new(0);
        for layout in [LayoutId::Floating, LayoutId::Tall] {
            let mut state = create_state(2, 2, layout, 1, false);
            let mut unread = window(3);
            unread.observed.fullscreen = Observed::Unknown(Unobserved::Unread);
            state.windows.insert(unread.id(), unread);
            assert!(
                windows_to_minimize_for_output(&state, output0).is_empty(),
                "{layout:?}"
            );
        }
    }

    #[test]
    fn effect_minimize_window_emitted_for_surplus_windows_and_placements_exclude_them() {
        let output0 = OutputId::new(0);
        let ws0 = WorkspaceId::new(0);

        // Case A: new_windows_to_main = true
        let mut state_a = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = 3);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = true);
            fixture
        };
        state_a.set_work_area(output0, rect(0, 0, 1920, 1080));
        state_a.set_output_layout(output0, LayoutId::Tall);
        state_a.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count: 1,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=5 {
            let w = window(id);
            state_a.windows.insert(w.id(), w);
        }

        let effects_a = apply_command(&mut state_a, Command::SelectLayout(LayoutId::Tall))
            .unwrap()
            .effects;
        let minimized_a: Vec<u64> = effects_a
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        // With new_windows_to_main = true, oldest at back (indices 3..5 -> IDs 4, 5) are minimized
        assert_eq!(minimized_a, vec![4, 5]);

        // ApplyFrames placements must contain exactly the 3 retained windows: 1, 2, 3
        let placements_a = state_a.placements_for_output(output0).unwrap();
        let placed_ids_a: Vec<u64> = placements_a.iter().map(|p| p.window.raw()).collect();
        assert_eq!(placed_ids_a, vec![1, 2, 3]);

        // Case B: new_windows_to_main = false
        let mut state_b = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = 3);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = false);
            fixture
        };
        state_b.set_work_area(output0, rect(0, 0, 1920, 1080));
        state_b.set_output_layout(output0, LayoutId::Tall);
        state_b.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count: 1,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=5 {
            let w = window(id);
            state_b.windows.insert(w.id(), w);
        }

        let effects_b = apply_command(&mut state_b, Command::SelectLayout(LayoutId::Tall))
            .unwrap()
            .effects;
        let minimized_b: Vec<u64> = effects_b
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        // With new_windows_to_main = false, main pane (ID 1) is pinned, oldest secondary panes
        // (indices 1..3 -> IDs 2, 3) are minimized
        assert_eq!(minimized_b, vec![2, 3]);

        // ApplyFrames placements must contain exactly the 3 retained windows: 1, 4, 5
        let placements_b = state_b.placements_for_output(output0).unwrap();
        let placed_ids_b: Vec<u64> = placements_b.iter().map(|p| p.window.raw()).collect();
        assert_eq!(placed_ids_b, vec![1, 4, 5]);
    }

    #[test]
    fn add_window_exceeding_window_max_count_emits_minimize_window_effect() {
        let output0 = OutputId::new(0);
        let ws0 = WorkspaceId::new(0);

        let mut state = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = 3);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = true);
            fixture
        };
        state.set_work_area(output0, rect(0, 0, 1920, 1080));
        state.set_output_layout(output0, LayoutId::Tall);
        state.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count: 1,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=3 {
            let w = window(id);
            state.windows.insert(w.id(), w);
        }

        // Adding a 4th window exceeds the limit of 3
        let effects = apply_command(&mut state, Command::AddWindow(Box::new(window(4))))
            .unwrap()
            .effects;
        let minimized: Vec<u64> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        // Since new_windows_to_main is true, window 4 was inserted at the front (index 0).
        // The oldest at back (index 3, which is window 3) is minimized.
        assert_eq!(minimized, vec![3]);

        let placements = state.placements_for_output(output0).unwrap();
        assert_eq!(placements.len(), 3);
    }

    #[test]
    fn window_max_count_bounds_and_effects_integration() {
        let output0 = OutputId::new(0);
        let ws0 = WorkspaceId::new(0);

        let mut state = {
            let mut fixture = Session::default();
            fixture.workspace = ws0;
            fixture.update_policy(|policy| policy.window_max_count = 4);
            fixture.update_policy(|policy| policy.tiling_enabled = true);
            fixture.update_policy(|policy| policy.new_windows_to_main = true);
            fixture
        };
        state.set_work_area(output0, rect(0, 0, 1920, 1080));
        state.set_output_layout(output0, LayoutId::Tall);
        state.set_output_options(
            output0,
            LayoutOptions {
                main_pane_count: 1,
                ..LayoutOptions::default()
            },
        );
        for id in 1..=4 {
            let w = window(id);
            state.windows.insert(w.id(), w);
        }

        // At limit 4 with 4 windows, 0 minimized
        let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Tall))
            .unwrap()
            .effects;
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, Effect::MinimizeWindow { .. }))
        );
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 4);

        // Decrease max count to 3 -> window 4 is minimized
        let effects = apply_command(&mut state, Command::DecreaseWindowMaxCount)
            .unwrap()
            .effects;
        assert_eq!(state.policy.window_max_count, 3);
        let minimized: Vec<u64> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::MinimizeWindow { window } => Some(window.raw()),
                _ => None,
            })
            .collect();
        assert_eq!(minimized, vec![4]);
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 3);

        // Increase max count back to 4 -> 0 minimized
        let effects = apply_command(&mut state, Command::IncreaseWindowMaxCount)
            .unwrap()
            .effects;
        assert_eq!(state.policy.window_max_count, 4);
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, Effect::MinimizeWindow { .. }))
        );
        assert_eq!(state.placements_for_output(output0).unwrap().len(), 4);
    }
}

mod native_overflow {
    use tessera_core::commands::{Command, Effect, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;
    use tessera_core::window_limit::windows_to_minimize_for_output;

    fn snapshot(id: u64, floating: bool) -> Window {
        let mut w = Window::new(WindowId::new(id), OutputId::new(0), WorkspaceId::new(0));
        w.observed.identity.instance = format!("app-{id}").into();
        w.observed.identity.class = format!("App{id}").into();
        if floating {
            w.model.set_user_float(true);
        }
        w.observed.client = Rect::new(0, 0, 400, 300);
        w
    }

    fn state_with_limit(limit: usize) -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1600, 900).unwrap());
        state.update_policy(|policy| policy.window_max_count = limit);
        state
    }

    fn tiled_ids(state: &Session) -> Vec<u64> {
        state
            .placements_for_output(OutputId::new(0))
            .expect("layout fits test area")
            .into_iter()
            .map(|placement| placement.window.raw())
            .collect()
    }

    #[test]
    fn exceeding_max_tileable_windows_emits_configured_overflow_effect() {
        let mut state = state_with_limit(2);
        for id in 1..=3 {
            apply_command(
                &mut state,
                Command::AddWindow(Box::new(snapshot(id, false))),
            )
            .expect("window registration succeeds");
        }

        assert_eq!(
            windows_to_minimize_for_output(&state, OutputId::new(0)),
            [WindowId::new(2)]
        );
        assert_eq!(
            tiled_ids(&state),
            [1, 3],
            "surplus window must not occupy active tile"
        );
        let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Tall))
            .expect("selecting current layout succeeds")
            .effects;
        assert!(
            effects.contains(&Effect::MinimizeWindow {
                window: WindowId::new(2)
            }),
            "window-limit overflow must emit minimize strategy"
        );
    }

    #[test]
    fn floating_window_does_not_occupy_a_tile_under_the_limit() {
        let mut state = state_with_limit(1);
        apply_command(&mut state, Command::AddWindow(Box::new(snapshot(1, false))))
            .expect("first window registration succeeds");
        apply_command(&mut state, Command::AddWindow(Box::new(snapshot(2, true))))
            .expect("floating window registration succeeds");
        assert_eq!(tiled_ids(&state), [1]);
        assert!(state.window(WindowId::new(2)).unwrap().is_floating());
    }

    #[test]
    fn closing_active_window_restores_surplus_windows_in_stable_order() {
        let mut state = state_with_limit(2);
        for id in 1..=4 {
            apply_command(
                &mut state,
                Command::AddWindow(Box::new(snapshot(id, false))),
            )
            .expect("window registration succeeds");
        }
        assert_eq!(
            windows_to_minimize_for_output(&state, OutputId::new(0)),
            [WindowId::new(2), WindowId::new(3)]
        );
        assert_eq!(tiled_ids(&state), [1, 4]);

        apply_command(&mut state, Command::RemoveWindow(WindowId::new(3)))
            .expect("closing active window reflows remaining windows");
        assert_eq!(tiled_ids(&state), [1, 4]);

        apply_command(&mut state, Command::RemoveWindow(WindowId::new(4)))
            .expect("closing next active window reflows remaining windows");
        assert_eq!(tiled_ids(&state), [1, 2]);
    }
    #[test]
    fn zero_window_limit_is_unlimited_and_handles_empty_state() {
        let mut state = state_with_limit(0);
        assert!(windows_to_minimize_for_output(&state, OutputId::new(0)).is_empty());
        assert!(tiled_ids(&state).is_empty());

        for id in 1..=4 {
            apply_command(
                &mut state,
                Command::AddWindow(Box::new(snapshot(id, false))),
            )
            .expect("unlimited window registration succeeds");
        }
        assert!(windows_to_minimize_for_output(&state, OutputId::new(0)).is_empty());
        assert_eq!(tiled_ids(&state), [1, 2, 3, 4]);
    }
}
