// SPDX-License-Identifier: GPL-3.0-or-later
//! Window removal and migration between outputs.

mod native_window_removal {
    //! Contract tests for removing windows and compacting tiled placements.

    use tessera_core::commands::{Command, Effect, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, Placement, WindowId};
    use tessera_core::model::{OutputId, Session};

    const OUTPUT: OutputId = OutputId::new(0);
    const AREA: Rect = Rect::new(0, 0, 1200, 800).unwrap();

    use crate::model::rects::rect;
    use crate::model::windows::window;

    fn state_with_windows(ids: &[u64]) -> Session {
        let mut state = Session::default();
        state.set_work_area(OUTPUT, AREA);
        state.set_output_layout(OutputId::new(0), LayoutId::Tall);
        state.windows = ids
            .iter()
            .copied()
            .map(|id| (WindowId::new(id), window(id)))
            .collect();
        state
            .record_focus(ids.first().copied().map(WindowId::new))
            .expect("focus a known window");
        state
    }

    fn assert_placements(effects: &[Effect], expected: &[(u64, Rect)]) {
        match effects {
            [Effect::ApplyFrames { output, placements }, ..] => {
                assert_eq!(*output, OUTPUT);
                assert_eq!(
                    placements,
                    &expected
                        .iter()
                        .map(|(id, frame)| Placement {
                            window: WindowId::new(*id),
                            frame: *frame,
                        })
                        .collect::<Vec<_>>()
                );
            }
            _ => panic!("expected frame application effect, got {effects:?}"),
        }
    }

    #[test]
    fn removing_master_promotes_top_stack_window_to_master_position() {
        let mut state = state_with_windows(&[1, 2, 3]);

        let effects = apply_command(&mut state, Command::RemoveWindow(WindowId::new(1)))
            .expect("master removal succeeds")
            .effects;

        assert_eq!(
            state.tiled_window_ids(OUTPUT),
            [WindowId::new(2), WindowId::new(3)]
        );
        assert_placements(
            &effects,
            &[(2, rect(0, 0, 600, 800)), (3, rect(600, 0, 600, 800))],
        );
    }

    #[test]
    fn removing_last_secondary_leaves_master_filling_work_area() {
        let mut state = state_with_windows(&[1, 2]);

        let effects = apply_command(&mut state, Command::RemoveWindow(WindowId::new(2)))
            .expect("secondary removal succeeds")
            .effects;

        assert_eq!(state.tiled_window_ids(OUTPUT), [WindowId::new(1)]);
        assert_placements(&effects, &[(1, AREA)]);
    }

    #[test]
    fn removing_middle_stack_window_compacts_remaining_stack_evenly() {
        let mut state = state_with_windows(&[1, 2, 3, 4]);

        let effects = apply_command(&mut state, Command::RemoveWindow(WindowId::new(3)))
            .expect("middle stack removal succeeds")
            .effects;

        assert_eq!(
            state.tiled_window_ids(OUTPUT),
            [WindowId::new(1), WindowId::new(2), WindowId::new(4)]
        );
        assert_placements(
            &effects,
            &[
                (1, rect(0, 0, 600, 800)),
                (2, rect(600, 0, 600, 400)),
                (4, rect(600, 400, 600, 400)),
            ],
        );
    }

    #[test]
    fn removing_nonexistent_window_returns_error_without_changing_state() {
        let mut state = state_with_windows(&[1, 2, 3]);
        let before = state.clone();

        let error = apply_command(&mut state, Command::RemoveWindow(WindowId::new(99)))
            .expect_err("unknown window removal is rejected");

        assert_eq!(
            error,
            tessera_core::error::CoreError::UnknownWindow(WindowId::new(99))
        );
        assert_eq!(state, before);
    }
}

mod native_window_migration {
    //! Contract test for recalculating layouts when a window changes outputs.

    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};

    const PRIMARY: OutputId = OutputId::new(0);
    const SECONDARY: OutputId = OutputId::new(1);

    use crate::model::rects::rect;
    use crate::model::windows::window_on;

    #[test]
    fn moving_window_recalculates_and_compacts_both_output_layouts() {
        let mut state = Session::default();
        state.set_output_layout(PRIMARY, LayoutId::Tall);
        state.set_work_area(PRIMARY, rect(0, 0, 1200, 800));
        state.set_work_area(SECONDARY, rect(1200, 0, 1000, 600));
        state.windows = [
            window_on(1, PRIMARY, WorkspaceId::new(0)),
            window_on(2, PRIMARY, WorkspaceId::new(0)),
            window_on(3, PRIMARY, WorkspaceId::new(0)),
            window_on(4, SECONDARY, WorkspaceId::new(0)),
        ]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();

        let frames = |state: &Session, output| {
            state
                .placements_for_output(output)
                .expect("output layout succeeds")
                .into_iter()
                .map(|placement| (placement.window, placement.frame))
                .collect::<Vec<_>>()
        };
        let id = WindowId::new;
        assert_eq!(
            frames(&state, PRIMARY),
            [
                (id(1), rect(0, 0, 600, 800)),
                (id(2), rect(600, 0, 600, 400)),
                (id(3), rect(600, 400, 600, 400)),
            ]
        );
        assert_eq!(
            frames(&state, SECONDARY),
            [(id(4), rect(1200, 0, 1000, 600))]
        );

        state
            .move_window_to_output(id(2), SECONDARY, tessera_core::observed::MoveOrigin::User)
            .expect("window moves to secondary output");

        assert_eq!(
            frames(&state, PRIMARY),
            [
                (id(1), rect(0, 0, 600, 800)),
                (id(3), rect(600, 0, 600, 800)),
            ]
        );
        assert_eq!(
            frames(&state, SECONDARY),
            [
                (id(4), rect(1200, 0, 500, 600)),
                (id(2), rect(1700, 0, 500, 600)),
            ]
        );
    }
}
