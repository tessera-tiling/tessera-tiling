// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimized windows and the runtime lifecycle.

mod native_minimized {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session};
    use tessera_core::observed::Observed;

    use crate::model::windows::window;

    fn state_with_windows(count: u64) -> Session {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1200, 800).unwrap());
        state
            .windows
            .extend((1..=count).map(|id| (WindowId::new(id), window(id))));
        state
    }

    fn placements(state: &Session) -> Vec<tessera_core::layout::Placement> {
        state.placements_for_output(OutputId::new(0)).unwrap()
    }

    #[test]
    fn minimized_window_is_excluded_from_active_tiling() {
        let mut state = state_with_windows(3);
        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .minimized = Observed::Known(true);

        assert_eq!(
            state.tiled_window_ids(OutputId::new(0)),
            [WindowId::new(1), WindowId::new(3)]
        );
        assert_eq!(
            placements(&state)
                .iter()
                .map(|p| p.window)
                .collect::<Vec<_>>(),
            [WindowId::new(1), WindowId::new(3)]
        );
        assert!(
            state
                .window(WindowId::new(2))
                .unwrap()
                .observed
                .minimized
                .is_known_true()
        );
    }

    #[test]
    fn remaining_tiled_windows_expand_after_minimizing_one() {
        let mut state = state_with_windows(2);
        let full_area = Rect::new(0, 0, 1200, 800).unwrap();
        assert_ne!(placements(&state)[0].frame, full_area);

        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .minimized = Observed::Known(true);

        assert_eq!(
            placements(&state).as_slice(),
            &[tessera_core::layout::Placement {
                window: WindowId::new(1),
                frame: full_area
            }]
        );
    }

    #[test]
    fn restoring_minimized_window_reinserts_it_deterministically() {
        let mut state = state_with_windows(3);
        let original = placements(&state);
        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .minimized = Observed::Known(true);
        assert_eq!(
            placements(&state)
                .iter()
                .map(|p| p.window)
                .collect::<Vec<_>>(),
            [WindowId::new(1), WindowId::new(3)]
        );

        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .minimized = Observed::Known(false);

        assert_eq!(placements(&state), original);
        assert_eq!(
            state.area_members(state.workspace, OutputId::new(0)),
            [WindowId::new(1), WindowId::new(2), WindowId::new(3)]
        );
    }

    #[test]
    fn minimized_window_stays_excluded_while_layout_cycles() {
        let mut state = state_with_windows(3);
        state
            .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column])
            .unwrap();
        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .minimized = Observed::Known(true);

        for expected in [LayoutId::Wide, LayoutId::Column, LayoutId::Tall] {
            apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
            assert_eq!(state.effective(None).layout(), expected);
            assert_eq!(
                placements(&state)
                    .iter()
                    .map(|p| p.window)
                    .collect::<Vec<_>>(),
                [WindowId::new(1), WindowId::new(3)]
            );
            assert!(
                state
                    .window(WindowId::new(2))
                    .unwrap()
                    .observed
                    .minimized
                    .is_known_true()
            );
        }
    }
}

mod native_runtime {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};

    use crate::model::windows::window;

    #[test]
    fn discovered_window_transitions_state_to_managed() {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1280, 800).unwrap());

        apply_command(&mut state, Command::AddWindow(Box::new(window(1)))).unwrap();

        assert_eq!(
            state.windows,
            std::collections::BTreeMap::from([(WindowId::new(1), window(1))])
        );
        assert!(state.window(WindowId::new(1)).is_some());
        assert_eq!(
            state.placements_for_output(OutputId::new(0)).unwrap().len(),
            1
        );
    }

    #[test]
    fn removing_window_clears_focus_and_main_tracking() {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), Rect::new(0, 0, 1280, 800).unwrap());
        state.windows.insert(WindowId::new(1), window(1));
        state
            .record_focus(Some(WindowId::new(1)))
            .expect("focus a known window");
        let key = (WorkspaceId::new(0), OutputId::new(0));
        state.areas.entry(key).or_default().focus_history = tessera_core::FocusHistory {
            current: Some(WindowId::new(1)),
            previous: Some(WindowId::new(1)),
        };
        state.areas.entry(key).or_default().previous_main = Some(WindowId::new(1));

        apply_command(&mut state, Command::RemoveWindow(WindowId::new(1))).unwrap();

        assert!(state.windows.is_empty());
        assert_eq!(state.active_window(), None);
        assert_eq!(state.areas[&key].focus_history.current, None);
        assert_eq!(state.areas[&key].focus_history.previous, None);
        assert_eq!(state.areas[&key].previous_main, None);
    }

    #[test]
    fn workspace_switch_records_active_layout_in_runtime_state() {
        let mut state = Session::default();
        crate::model::commands_support::set_workspaces(&mut state, 2);

        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();

        assert_eq!(
            state
                .workspace_layout(WorkspaceId::new(0))
                .unwrap()
                .shared
                .layout,
            LayoutId::Tall
        );

        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();

        assert_eq!(
            state
                .workspace_layout(WorkspaceId::new(1))
                .unwrap()
                .shared
                .layout,
            LayoutId::Wide
        );
    }
}
