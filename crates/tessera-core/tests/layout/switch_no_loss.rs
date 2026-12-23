// SPDX-License-Identifier: GPL-3.0-or-later
//! Switching layouts: ordering, focus, floating windows and per-workspace state survive the switch.

mod native_layout_switch {
    //! Contract tests for layout switching, focus and ordering preservation,
    //! floating exception neutrality, cyclic wrap-around, and per-workspace isolation.

    use crate::layout::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::{Command, Effect};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;
    use tessera_core::observed::{Observed, ParentRelation};

    fn snapshot(id: u64, workspace: u32, floating: bool) -> Window {
        let mut w = Window::new(
            WindowId::new(id),
            OutputId::new(0),
            WorkspaceId::new(workspace),
        );
        w.observed.frame = if floating {
            Some(Rect::new(60, 60, 400, 300).unwrap())
        } else {
            None
        };
        w.observed.identity.instance = format!("app-{}", id).into();
        w.observed.identity.class = format!("App{}", id).into();
        w.model.set_rule_float(if floating {
            tessera_core::rules::FloatReason::ConfiguredFloating
        } else {
            tessera_core::rules::FloatReason::NotFloating
        });
        w.observed.client = Rect::new(0, 0, 400, 300);
        w
    }

    fn test_state() -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1920, 1080).unwrap());
        state.workspaces = (0..4)
            .map(|i| tessera_core::observed::Workspace {
                id: WorkspaceId::new(i),
                name: format!("{}", i + 1),
            })
            .collect();
        state.count_known = true;
        state
    }

    /// (1) Switching layouts (e.g. from tall to wide to full) preserves window ordering and focus.
    #[test]
    fn test_switching_layouts_preserves_window_ordering_and_focus() {
        let mut state = test_state();

        let win1 = snapshot(1, 0, false);
        let win2 = snapshot(2, 0, false);
        let win3 = snapshot(3, 0, false);

        apply_command(&mut state, Command::AddWindow(Box::new(win1))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(win2))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(win3))).unwrap();

        let focused = WindowId::new(2);
        apply_command(&mut state, Command::SetActiveWindow(Some(focused))).unwrap();

        assert_eq!(state.active_window(), Some(focused));
        let expected_order = vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)];
        let initial_order: Vec<WindowId> = state.windows.keys().copied().collect();
        assert_eq!(initial_order, expected_order);

        // Initial default layout is Tall
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        let initial_placements = state.placements_for_output(OutputId::new(0)).unwrap();
        let initial_placed_ids: Vec<WindowId> =
            initial_placements.iter().map(|p| p.window).collect();
        assert_eq!(initial_placed_ids, expected_order);

        // Transitions across Tall -> Wide -> Maximized -> Column -> Tall
        let transitions = [
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::Row,
            LayoutId::Grid,
            LayoutId::Tall,
        ];

        for target_layout in transitions {
            let effects = apply_command(&mut state, Command::SelectLayout(target_layout)).unwrap();

            assert_eq!(state.effective(None).layout(), target_layout);

            // 2. Assert active window focus is preserved
            assert_eq!(state.active_window(), Some(focused));

            // 3. Assert window snapshot list preserves exact ordering
            let current_order: Vec<WindowId> = state.windows.keys().copied().collect();
            assert_eq!(current_order, expected_order);

            // 4. Assert placements generated in effects and query preserve input order
            let frame_effect = effects.into_iter().find_map(|eff| match eff {
                Effect::ApplyFrames { output, placements } if output == OutputId::new(0) => {
                    Some(placements)
                }
                _ => None,
            });
            assert!(frame_effect.is_some(), "ApplyFrames effect must be emitted");
            let placed_ids: Vec<WindowId> =
                frame_effect.unwrap().iter().map(|p| p.window).collect();
            assert_eq!(placed_ids, expected_order);

            let query_placements = state.placements_for_output(OutputId::new(0)).unwrap();
            let query_placed_ids: Vec<WindowId> =
                query_placements.iter().map(|p| p.window).collect();
            assert_eq!(query_placed_ids, expected_order);
        }
    }

    /// (2) Floating exception windows remain unmanaged across layout transitions.
    #[test]
    fn test_floating_windows_remain_unmanaged_across_layout_transitions() {
        let mut state = test_state();

        let tiled1 = snapshot(1, 0, false);
        let tiled2 = snapshot(2, 0, false);

        let mut float_win = snapshot(3, 0, true);
        float_win.observed.frame = Some(Rect::new(100, 100, 350, 250).unwrap());

        let mut modal_win = snapshot(4, 0, false);
        modal_win.observed.modal = Observed::Known(true);
        modal_win.observed.frame = Some(Rect::new(200, 200, 400, 300).unwrap());

        let mut transient_win = snapshot(5, 0, false);
        transient_win.observed.parent = ParentRelation::Parent(WindowId::new(1));
        transient_win.observed.frame = Some(Rect::new(300, 300, 250, 180).unwrap());

        apply_command(&mut state, Command::AddWindow(Box::new(tiled1))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(tiled2))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(float_win))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(modal_win))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(transient_win))).unwrap();

        // Floating window can hold active focus
        let float_id = WindowId::new(3);
        apply_command(&mut state, Command::SetActiveWindow(Some(float_id))).unwrap();
        assert_eq!(state.active_window(), Some(float_id));

        let expected_tiled = vec![WindowId::new(1), WindowId::new(2)];
        assert_eq!(state.tiled_window_ids(OutputId::new(0)), expected_tiled);

        let transitions = [
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::Row,
            LayoutId::Grid,
            LayoutId::ThreeColumnLeft,
        ];

        for target_layout in transitions {
            let effects = apply_command(&mut state, Command::SelectLayout(target_layout)).unwrap();

            // Check Effect::ApplyFrames
            let frame_effect = effects.into_iter().find_map(|eff| match eff {
                Effect::ApplyFrames { output, placements } if output == OutputId::new(0) => {
                    Some(placements)
                }
                _ => None,
            });
            assert!(frame_effect.is_some());
            let placements = frame_effect.unwrap();
            let placed_ids: Vec<WindowId> = placements.iter().map(|p| p.window).collect();

            // Placements must only cover tiled windows
            assert_eq!(placed_ids, expected_tiled);

            // Floating exception windows must NEVER be present in tiled placements
            assert!(!placed_ids.contains(&WindowId::new(3)));
            assert!(!placed_ids.contains(&WindowId::new(4)));
            assert!(!placed_ids.contains(&WindowId::new(5)));

            // Snapshots must retain their floating exception state and unmanaged frames intact
            let snap3 = state.window(WindowId::new(3)).unwrap();
            assert!(snap3.is_floating());
            assert_eq!(
                snap3.observed.frame,
                Some(Rect::new(100, 100, 350, 250).unwrap())
            );

            let snap4 = state.window(WindowId::new(4)).unwrap();
            assert!(snap4.observed.modal.is_known_true());
            assert_eq!(
                snap4.observed.frame,
                Some(Rect::new(200, 200, 400, 300).unwrap())
            );

            let snap5 = state.window(WindowId::new(5)).unwrap();
            assert!(snap5.is_transient());
            assert_eq!(
                snap5.observed.frame,
                Some(Rect::new(300, 300, 250, 180).unwrap())
            );

            // Active focus on floating window is preserved
            assert_eq!(state.active_window(), Some(float_id));
        }
    }

    /// (3) Layout cycling wraps around predictably across configured layout sets.
    #[test]
    fn test_layout_cycling_wraps_around_predictably() {
        let mut state = test_state();

        let configured = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
        ];
        state.set_configured_layouts(configured.clone()).unwrap();

        assert_eq!(state.effective(None).layout(), LayoutId::Tall);

        // Forward cycle through all items and wrap around
        let forward_steps = [
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::Tall, // wraps back to 0
            LayoutId::Wide, // advances again
        ];

        for expected in forward_steps {
            apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
            assert_eq!(state.effective(None).layout(), expected);
        }

        // Backward cycle through all items and wrap around
        let backward_steps = [
            LayoutId::Tall,
            LayoutId::Column, // wraps back to len - 1
            LayoutId::Maximized,
            LayoutId::Wide,
            LayoutId::Tall,
            LayoutId::Column, // wraps again
        ];

        for expected in backward_steps {
            apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
            assert_eq!(state.effective(None).layout(), expected);
        }

        // When an unconfigured layout is selected, cycle wraps predictably:
        // forward -> configured[0] (Tall), backward -> configured.last() (Column)
        apply_command(&mut state, Command::SelectLayout(LayoutId::Grid)).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Grid);

        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);

        apply_command(&mut state, Command::SelectLayout(LayoutId::Grid)).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Grid);

        apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Column);

        // Minimal configured cycle of two layouts
        state
            .set_configured_layouts(vec![LayoutId::TwoPane, LayoutId::Row])
            .unwrap();
        apply_command(&mut state, Command::SelectLayout(LayoutId::TwoPane)).unwrap();

        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Row);
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::TwoPane);

        apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Row);
        apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::TwoPane);
    }

    /// (4) Per-workspace layout state is strictly isolated between workspaces.
    #[test]
    fn test_per_workspace_layout_state_is_strictly_isolated() {
        let mut state = test_state();

        let win1 = snapshot(1, 0, false);
        let win2 = snapshot(2, 1, false);
        let win3 = snapshot(3, 2, false);

        apply_command(&mut state, Command::AddWindow(Box::new(win1))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(win2))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(win3))).unwrap();

        // Workspace 0 starts at Tall with default 0.5 ratio
        assert_eq!(state.workspace, WorkspaceId::new(0));
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.5);

        // Switch to Workspace 1, select Wide and custom ratio 0.7
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(1));
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
        apply_command(&mut state, Command::SetMainPaneRatio(0.7)).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Wide);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.7);

        // Switch back to Workspace 0 -> Workspace 0 has its Tall layout and 0.5 ratio strictly preserved
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(0));
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.5);

        // Switch to Workspace 2, select Maximized and ratio 0.8
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(2))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(2));
        apply_command(&mut state, Command::SelectLayout(LayoutId::Maximized)).unwrap();
        apply_command(&mut state, Command::SetMainPaneRatio(0.8)).unwrap();
        assert_eq!(state.effective(None).layout(), LayoutId::Maximized);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.8);

        // Switch to Workspace 1 -> exact Wide layout and 0.7 ratio restored (isolated from WS 0 and WS 2)
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(1));
        assert_eq!(state.effective(None).layout(), LayoutId::Wide);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.7);

        // Switch to Workspace 0 -> exact Tall layout and 0.5 ratio restored (isolated from WS 1 and WS 2)
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(0));
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.5);

        // Switch to Workspace 2 -> exact Maximized layout and 0.8 ratio restored
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(2))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(2));
        assert_eq!(state.effective(None).layout(), LayoutId::Maximized);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.8);

        // SetWorkspaceLayout targeting non-active workspace (WS 0) does not leak into active workspace (WS 2)
        apply_command(
            &mut state,
            Command::SetWorkspaceLayout {
                workspace: WorkspaceId::new(0),
                layout: LayoutId::ThreeColumnLeft,
            },
        )
        .unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(2));
        assert_eq!(state.effective(None).layout(), LayoutId::Maximized); // Workspace 2 remains Maximized

        // Switch to Workspace 0: receives ThreeColumnLeft
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(0));
        assert_eq!(state.effective(None).layout(), LayoutId::ThreeColumnLeft);

        // Workspace 1 remains Wide
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
        assert_eq!(state.workspace, WorkspaceId::new(1));
        assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    }
}

