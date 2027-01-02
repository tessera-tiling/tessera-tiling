// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout identity: enum, keys, display names, selection, rotation and idempotent selection.

mod native_layout_enum {
    //! Uniqueness and exhaustive matching for native layout identifiers.

    use std::collections::HashSet;

    use tessera_core::layout::LayoutId;

    #[test]
    fn layout_all_lists_each_variant_exactly_once() {
        let unique: HashSet<LayoutId> = LayoutId::ALL.into_iter().collect();
        assert_eq!(unique.len(), LayoutId::ALL.len());
    }
}

mod native_layout_id_parsing {
    use tessera_core::layout::LayoutId;

    #[test]
    fn from_key_parses_requested_layout_identifiers() {
        for (key, expected) in [
            ("tall", LayoutId::Tall),
            ("wide", LayoutId::Wide),
            ("maximized", LayoutId::Maximized),
            ("grid", LayoutId::Grid),
        ] {
            assert_eq!(LayoutId::from_key(key), Some(expected), "key: {key}");
        }
    }

    #[test]
    fn from_key_rejects_unknown_identifiers() {
        for key in ["", "unknown", "Tall", " tall", "tall "] {
            assert_eq!(LayoutId::from_key(key), None, "key: {key:?}");
        }
    }

    #[test]
    fn the_retired_fullscreen_key_names_no_layout() {
        assert_eq!(LayoutId::from_key("fullscreen"), None);
    }

    #[test]
    fn the_layout_table_has_twenty_layouts() {
        assert_eq!(LayoutId::ALL.len(), 20);
    }

    #[test]
    fn the_default_cycle_is_tall_wide_maximized_column() {
        assert_eq!(
            LayoutId::DEFAULT_CYCLE,
            [
                LayoutId::Tall,
                LayoutId::Wide,
                LayoutId::Maximized,
                LayoutId::Column,
            ]
        );
    }

    #[test]
    fn every_layout_key_roundtrips_to_its_identifier() {
        for id in LayoutId::ALL {
            assert_eq!(LayoutId::from_key(id.key()), Some(id), "key: {}", id.key());
        }
    }

    #[test]
    fn layout_keys_use_canonical_spellings() {
        for (id, expected) in [
            (LayoutId::Tall, "tall"),
            (LayoutId::Wide, "wide"),
            (LayoutId::Maximized, "maximized"),
            (LayoutId::Grid, "grid"),
        ] {
            assert_eq!(id.key(), expected);
        }
    }
}

mod native_layout_display_names {
    //! Canonical layout identifiers and readable debug output.

    use tessera_core::layout::{LayoutId, LayoutOptions};

    #[test]
    fn parser_rejects_case_mismatched_and_whitespace_padded_names() {
        for key in ["Tall", "TALL", " tall", "tall ", "\twide", "grid\n"] {
            assert_eq!(LayoutId::from_key(key), None, "key {key:?}");
        }
    }

    #[test]
    fn layout_configuration_debug_output_is_inspectable() {
        let options = LayoutOptions {
            main_pane_count: 2,
            main_pane_ratio: 0.625,
            margins: Default::default(),
        };
        let debug = format!("{options:?}");

        assert!(debug.contains("LayoutOptions"));
        assert!(debug.contains("main_pane_count: 2"));
        assert!(debug.contains("main_pane_ratio: 0.625"));
        assert!(debug.contains("margins:"));
    }
}

mod native_layout_selection {
    //! Layout key decoding, active selection, and canonical key ordering.

    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{LAYOUT_META, LayoutId};
    use tessera_core::model::{Session, WorkspaceId};

