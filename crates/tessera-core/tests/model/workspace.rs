// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace persistence and model hierarchy.

mod native_workspace_persistence {
    use crate::model::commands_support::apply_and_confirm as apply_command;
    use tessera_core::commands::Command;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};

    use crate::model::windows::window;

    const OUTPUT: OutputId = OutputId::new(0);
    const AREA: Rect = Rect::new(0, 0, 1200, 800).unwrap();

    fn state_with_windows() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, AREA);
        state.windows = [window(3), window(1), window(2)]
            .into_iter()
            .map(|w| (w.id(), w))
            .collect();
        state
            .areas
            .entry((state.workspace, OUTPUT))
            .or_default()
            .rank = vec![WindowId::new(3), WindowId::new(1), WindowId::new(2)];
        state
    }

    #[test]
    fn workspace_layout_export_preserves_layout_ratio_and_window_order() {
        let mut state = state_with_windows();
        let slot = state.layout_slot(None);
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlot {
                workspace: slot.workspace,
                output: slot.output,
                entry: tessera_core::model::SlotLayout::new(
                    LayoutId::Wide,
                    None,
                    LayoutOptions {
                        main_pane_ratio: 0.7,
                        ..LayoutOptions::default()
                    },
                ),
            },
        )
        .unwrap();
        let order = state.area_members(state.workspace, OUTPUT);

        apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();

        let saved = state.workspace_layout(WorkspaceId::new(0)).unwrap();
        assert_eq!(saved.shared.layout, LayoutId::Wide);
        assert_eq!(saved.shared.options.main_pane_ratio, 0.7);
        assert_eq!(state.area_members(WorkspaceId::new(0), OUTPUT), order);
    }

    #[test]
    fn unusable_window_frames_fall_back_to_layout_calculation() {
        let mut state = state_with_windows();
        state.window_mut(WindowId::new(3)).unwrap().observed.frame =
            Rect::new(-20_000, -20_000, 1, 1);
        state.window_mut(WindowId::new(1)).unwrap().observed.frame = None;
        state.set_output_layout(OUTPUT, LayoutId::Tall);
        let placements = state.placements_for_output(OUTPUT).unwrap();

        assert_eq!(placements.len(), 3);
        assert!(
            placements
                .iter()
                .all(|placement| AREA.intersection(placement.frame) == Some(placement.frame))
        );
        assert_eq!(placements[0].window, WindowId::new(3));
    }
}

mod native_model_hierarchy {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session, WorkspaceId};

    use crate::model::windows::{window, window_on};

    const OUTPUT: OutputId = OutputId::new(0);

    #[test]
    fn window_lookup_uses_unique_id_and_preserves_insertion_order() {
        let state = {
            let mut fixture = Session::default();
            fixture.windows = [
                window(3),
                window(1),
                window_on(2, OUTPUT, WorkspaceId::new(1)),
            ]
            .into_iter()
            .map(|w| (w.id(), w))
            .collect();
            fixture
        };

        assert_eq!(
            state.window(WindowId::new(1)),
            state.windows.get(&WindowId::new(1))
        );
        assert_eq!(
            state.windows.keys().copied().collect::<Vec<_>>(),
            [WindowId::new(1), WindowId::new(2), WindowId::new(3)]
        );
        assert_eq!(state.window(WindowId::new(99)), None);
    }

    #[test]
    fn window_properties_change_only_on_selected_snapshot() {
        let mut state = {
            let mut fixture = Session::default();
            fixture.windows = [window(1), window_on(2, OUTPUT, WorkspaceId::new(1))]
                .into_iter()
                .map(|w| (w.id(), w))
                .collect();
            fixture
        };
        let untouched = state.window(WindowId::new(2)).unwrap().clone();
        let frame = Rect::new(20, 30, 640, 480).expect("valid frame");

        let selected = state
            .window_mut(WindowId::new(1))
            .expect("registered window");
        selected.observed.frame = Some(frame);
        selected.observed.membership =
            tessera_core::observed::WindowMembership::One(WorkspaceId::new(2));
        selected.model.set_user_float(true);

        let w1 = state.window(WindowId::new(1)).unwrap();
        assert_eq!(w1.observed.frame, Some(frame));
        assert_eq!(
            w1.observed.membership,
            tessera_core::observed::WindowMembership::One(WorkspaceId::new(2))
        );
        assert!(w1.is_floating());
        assert_eq!(state.window(WindowId::new(2)).unwrap(), &untouched);
    }

    #[test]
    fn workspace_membership_is_disjoint_and_moves_update_one_window() {
        let mut state = {
            let mut fixture = Session::default();
            fixture.windows = [
                window(1),
                window(2),
                window_on(3, OUTPUT, WorkspaceId::new(1)),
            ]
            .into_iter()
            .map(|w| (w.id(), w))
            .collect();
            fixture
        };
        let id = WindowId::new(2);

        assert_eq!(
            state
                .windows
                .values()
                .filter(|snapshot| snapshot.id() == id)
                .count(),
            1
        );
        state
            .move_window_to_workspace(
                id,
                WorkspaceId::new(1),
                tessera_core::observed::MoveOrigin::User,
            )
            .expect("registered window");

        let memberships: Vec<_> = state
            .windows
            .values()
            .filter(|snapshot| snapshot.id() == id)
            .map(|snapshot| state.effective_membership(snapshot))
            .collect();
        assert_eq!(
            memberships,
            [tessera_core::observed::WindowMembership::One(
                WorkspaceId::new(1)
            )]
        );
        assert_eq!(
            state.window(WindowId::new(1)).unwrap().observed.membership,
            tessera_core::observed::WindowMembership::One(WorkspaceId::new(0))
        );
        assert_eq!(
            state.area_members(WorkspaceId::new(1), OUTPUT),
            [WindowId::new(3), WindowId::new(2)]
        );
    }
}