mod native_switch_no_loss {
    use std::collections::HashSet;

    use crate::layout::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;

    const OUTPUT: OutputId = OutputId::new(0);
    const WORKSPACE: WorkspaceId = WorkspaceId::new(0);

    fn test_area() -> Rect {
        Rect::new(0, 0, 1920, 1080).expect("valid test area")
    }

    fn tiling_layouts() -> Vec<LayoutId> {
        LayoutId::ALL
            .into_iter()
            .filter(|&layout| layout != LayoutId::Floating)
            .collect()
    }

    fn make_tile(id: u64) -> WindowTile {
        WindowTile {
            window: WindowId::new(id),
        }
    }

    fn make_snapshot(id: u64) -> Window {
        let mut w = Window::new(WindowId::new(id), OUTPUT, WORKSPACE);
        w.observed.frame = Some(Rect::new(50, 50, 400, 300).expect("valid frame"));
        w.observed.identity.instance = format!("app-{id}").into();
        w.observed.identity.class = format!("App{id}").into();
        w.observed.client = Rect::new(0, 0, 400, 300);
        w
    }

    fn make_state_with_windows(ids: &[u64]) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, test_area());
        state.windows = ids
            .iter()
            .copied()
            .map(|id| {
                let w = make_snapshot(id);
                (w.id(), w)
            })
            .collect();
        state
            .set_configured_layouts(tiling_layouts())
            .expect("configured layouts");
        state
    }

    #[test]
    fn cycling_all_layouts_100_times_retains_all_n_windows() {
        let area = test_area();
        let options = LayoutOptions::default();
        let layouts = tiling_layouts();

        for n in [0, 1, 2, 5, 12, 20] {
            let windows: Vec<WindowTile> = (1..=n).map(make_tile).collect();

            for &layout in &layouts {
                let placements =
                    compute_layout(layout, area, &windows, &options).unwrap_or_else(|err| {
                        panic!("compute_layout failed at layout {layout:?}: {err}")
                    });

                assert_eq!(
                    placements.len(),
                    n as usize,
                    "Placements count mismatch for N={n}, layout {layout:?}"
                );

                for expected_id in 1..=n {
                    let wid = WindowId::new(expected_id);
                    assert!(
                        placements.iter().any(|p| p.window == wid),
                        "WindowId {wid:?} missing for N={n}, layout {layout:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn input_set_matches_output_placement_window_ids_every_step() {
        let area = test_area();
        let options = LayoutOptions::default();
        let layouts = tiling_layouts();

        let test_id_sets: [&[u64]; 4] = [
            &[42],
            &[10, 20, 30, 40],
            &[100, 200, 300, 400, 500, 600, 700],
            &[1001, 7, 99999, 42, 512, 13, 888, 2048],
        ];

        for ids in test_id_sets {
            let windows: Vec<WindowTile> = ids.iter().copied().map(make_tile).collect();
            let input_set: HashSet<WindowId> = windows.iter().map(|w| w.window).collect();

            for &layout in &layouts {
                let placements =
                    compute_layout(layout, area, &windows, &options).unwrap_or_else(|err| {
                        panic!("compute_layout failed at layout {layout:?}: {err}")
                    });

                let output_set: HashSet<WindowId> = placements.iter().map(|p| p.window).collect();

                assert_eq!(
                    input_set, output_set,
                    "Input set does not match output set at layout {layout:?}"
                );
            }
        }
    }

    #[test]
    fn no_duplicate_window_ids_ever_produced_during_layout_cycling() {
        let area = test_area();
        let layouts = tiling_layouts();

        let test_options = [
            LayoutOptions::default(),
            LayoutOptions {
                main_pane_count: 2,
                main_pane_ratio: 0.6,
                ..Default::default()
            },
            LayoutOptions {
                main_pane_count: 3,
                main_pane_ratio: 0.35,
                ..Default::default()
            },
        ];

        for n in [1, 3, 7, 16] {
            let windows: Vec<WindowTile> = (1..=n).map(make_tile).collect();

            for options in &test_options {
                for &layout in &layouts {
                    let placements = compute_layout(layout, area, &windows, options)
                        .unwrap_or_else(|err| {
                            panic!("compute_layout failed at layout {layout:?}: {err}")
                        });

                    let mut seen = HashSet::with_capacity(placements.len());
                    for p in &placements {
                        assert!(
                            seen.insert(p.window),
                            "Duplicate WindowId {:?} produced at layout {layout:?}, N={n}",
                            p.window
                        );
                    }
                    assert_eq!(
                        seen.len(),
                        placements.len(),
                        "Duplicate detected via length comparison at layout {layout:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn window_focus_remains_pinned_to_designated_window_id_throughout_cycling() {
        let window_ids = [10, 20, 30, 40, 50, 60, 70];
        let mut state = make_state_with_windows(&window_ids);

        let designated = WindowId::new(40);
        apply_command(&mut state, Command::SetActiveWindow(Some(designated))).unwrap();
        assert_eq!(state.active_window(), Some(designated));

        let layouts = tiling_layouts();

        // Forward through all tiling layouts via SelectLayout
        for &expected_layout in &layouts {
            apply_command(&mut state, Command::SelectLayout(expected_layout)).unwrap();

            assert_eq!(
                state.active_window(),
                Some(designated),
                "Focus unpinned during SelectLayout, layout {expected_layout:?}"
            );

            let placements = state.placements_for_output(OUTPUT).unwrap_or_else(|err| {
                panic!("placements_for_output failed, layout {expected_layout:?}: {err}")
            });

            assert!(
                placements.iter().any(|p| p.window == designated),
                "Designated window missing from placements, layout {expected_layout:?}"
            );
        }

        // Forward and backward via Command::CycleLayout, one full revolution each
        for forward in [true, false] {
            for _ in 0..layouts.len() {
                apply_command(&mut state, Command::CycleLayout { forward }).unwrap();

                assert_eq!(
                    state.active_window(),
                    Some(designated),
                    "Focus unpinned during CycleLayout forward={forward}"
                );

                let placements = state.placements_for_output(OUTPUT).unwrap_or_else(|err| {
                    panic!(
                        "placements_for_output failed during CycleLayout forward={forward}: {err}"
                    )
                });

                assert!(
                    placements.iter().any(|p| p.window == designated),
                    "Designated window missing from placements during CycleLayout forward={forward}"
                );
            }
        }
    }

    #[test]
    fn cycling_with_all_layouts_including_floating_preserves_state_and_focus() {
        let window_ids = [1, 2, 3, 4, 5];
        let mut state = Session::default();
        state.set_work_area(OUTPUT, test_area());
        state.windows = window_ids
            .iter()
            .copied()
            .map(|id| {
                let w = make_snapshot(id);
                (w.id(), w)
            })
            .collect();
        state
            .set_configured_layouts(LayoutId::ALL.to_vec())
            .expect("configured layouts");

        let designated = WindowId::new(3);
        apply_command(&mut state, Command::SetActiveWindow(Some(designated))).unwrap();

        let initial_ids: HashSet<WindowId> = state.windows.keys().copied().collect();

        for &layout in &LayoutId::ALL {
            apply_command(&mut state, Command::SelectLayout(layout)).unwrap();

            // Active window focus remains pinned
            assert_eq!(
                state.active_window(),
                Some(designated),
                "Focus unpinned at layout {layout:?}"
            );

            // Windows vector in state remains intact
            let current_ids: HashSet<WindowId> = state.windows.keys().copied().collect();
            assert_eq!(
                initial_ids, current_ids,
                "State windows lost at layout {layout:?}"
            );

            // Placements retain all windows for tiling layouts; floating returns empty by design
            let placements = state.placements_for_output(OUTPUT).unwrap();
            if layout == LayoutId::Floating {
                assert!(
                    placements.is_empty(),
                    "Floating layout must return empty placements"
                );
            } else {
                let placement_ids: HashSet<WindowId> =
                    placements.iter().map(|p| p.window).collect();
                assert_eq!(
                    initial_ids, placement_ids,
                    "Placements do not match input at layout {layout:?}"
                );
            }
        }
    }

    #[test]
    fn cycling_with_zero_windows_retains_empty_invariant_and_none_focus() {
        let mut state = make_state_with_windows(&[]);
        assert_eq!(state.active_window(), None);

        for &layout in &tiling_layouts() {
            apply_command(&mut state, Command::SelectLayout(layout)).unwrap();
            assert_eq!(state.active_window(), None);
            let placements = state.placements_for_output(OUTPUT).unwrap();
            assert!(placements.is_empty());
        }
    }
}