    #[test]
    fn known_keys_select_the_matching_active_layout() {
        let mut state = Session::default();
        state.workspaces = vec![tessera_core::observed::Workspace {
            id: WorkspaceId::new(0),
            name: "1".into(),
        }];
        state.count_known = true;

        for (key, expected) in [
            ("tall", LayoutId::Tall),
            ("wide", LayoutId::Wide),
            ("maximized", LayoutId::Maximized),
            ("grid", LayoutId::Grid),
        ] {
            let selected = LayoutId::from_key(key).expect("known layout key");
            assert_eq!(selected, expected);
            apply_command(
                &mut state,
                Command::SetWorkspaceLayout {
                    workspace: WorkspaceId::new(0),
                    layout: selected,
                },
            )
            .expect("valid workspace layout selection");
            assert_eq!(state.effective(None).layout(), expected, "key {key}");
        }
    }

    #[test]
    fn unknown_or_noncanonical_keys_are_rejected_without_fallback() {
        for key in ["", "unknown", "full", "Tall", " tall"] {
            assert_eq!(LayoutId::from_key(key), None, "key {key:?}");
        }
    }

    #[test]
    fn layout_keys_are_canonical_configuration_names() {
        for id in LayoutId::ALL {
            assert!(
                LAYOUT_META
                    .iter()
                    .any(|row| row.id == id && row.key == id.key())
            );
        }
    }

    #[test]
    fn native_layout_enumeration_has_deterministic_order() {
        let keys: Vec<_> = LayoutId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(
            keys,
            [
                "tall",
                "tall-right",
                "wide",
                "two-pane",
                "two-pane-right",
                "3column-left",
                "middle-wide",
                "3column-right",
                "4column-left",
                "4column-right",
                "maximized",
                "column",
                "row",
                "floating",
                "widescreen-tall",
                "widescreen-tall-right",
                "bsp",
                "grid",
                "centered",
                "adaptive-columns",
            ]
        );
    }
}

mod native_layout_rotation {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::LayoutId;
    use tessera_core::model::{OutputId, Session};

    use crate::layout::windows::window;

    fn state_with_layouts(layouts: Vec<LayoutId>) -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1280, 800).unwrap());
        state.set_configured_layouts(layouts).unwrap();
        state
    }

    #[test]
    fn cycling_advances_to_next_configured_layout() {
        let mut state = state_with_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column]);

        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();

        assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    }

    #[test]
    fn cycling_past_last_configured_layout_wraps_to_first() {
        let mut state = state_with_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column]);
        apply_command(&mut state, Command::SelectLayout(LayoutId::Column)).unwrap();

        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();

        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    }

    #[test]
    fn cycling_single_configured_layout_stays_at_index_zero() {
        let mut state = state_with_layouts(vec![LayoutId::Wide]);
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();

        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();

        assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    }

    #[test]
    fn cycling_preserves_windows_and_each_layouts_master_ratio() {
        let mut state = state_with_layouts(vec![LayoutId::Tall, LayoutId::Wide]);
        apply_command(&mut state, Command::AddWindow(Box::new(window(1)))).unwrap();
        apply_command(&mut state, Command::AddWindow(Box::new(window(2)))).unwrap();
        apply_command(&mut state, Command::SetMainPaneRatio(0.7)).unwrap();
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        apply_command(&mut state, Command::SetMainPaneRatio(0.6)).unwrap();

        let expected_windows = state.windows.clone();
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();

        assert_eq!(state.windows, expected_windows);
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.7);
        apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.6);
    }
}

mod native_layout_idempotency {
    //! Contract tests for layout selection idempotency in tessera-core.
    //!
    //! Asserts that:
    //! (1) selecting the layout that is already active produces identical window placements;
    //! (2) repeated evaluation of active layout emits zero state mutations;
    //! (3) active layout index does not change;
    //! (4) focus pointer remains unmodified.

    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};
    use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;

    const OUTPUT_PRIMARY: OutputId = OutputId::new(0);
    const OUTPUT_SECONDARY: OutputId = OutputId::new(1);
    const WORKSPACE: WorkspaceId = WorkspaceId::new(0);

    fn test_area() -> Rect {
        Rect::new(0, 0, 1920, 1080).expect("valid work area")
    }

    fn tiling_layouts() -> Vec<LayoutId> {
        LayoutId::ALL
            .into_iter()
            .filter(|&l| l != LayoutId::Floating)
            .collect()
    }

    fn make_snapshot(id: u64, output: OutputId) -> Window {
        let mut w = Window::new(WindowId::new(id), output, WORKSPACE);
        w.observed.frame = Some(Rect::new(50, 50, 400, 300).expect("valid frame"));
        w.observed.identity.instance = format!("app-{id}").into();
        w.observed.identity.class = format!("App{id}").into();
        w.observed.client = Rect::new(0, 0, 400, 300);
        w
    }

    fn setup_state(window_ids: &[u64]) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT_PRIMARY, test_area());
        state.workspaces = (0..4)
            .map(|i| tessera_core::observed::Workspace {
                id: WorkspaceId::new(i),
                name: format!("{}", i + 1),
            })
            .collect();
        state.count_known = true;
        state.windows = window_ids
            .iter()
            .copied()
            .map(|id| {
                let w = make_snapshot(id, OUTPUT_PRIMARY);
                (w.id(), w)
            })
            .collect();
        state
            .set_configured_layouts(tiling_layouts())
            .expect("valid configured layouts");
        if let Some(&first) = window_ids.first() {
            state
                .record_focus(Some(WindowId::new(first)))
                .expect("focus a known window");
        }
        state
    }

    /// (1) Selecting the layout that is already active produces identical window placements.
    #[test]
    fn selecting_already_active_layout_produces_identical_window_placements() {
        let layouts = [
            LayoutId::Tall,
            LayoutId::TallRight,
            LayoutId::Wide,
            LayoutId::TwoPane,
            LayoutId::TwoPaneRight,
            LayoutId::ThreeColumnLeft,
            LayoutId::MiddleWide,
            LayoutId::ThreeColumnRight,
            LayoutId::FourColumnLeft,
            LayoutId::FourColumnRight,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::Row,
            LayoutId::WidescreenTall,
            LayoutId::WidescreenTallRight,
            LayoutId::Bsp,
            LayoutId::Grid,
        ];

        for count in [0, 1, 2, 4, 7] {
            let window_ids: Vec<u64> = (1..=count).collect();
            let mut state = setup_state(&window_ids);

            for &layout in &layouts {
                // Select layout first time
                apply_command(&mut state, Command::SelectLayout(layout)).expect("select layout");
                let placements_initial = state
                    .placements_for_output(OUTPUT_PRIMARY)
                    .expect("initial placements");

                // Re-select active layout multiple times and assert identical placements
                for iteration in 1..=5 {
                    let effects = apply_command(&mut state, Command::SelectLayout(layout))
                        .expect("re-select active layout")
                        .effects;

                    let placements_repeated = state
                        .placements_for_output(OUTPUT_PRIMARY)
                        .expect("repeated placements");

                    assert_eq!(
                        placements_initial, placements_repeated,
                        "Placements differ on iteration {iteration} for layout {layout:?} with {count} windows"
                    );

                    // Effects should also match the frame application effects
                    let has_frame_effects = effects
                        .iter()
                        .any(|e| matches!(e, tessera_core::commands::Effect::ApplyFrames { .. }));
                    if count > 0 {
                        assert!(
                            has_frame_effects,
                            "Expected ApplyFrames effect on re-selection of active layout"
                        );
                    }
                }
            }
        }
    }

    /// (1b) Direct layout computation idempotency with pure WindowTile slices.
    #[test]
    fn direct_compute_layout_evaluation_is_strictly_idempotent() {
        let area = test_area();
        let options = LayoutOptions::default();

        for count in [0, 1, 3, 6] {
            let tiles: Vec<WindowTile> = (1..=count)
                .map(|id| WindowTile {
                    window: WindowId::new(id),
                })
                .collect();

            for layout in LayoutId::ALL {
                let res1 = compute_layout(layout, area, &tiles, &options).expect("first eval");
                let res2 = compute_layout(layout, area, &tiles, &options).expect("second eval");
                let res3 = compute_layout(layout, area, &tiles, &options).expect("third eval");

                assert_eq!(
                    res1, res2,
                    "Layout {layout:?} not idempotent between 1 and 2"
                );
                assert_eq!(
                    res2, res3,
                    "Layout {layout:?} not idempotent between 2 and 3"
                );
            }
        }
    }

    /// (2) Repeated evaluation of active layout emits zero state mutations.
    #[test]
    fn repeated_evaluation_of_active_layout_emits_zero_state_mutations() {
        let mut state = setup_state(&[1, 2, 3, 4]);

        for &layout in &[
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Grid,
            LayoutId::Column,
            LayoutId::Bsp,
        ] {
            // Initial transition to the layout
            apply_command(&mut state, Command::SelectLayout(layout)).expect("select layout");
            // Settle active layout so remembered options for current layout are initialized
            apply_command(&mut state, Command::SelectLayout(layout)).expect("settle active layout");

            // Snapshot state after initial settling into the layout
            let state_settled = state.clone();

            // Re-select the already active layout
            let effects1 = apply_command(&mut state, Command::SelectLayout(layout))
                .expect("first idempotent re-select")
                .effects;

            assert_eq!(
                state, state_settled,
                "State mutated upon re-selecting active layout {layout:?}"
            );

            // Third selection
            let effects2 = apply_command(&mut state, Command::SelectLayout(layout))
                .expect("second idempotent re-select")
                .effects;

            assert_eq!(
                state, state_settled,
                "State mutated upon second re-selection of active layout {layout:?}"
            );
            assert_eq!(
                effects1, effects2,
                "Effects varied between consecutive idempotent re-selections of layout {layout:?}"
            );

            // Verify placements query itself is pure and induces no state mutations
            let p1 = state.placements_for_output(OUTPUT_PRIMARY).unwrap();
            let p2 = state.placements_for_output(OUTPUT_PRIMARY).unwrap();
            assert_eq!(p1, p2);
            assert_eq!(state, state_settled);
        }
    }

    /// (3) Active layout index does not change.
    #[test]
    fn active_layout_index_does_not_change() {
        let configured = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Grid,
            LayoutId::Column,
            LayoutId::Row,
            LayoutId::Maximized,
        ];

        let mut state = setup_state(&[10, 20, 30]);
        state
            .set_configured_layouts(configured.clone())
            .expect("set configured layouts");

        for (expected_idx, &layout) in configured.iter().enumerate() {
            // Switch to the target layout
            apply_command(&mut state, Command::SelectLayout(layout)).expect("switch layout");

            let index_before = state
                .configured_layouts()
                .iter()
                .position(|&l| l == state.effective(None).layout())
                .expect("active layout must be found in configured layouts");

            assert_eq!(index_before, expected_idx);

            // Re-select active layout multiple times
            for _ in 0..3 {
                apply_command(&mut state, Command::SelectLayout(layout))
                    .expect("re-select active layout");

                let index_after = state
                    .configured_layouts()
                    .iter()
                    .position(|&l| l == state.effective(None).layout())
                    .expect("active layout must remain in configured layouts");

                assert_eq!(
                    index_before, index_after,
                    "Active layout index changed from {index_before} to {index_after} for {layout:?}"
                );
                assert_eq!(
                    state.configured_layouts(),
                    configured,
                    "Configured layouts list order or contents mutated"
                );
            }
        }
    }

    /// (4) Focus pointer remains unmodified.
    #[test]
    fn focus_pointer_remains_unmodified_across_idempotent_layout_selections() {
        let mut state = setup_state(&[101, 102, 103, 104]);

        for focused_id in [101, 102, 103, 104] {
            let target_window = WindowId::new(focused_id);
            crate::layout::commands_support::apply_and_confirm(
                &mut state,
                Command::SetActiveWindow(Some(target_window)),
            )
            .expect("set active window");

            assert_eq!(state.active_window(), Some(target_window));

            for &layout in &[
                LayoutId::Tall,
                LayoutId::Wide,
                LayoutId::Maximized,
                LayoutId::TwoPane,
                LayoutId::Grid,
            ] {
                // First activation of layout
                apply_command(&mut state, Command::SelectLayout(layout)).expect("select layout");
                assert_eq!(state.active_window(), Some(target_window));

                let focus_before = state.active_window();
                let history_before: std::collections::BTreeMap<_, _> = state
                    .areas
                    .iter()
                    .map(|(k, a)| (*k, a.focus_history))
                    .collect();
                let focused_output_before = state.focused_output();

                // Re-select the layout that is already active
                apply_command(&mut state, Command::SelectLayout(layout))
                    .expect("re-select active layout");

                assert_eq!(
                    state.active_window(),
                    focus_before,
                    "Active window focus pointer modified on re-selection of {layout:?}"
                );
                let history_after: std::collections::BTreeMap<_, _> = state
                    .areas
                    .iter()
                    .map(|(k, a)| (*k, a.focus_history))
                    .collect();
                assert_eq!(
                    history_after, history_before,
                    "Focus history modified on re-selection of {layout:?}"
                );
                assert_eq!(
                    state.focused_output(),
                    focused_output_before,
                    "Focused output modified on re-selection of {layout:?}"
                );
            }
        }
    }

    /// (4b) Focus pointer remains unmodified when there is no active window (None).
    #[test]
    fn focus_pointer_remains_none_when_empty_focus() {
        let mut state = setup_state(&[1, 2]);
        crate::layout::commands_support::apply_and_confirm(
            &mut state,
            Command::SetActiveWindow(None),
        )
        .expect("clear active window");
        assert_eq!(state.active_window(), None);

        for &layout in &[LayoutId::Tall, LayoutId::Wide, LayoutId::Grid] {
            apply_command(&mut state, Command::SelectLayout(layout)).expect("select layout");
            assert_eq!(state.active_window(), None);

            apply_command(&mut state, Command::SelectLayout(layout))
                .expect("re-select active layout");
            assert_eq!(
                state.active_window(),
                None,
                "Focus pointer should remain None on re-selection of {layout:?}"
            );
        }
    }

    /// Idempotency in independent-per-output arrangement mode.
    #[test]
    fn independent_per_output_layout_selection_is_idempotent() {
        let mut state = {
            let mut fixture = Session::default();
            fixture
                .update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
            fixture
        };
        state.set_work_area(OUTPUT_PRIMARY, test_area());
        state.set_work_area(OUTPUT_SECONDARY, test_area());
        state.workspaces = (0..2)
            .map(|i| tessera_core::observed::Workspace {
                id: WorkspaceId::new(i),
                name: format!("{}", i + 1),
            })
            .collect();
        state.count_known = true;

        let w1 = make_snapshot(1, OUTPUT_PRIMARY);
        let w2 = make_snapshot(2, OUTPUT_SECONDARY);
        state.windows = [w1, w2].into_iter().map(|w| (w.id(), w)).collect();
        state
            .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Grid])
            .expect("configured layouts");

        // Focus window on primary output
        crate::layout::commands_support::apply_and_confirm(
            &mut state,
            Command::SetActiveWindow(Some(WindowId::new(1))),
        )
        .expect("focus window 1");

        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide))
            .expect("select wide on primary");
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide))
            .expect("settle wide on primary");

        let p1_before = state.placements_for_output(OUTPUT_PRIMARY).unwrap();
        let p2_before = state.placements_for_output(OUTPUT_SECONDARY).unwrap();
        let state_before = state.clone();

        // Re-select active layout on primary output
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide))
            .expect("re-select wide on primary");

        let p1_after = state.placements_for_output(OUTPUT_PRIMARY).unwrap();
        let p2_after = state.placements_for_output(OUTPUT_SECONDARY).unwrap();

        assert_eq!(p1_before, p1_after, "Primary output placements changed");
        assert_eq!(p2_before, p2_after, "Secondary output placements changed");
        assert_eq!(
            state, state_before,
            "State mutated on re-selection in IndependentPerOutput mode"
        );
        assert_eq!(state.active_window(), Some(WindowId::new(1)));
    }
}
