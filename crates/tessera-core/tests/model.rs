// SPDX-License-Identifier: GPL-3.0-or-later
//! Model and runtime semantics: window lifecycle, focus tracking, stacking, minimization, fullscreen, floating exceptions, limits, overflow, workspaces and window properties.
//!
//! One test binary for the whole area; each submodule under `model/` owns one subject.

#[path = "support/geometry.rs"]
mod geometry;

#[path = "support/rects.rs"]
mod rects;

#[path = "support/commands.rs"]
mod commands_support;
use commands_support::windows;

#[path = "support/seams.rs"]
mod seams;

#[path = "model/builtin_display_padding.rs"]
mod builtin_display_padding;
#[path = "model/commands_runtime.rs"]
mod commands_runtime;
#[path = "model/floating.rs"]
mod floating;
#[path = "model/focus.rs"]
mod focus;
#[path = "model/intent.rs"]
mod intent;
#[path = "model/layout_memory.rs"]
mod layout_memory;
#[path = "model/limits.rs"]
mod limits;
#[path = "model/minimize_restore.rs"]
mod minimize_restore;
#[path = "model/minimized.rs"]
mod minimized;
#[path = "model/monitor_frames.rs"]
mod monitor_frames;
#[path = "model/native_id_semantics.rs"]
mod native_id_semantics;
#[path = "model/observed_rebuild.rs"]
mod observed_rebuild;
#[path = "model/profile_choices.rs"]
mod profile_choices;
#[path = "model/removal.rs"]
mod removal;
#[path = "model/resolve_scope.rs"]
mod resolve_scope;
#[path = "model/rules.rs"]
mod rules;
#[path = "model/scope_state.rs"]
mod scope_state;
#[path = "model/session_epoch_contract.rs"]
mod session_epoch_contract;
#[path = "model/stacking.rs"]
mod stacking;
mod session_model {
    use std::collections::HashSet;

    use tessera_core::LayoutMemory;
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::handle::SessionEpoch;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::model::{IdentityField, OutputId, Session, WorkspaceId};
    use tessera_core::observed::{
        ObservedChange, ObservedSnapshot, Window, WindowMembership, WindowTitle,
    };
    use tessera_core::overflow::LearnedMinimum;

    const OUT_A: OutputId = OutputId::new(0);
    const OUT_B: OutputId = OutputId::new(1);

    fn snapshot_with(
        workspace: WorkspaceId,
        windows: Vec<Window>,
        active: Option<WindowId>,
    ) -> ObservedSnapshot {
        ObservedSnapshot {
            epoch: SessionEpoch::initial(),
            screen: Some(Rect::new(0, 0, 2000, 1000).unwrap()),
            screen_space: None,
            work_area_source: tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation,
            class_field: IdentityField::WmClass,
            outputs: Vec::new(),
            workspaces: Vec::new(),
            count_known: false,
            active_workspace: workspace,
            outputs_on_every_workspace: Vec::new(),
            windows,
            active_window: active,
        }
    }

    fn two_output_session() -> Session {
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());
        state.set_work_area(OUT_B, Rect::new(1000, 0, 1000, 800).unwrap());
        super::commands_support::set_workspaces(&mut state, 3);
        state
    }

    #[test]
    fn global_memory_does_not_copy_layout_on_switch() {
        let mut state = two_output_session();
        apply_command(&mut state, Command::SetLayoutMemory(LayoutMemory::Global)).unwrap();
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();

        super::commands_support::apply_and_confirm(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(1)),
        )
        .unwrap();

        assert_eq!(
            state.layouts()[&state.layout_slot(Some(OUT_A))].layout(),
            LayoutId::Wide
        );
        assert!(
            state
                .layouts()
                .keys()
                .all(|slot| slot.workspace != Some(WorkspaceId::new(1))),
            "global memory must not create layout slots for the workspace switched to: {:?}",
            state.layouts().keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn per_workspace_switch_inherits_layout_for_missing_slot() {
        let mut state = two_output_session();
        apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(OUT_A))].layout(),
            LayoutId::Wide
        );

        // Switching to workspace 1 (which has no slot yet) inherits from workspace 0.
        super::commands_support::apply_and_confirm(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(1)),
        )
        .unwrap();

        assert_eq!(
            state
                .stored_layout(Some(WorkspaceId::new(1)), None)
                .map(|s| s.layout()),
            Some(LayoutId::Wide)
        );
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(OUT_A))].layout(),
            LayoutId::Wide
        );
    }

    #[test]
    fn previous_layout_is_per_output_not_per_workspace() {
        let mut state = two_output_session();
        // On workspace 0, toggle Wide (previous on shared/output is Tall).
        apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(OUT_A))].layout(),
            LayoutId::Wide
        );

        // Switch to workspace 1 (inherits Wide) and toggle Wide: toggles back to Tall.
        super::commands_support::apply_and_confirm(
            &mut state,
            Command::SelectWorkspace(WorkspaceId::new(1)),
        )
        .unwrap();
        apply_command(&mut state, Command::ToggleLayout(LayoutId::Wide)).unwrap();
        assert_eq!(
            state.layouts()[&state.layout_slot(Some(OUT_A))].layout(),
            LayoutId::Tall
        );
    }

    #[test]
    fn rank_orders_members_and_new_member_goes_last_or_main() {
        let ws = WorkspaceId::new(0);
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());

        let w1 = WindowId::new(1);
        let w2 = WindowId::new(2);
        let w3 = WindowId::new(3);
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![Window::new(w1, OUT_A, ws), Window::new(w2, OUT_A, ws)],
            Some(w1),
        )));
        assert_eq!(state.area_members(ws, OUT_A), vec![w1, w2]);

        // New window goes last when new_windows_to_main is false.
        state.update_policy(|policy| policy.new_windows_to_main = false);
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![
                Window::new(w1, OUT_A, ws),
                Window::new(w2, OUT_A, ws),
                Window::new(w3, OUT_A, ws),
            ],
            Some(w3),
        )));
        assert_eq!(state.area_members(ws, OUT_A), vec![w1, w2, w3]);

        // New window goes first (main) when new_windows_to_main is true.
        let w4 = WindowId::new(4);
        state.update_policy(|policy| policy.new_windows_to_main = true);
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![
                Window::new(w1, OUT_A, ws),
                Window::new(w2, OUT_A, ws),
                Window::new(w3, OUT_A, ws),
                Window::new(w4, OUT_A, ws),
            ],
            Some(w4),
        )));
        assert_eq!(state.area_members(ws, OUT_A), vec![w4, w1, w2, w3]);
    }

    #[test]
    fn stale_rank_entry_is_ignored() {
        let ws = WorkspaceId::new(0);
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());

        let w1 = WindowId::new(1);
        let w2 = WindowId::new(2);
        let stale = WindowId::new(999);
        state.areas.entry((ws, OUT_A)).or_default().rank = vec![stale, w2, w1];

        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![Window::new(w1, OUT_A, ws), Window::new(w2, OUT_A, ws)],
            Some(w1),
        )));
        assert_eq!(state.area_members(ws, OUT_A), vec![w2, w1]);
    }

    #[test]
    fn a_member_the_system_moved_away_returns_to_its_place_in_the_rank() {
        let ws = WorkspaceId::new(0);
        let elsewhere = WorkspaceId::new(1);
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());

        let w1 = WindowId::new(1);
        let w2 = WindowId::new(2);
        let pair = |first: WorkspaceId| {
            snapshot_with(
                ws,
                vec![Window::new(w1, OUT_A, first), Window::new(w2, OUT_A, ws)],
                Some(w2),
            )
        };
        state.observe(ObservedChange::Rebuild(pair(ws)));
        assert_eq!(state.area_members(ws, OUT_A), vec![w1, w2]);

        state.observe(ObservedChange::Rebuild(pair(elsewhere)));
        assert_eq!(state.area_members(ws, OUT_A), vec![w2]);

        state.observe(ObservedChange::Rebuild(pair(ws)));
        assert_eq!(state.area_members(ws, OUT_A), vec![w1, w2]);
    }

    fn session() -> (Session, WindowId) {
        let mut state = Session::default();
        let ws = WorkspaceId::new(0);
        let id = WindowId::new(2);
        state.set_work_area(OUT_A, Rect::new(0, 0, 1800, 1200).unwrap());
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![Window::new(id, OUT_A, ws)],
            Some(id),
        )));
        (state, id)
    }

    fn clamp(state: &mut Session, id: WindowId, requested: u32, effective: u32) {
        state.measure_size_reply(limit_evidence::measured(id, requested, effective));
    }

    mod limit_evidence {
        use super::*;

        #[test]
        fn an_opening_floor_sample_and_its_duplicate_do_not_bind_the_tile() {
            let (mut state, id) = session();
            clamp(&mut state, id, 400, 525);
            clamp(&mut state, id, 400, 525);
            assert_eq!(state.minimum_floor(id).width, 0);
        }

        #[test]
        fn agreeing_opening_samples_at_different_requests_do_not_bind_the_tile() {
            let (mut state, id) = session();
            clamp(&mut state, id, 400, 525);
            clamp(&mut state, id, 450, 525);
            assert_eq!(state.minimum_floor(id).width, 0);
        }

        #[test]
        fn changing_size_steps_never_establish_a_floor() {
            let (mut state, id) = session();
            clamp(&mut state, id, 400, 425);
            clamp(&mut state, id, 430, 450);
            assert_eq!(state.minimum_floor(id).width, 0);
        }

        pub(super) fn measured(
            id: WindowId,
            requested: u32,
            reached: u32,
        ) -> tessera_core::conciliation::SettleOutcome {
            tessera_core::conciliation::SettleOutcome {
                window: id,
                requested: Rect::new(10, 50, requested, 800).unwrap(),
                effective: Rect::new(10, 50, reached, 800).unwrap(),
                status: tessera_core::conciliation::SettleStatus::Clamped,
            }
        }

        pub(super) fn inventory(state: &mut Session, id: WindowId, frame: Option<Rect>) {
            let workspace = WorkspaceId::new(0);
            let mut windows = Vec::new();
            if let Some(frame) = frame {
                let mut window = Window::new(id, OUT_A, workspace);
                window.observed.frame = Some(frame);
                windows.push(window);
            }
            state.observe(ObservedChange::Rebuild(snapshot_with(
                workspace, windows, None,
            )));
        }

        #[test]
        fn a_different_limit_can_be_learned_after_healing() {
            use tessera_core::conciliation::{SettleOutcome, SettleStatus};
            for (width, native_hint) in [(710, false), (710, true), (740, false)] {
                let (mut state, id) = session();
                let first = measured(id, 900, 520);
                state.measure_size_reply(first);
                inventory(&mut state, id, Some(first.effective));
                let (_, probe) = state.size_measurement_request(id, first.effective).unwrap();
                state.measure_size_reply(SettleOutcome {
                    window: id,
                    requested: probe,
                    effective: first.effective,
                    status: SettleStatus::Rejected,
                });
                inventory(&mut state, id, Some(first.effective));
                assert!(state.corroborate_size_reply(id, first.requested, first.effective));
                inventory(&mut state, id, Some(first.requested));
                assert!(state.disprove_observed_limits(id).is_some());
                let changed = SettleOutcome {
                    status: SettleStatus::Rejected,
                    ..measured(id, 900, width)
                };
                state.measure_size_reply(changed);
                inventory(&mut state, id, Some(changed.effective));
                if width == 710 {
                    assert_eq!(state.size_measurement_request(id, changed.effective), None);
                    if native_hint {
                        state.set_declared_minimum(
                            id,
                            LearnedMinimum {
                                width: 1,
                                height: 0,
                            },
                        );
                    } else {
                        state.cancel_size_measurement(
                            id,
                            Some(Rect::new(10, 50, 901, 800).unwrap()),
                        );
                    }
                    state.measure_size_reply(changed);
                    inventory(&mut state, id, Some(changed.effective));
                }
                let (_, next) = state
                    .size_measurement_request(id, changed.effective)
                    .unwrap();
                state.measure_size_reply(SettleOutcome {
                    window: id,
                    requested: next,
                    effective: changed.effective,
                    status: SettleStatus::Rejected,
                });
                inventory(&mut state, id, Some(changed.effective));
                assert!(state.corroborate_size_reply(id, changed.requested, changed.effective));
                assert_eq!(state.maximum_ceiling(id).width, width);
            }
        }

        #[test]
        fn an_accepted_probe_does_not_hide_a_later_changed_limit() {
            use tessera_core::conciliation::{SettleOutcome, SettleStatus};
            for (width, invalidate) in [(740, false), (710, true)] {
                let (mut state, id) = session();
                let first = measured(id, 900, 520);
                state.measure_size_reply(first);
                inventory(&mut state, id, Some(first.effective));
                let (_, probe) = state.size_measurement_request(id, first.effective).unwrap();
                state.measure_size_reply(SettleOutcome {
                    window: id,
                    requested: probe,
                    effective: probe,
                    status: SettleStatus::Applied,
                });
                inventory(&mut state, id, Some(probe));
                state.measure_size_reply(SettleOutcome {
                    window: id,
                    requested: first.requested,
                    effective: first.requested,
                    status: SettleStatus::Applied,
                });
                inventory(&mut state, id, Some(first.requested));
                assert_eq!(state.maximum_ceiling(id).width, 0);
                let delayed = SettleOutcome {
                    status: SettleStatus::Rejected,
                    ..first
                };
                state.measure_size_reply(delayed);
                inventory(&mut state, id, Some(first.effective));
                assert_eq!(
                    state.size_measurement_request(id, first.effective),
                    None,
                    "the old refusal remains ambiguous"
                );
                let changed = SettleOutcome {
                    status: SettleStatus::Rejected,
                    ..measured(id, 900, width)
                };
                state.measure_size_reply(changed);
                inventory(&mut state, id, Some(changed.effective));
                if invalidate {
                    assert_eq!(state.size_measurement_request(id, changed.effective), None);
                    state.cancel_size_measurement(id, Some(Rect::new(10, 50, 901, 800).unwrap()));
                    state.measure_size_reply(changed);
                    inventory(&mut state, id, Some(changed.effective));
                }
                let (_, next) = state
                    .size_measurement_request(id, changed.effective)
                    .unwrap();
                state.measure_size_reply(SettleOutcome {
                    window: id,
                    requested: next,
                    effective: changed.effective,
                    status: SettleStatus::Rejected,
                });
                inventory(&mut state, id, Some(changed.effective));
                assert!(state.corroborate_size_reply(id, changed.requested, changed.effective));
                assert_eq!(state.maximum_ceiling(id).width, width);
            }
        }

        #[test]
        fn a_deferred_sample_is_discarded_when_its_measured_axis_changes() {
            let (mut state, id) = session();
            let first = measured(id, 900, 520);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            state.size_measurement_request(id, first.effective).unwrap();
            state.defer_size_measurement(id);
            let changed = Rect::new(11, 50, 530, 900).unwrap();
            inventory(&mut state, id, Some(changed));
            assert_eq!(state.size_measurement_request(id, changed), None);
            let next = measured(id, 900, 530);
            state.measure_size_reply(next);
            inventory(&mut state, id, Some(next.effective));
            assert!(state.size_measurement_request(id, next.effective).is_some());
        }

        #[test]
        fn a_cancelled_measurement_can_learn_after_a_fresh_refusal() {
            let (mut state, id) = session();
            let first = measured(id, 900, 520);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            let (_, midpoint) = state.size_measurement_request(id, first.effective).unwrap();
            state.cancel_size_measurement(id, None);
            assert!(!state.corroborate_size_reply(id, first.requested, first.effective));
            assert_eq!(state.maximum_ceiling(id).width, 0);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            assert_eq!(
                state.size_measurement_request(id, first.effective),
                Some((first, midpoint))
            );
            state.measure_size_reply(tessera_core::conciliation::SettleOutcome {
                window: id,
                requested: midpoint,
                effective: first.effective,
                status: tessera_core::conciliation::SettleStatus::Rejected,
            });
            inventory(&mut state, id, Some(first.effective));
            assert!(state.corroborate_size_reply(id, first.requested, first.effective));
            assert_eq!(state.maximum_ceiling(id).width, 520);
        }

        #[test]
        fn a_new_plan_cancels_but_the_same_plan_keeps_the_measurement() {
            let (mut state, id) = session();
            let first = measured(id, 900, 520);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            let (_, midpoint) = state.size_measurement_request(id, first.effective).unwrap();
            state.cancel_size_measurement(id, Some(first.requested));
            state.measure_size_reply(tessera_core::conciliation::SettleOutcome {
                window: id,
                requested: midpoint,
                effective: first.effective,
                status: tessera_core::conciliation::SettleStatus::Rejected,
            });
            state.cancel_size_measurement(id, Some(Rect::new(10, 50, 1000, 800).unwrap()));
            inventory(&mut state, id, Some(first.effective));
            assert!(!state.corroborate_size_reply(id, first.requested, first.effective));
            assert_eq!(state.maximum_ceiling(id).width, 0);
        }

        #[test]
        fn a_persistent_limit_binds_only_after_a_fresh_read_and_a_distinct_request() {
            let (mut state, id) = session();
            let first = measured(id, 400, 600);
            assert!(!state.measure_size_reply(first));
            assert_eq!(state.size_measurement_request(id, first.effective), None);
            inventory(&mut state, id, Some(first.effective));
            let confirming = measured(id, 500, 600);
            assert_eq!(
                state.size_measurement_request(id, first.effective),
                Some((first, confirming.requested))
            );
            assert!(!state.measure_size_reply(first));
            assert_eq!(state.minimum_floor(id).width, 0);
            assert!(!state.measure_size_reply(confirming));
            assert_eq!(state.minimum_floor(id).width, 0);
            inventory(&mut state, id, Some(confirming.effective));
            assert!(state.corroborate_size_reply(id, first.requested, confirming.effective));
            assert_eq!(
                state.minimum_floor(id),
                LearnedMinimum {
                    width: 600,
                    height: 0
                }
            );
            inventory(&mut state, id, Some(first.effective));
            assert_eq!(state.size_measurement_request(id, first.effective), None);
        }

        #[test]
        fn accepting_the_midpoint_does_not_learn_or_repeat_a_limit() {
            let (mut state, id) = session();
            let first = measured(id, 900, 520);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            let (_, target) = state.size_measurement_request(id, first.effective).unwrap();
            assert_eq!(target.width(), 710);
            state.measure_size_reply(tessera_core::conciliation::SettleOutcome {
                window: id,
                requested: target,
                effective: target,
                status: tessera_core::conciliation::SettleStatus::Applied,
            });
            inventory(&mut state, id, Some(target));
            assert!(!state.corroborate_size_reply(id, first.requested, target));
            assert_eq!(state.maximum_ceiling(id).width, 0);
            for _ in 0..3 {
                inventory(&mut state, id, Some(target));
                assert_eq!(state.size_measurement_request(id, target), None);
            }
        }

        #[test]
        fn a_stepped_answer_does_not_teach_or_restart_a_limit() {
            let (mut state, id) = session();
            let first = measured(id, 900, 520);
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            let (_, target) = state.size_measurement_request(id, first.effective).unwrap();
            let stepped = measured(id, target.width(), 524);
            state.measure_size_reply(stepped);
            inventory(&mut state, id, Some(stepped.effective));
            assert!(!state.corroborate_size_reply(id, first.requested, stepped.effective));
            assert_eq!(state.maximum_ceiling(id).width, 0);
            assert_eq!(state.size_measurement_request(id, stepped.effective), None);
        }

        #[test]
        fn a_one_point_gap_does_not_loop_a_recheck() {
            let (mut state, id) = session();
            let first = measured(id, 400, 401);
            state.measure_size_reply(first);
            for _ in 0..3 {
                inventory(&mut state, id, Some(first.effective));
                assert_eq!(state.size_measurement_request(id, first.effective), None);
            }
            assert_eq!(state.minimum_floor(id).width, 0);
        }

        #[test]
        fn independent_recheck_confirms_both_constrained_axes() {
            use tessera_core::conciliation::{SettleOutcome, SettleStatus};
            let (mut state, id) = session();
            let first = SettleOutcome {
                window: id,
                requested: Rect::new(10, 50, 900, 700).unwrap(),
                effective: Rect::new(10, 50, 520, 900).unwrap(),
                status: SettleStatus::Clamped,
            };
            state.measure_size_reply(first);
            inventory(&mut state, id, Some(first.effective));
            let (_, target) = state.size_measurement_request(id, first.effective).unwrap();
            assert_eq!((target.width(), target.height()), (710, 800));
            state.measure_size_reply(SettleOutcome {
                window: id,
                requested: target,
                effective: first.effective,
                status: SettleStatus::Rejected,
            });
            inventory(&mut state, id, Some(first.effective));
            assert!(state.corroborate_size_reply(id, first.requested, first.effective));
            assert_eq!(state.maximum_ceiling(id).width, 520);
            assert_eq!(state.minimum_floor(id).height, 900);
            assert_eq!(state.maximum_ceiling(id).height, 0);
            assert_eq!(state.minimum_floor(id).width, 0);
        }

        #[test]
        fn a_reused_window_id_cannot_inherit_an_opening_sample() {
            let (mut state, id) = session();
            let first = measured(id, 400, 600);
            assert!(!state.measure_size_reply(first));
            inventory(&mut state, id, None);
            inventory(&mut state, id, Some(first.effective));
            assert_eq!(state.size_measurement_request(id, first.effective), None);
            assert!(!state.measure_size_reply(measured(id, 500, 600)));
            assert_eq!(state.minimum_floor(id).width, 0);
        }
    }

    #[test]
    fn a_ladder_of_growing_answers_during_a_drag_teaches_no_floor() {
        // The owner's macOS capture: 895 asked, then 898, 964, 1007, 1048, 1083, 1124 came back.
        let (mut state, id) = session();
        for (requested, effective) in [
            (895, 898),
            (898, 964),
            (964, 1007),
            (1007, 1048),
            (1048, 1083),
            (1083, 1124),
        ] {
            clamp(&mut state, id, requested, effective);
        }
        assert_eq!(state.learned_minimum(id), None);
    }

    #[test]
    fn a_confirmed_clamp_keeps_its_floor_at_the_accepted_limit() {
        let (mut state, id) = session();
        confirm_width_floor(&mut state, id, 400, 525);
        assert_eq!(state.learned_minimum(id).map(|m| m.width), Some(525));
        // The window answers the floor it was asked for: stable, nothing changes.
        state.cap_learned_minimum(
            id,
            LearnedMinimum {
                width: 525,
                height: 1109,
            },
        );
        assert_eq!(state.learned_minimum(id).map(|m| m.width), Some(525));
    }

    #[test]
    fn one_clamp_does_not_bind_a_height_floor() {
        let (mut state, id) = session();
        state.measure_size_reply(tessera_core::conciliation::SettleOutcome {
            window: id,
            requested: Rect::new(909, 796, 881, 363).unwrap(),
            effective: Rect::new(909, 796, 881, 438).unwrap(),
            status: tessera_core::conciliation::SettleStatus::Clamped,
        });
        assert_eq!(state.learned_minimum(id), None);
    }

    #[test]
    fn a_user_shrink_below_the_floor_invalidates_it() {
        let (mut state, id) = session();
        state.record_learned_minimum(
            id,
            LearnedMinimum {
                width: 1124,
                height: 0,
            },
        );
        state.cap_learned_minimum(
            id,
            LearnedMinimum {
                width: 1025,
                height: 1109,
            },
        );
        assert_eq!(state.learned_minimum(id).map(|m| m.width), Some(1025));
    }

    #[test]
    fn after_a_dropped_floor_the_same_size_for_two_requests_is_learned_again() {
        let (mut state, id) = session();
        for (requested, effective) in [(895, 898), (898, 964)] {
            clamp(&mut state, id, requested, effective);
        }
        assert_eq!(state.learned_minimum(id), None);
        confirm_width_floor(&mut state, id, 600, 700);
        assert_eq!(state.learned_minimum(id).map(|m| m.width), Some(700));
    }

    fn confirm_width_floor(state: &mut Session, id: WindowId, requested: u32, reached: u32) {
        let opening = limit_evidence::measured(id, requested, reached);
        state.measure_size_reply(opening);
        limit_evidence::inventory(state, id, Some(opening.effective));
        let (_, first) = state
            .size_measurement_request(id, opening.effective)
            .unwrap();
        let target = first;
        state.measure_size_reply(limit_evidence::measured(id, target.width(), reached));
        limit_evidence::inventory(state, id, Some(opening.effective));
        assert!(state.corroborate_size_reply(id, opening.requested, opening.effective));
    }
    #[test]
    fn learned_minimum_and_natural_size_survive_rebuild() {
        let ws = WorkspaceId::new(0);
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());

        let w1 = WindowId::new(1);
        let mut win = Window::new(w1, OUT_A, ws);
        win.observed.client = Some(Rect::new(0, 0, 400, 300).unwrap());
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![win],
            Some(w1),
        )));
        state.natural_sizes.observe(w1, (400, 300));
        state.natural_sizes.freeze(w1);
        state.record_learned_minimum(
            w1,
            LearnedMinimum {
                width: 320,
                height: 240,
            },
        );

        // Rebuild with clamped observed client size: model.learned_minimum and frozen natural_size survive.
        let mut win2 = Window::new(w1, OUT_A, ws);
        win2.observed.client = Some(Rect::new(0, 0, 100, 100).unwrap());
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![win2],
            Some(w1),
        )));

        assert_eq!(
            state.learned_minimum(w1),
            Some(LearnedMinimum {
                width: 320,
                height: 240
            })
        );
        assert_eq!(state.natural_sizes.observe(w1, (100, 100)), (400, 300));
    }

    #[test]
    fn natural_size_survives_window_departure_up_to_256() {
        let mut state = Session::default();
        state.set_work_area(OUT_A, Rect::new(0, 0, 1000, 800).unwrap());

        // Depart 257 frozen windows: the oldest (id 1) is evicted, id 2..=257 survive.
        for raw in 1..=257_u64 {
            let id = WindowId::new(raw);
            state.natural_sizes.observe(id, (300 + raw as u32, 200));
            state.natural_sizes.freeze(id);
        }
        let alive = HashSet::new();
        state.natural_sizes.retain_alive(&alive);

        // id 2..=257 keep their frozen size when returning; id 1 was evicted so it takes the new observed size.
        assert_eq!(
            state.natural_sizes.observe(WindowId::new(2), (999, 999)),
            (302, 200)
        );
        assert_eq!(
            state.natural_sizes.observe(WindowId::new(257), (999, 999)),
            (557, 200)
        );
        assert_eq!(
            state.natural_sizes.observe(WindowId::new(1), (999, 999)),
            (999, 999)
        );
    }

    #[test]
    fn focused_output_prefers_active_window() {
        let ws = WorkspaceId::new(0);
        let mut state = two_output_session();
        let w1 = WindowId::new(1);
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![Window::new(w1, OUT_A, ws)],
            Some(w1),
        )));
        // Even if focus_choice points to OUT_B, active window on OUT_A wins.
        state.focus_choice = Some(OUT_B);
        assert_eq!(state.focused_output(), Some(OUT_A));

        // When there is no active window, focus_choice applies.
        state.set_work_area(OUT_B, Rect::new(1000, 0, 1000, 800).unwrap());
        state.clear_active_window();
        assert_eq!(state.focused_output(), Some(OUT_B));
    }

    /// The tray menu takes the front right after a focus shortcut.
    #[test]
    fn a_confirmed_focus_order_keeps_its_output_when_no_window_is_in_front() {
        let ws = WorkspaceId::new(0);
        let window = WindowId::new(1);
        let mut state = two_output_session();
        let outputs = state.outputs.clone();
        let observe = |state: &mut Session, active| {
            state.observe(ObservedChange::Rebuild(ObservedSnapshot {
                outputs: outputs.clone(),
                ..snapshot_with(ws, vec![Window::new(window, OUT_B, ws)], active)
            }));
        };
        observe(&mut state, None);
        apply_command(&mut state, Command::SetActiveWindow(Some(window))).unwrap();
        observe(&mut state, Some(window));
        assert_eq!(state.intent.active_window, None, "the order is confirmed");

        observe(&mut state, None);

        assert_eq!(state.command_output(), Some(OUT_B));
    }

    #[test]
    fn window_title_is_redacted_in_debug() {
        let title = WindowTitle::new("Secret Bank Account");
        let debug = format!("{title:?}");
        assert!(!debug.contains("Secret Bank Account"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn sticky_window_is_listed_in_every_area_by_reference() {
        let ws0 = WorkspaceId::new(0);
        let ws1 = WorkspaceId::new(1);
        let mut state = two_output_session();
        let sticky_id = WindowId::new(10);
        let mut sticky = Window::new(sticky_id, OUT_A, ws0);
        sticky.observed.membership = WindowMembership::All;

        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws0,
            vec![sticky],
            Some(sticky_id),
        )));

        assert_eq!(state.windows.len(), 1);
        assert_eq!(state.area_members(ws0, OUT_A), vec![sticky_id]);
        assert_eq!(state.area_members(ws1, OUT_A), vec![sticky_id]);
        assert!(state.area_members(ws0, OUT_B).is_empty());
    }

    #[test]
    fn sticky_window_remains_visible_without_a_tiling_slot() {
        let ws = WorkspaceId::new(0);
        let mut state = two_output_session();
        let id = WindowId::new(10);
        let mut window = Window::new(id, OUT_A, ws);
        window.observed.membership = WindowMembership::All;
        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws,
            vec![window],
            Some(id),
        )));

        let window = state.window(id).unwrap();
        assert!(state.is_window_visible(window));
        assert!(!state.is_window_tiled(window));
    }

    #[test]
    fn window_on_two_desktops_is_member_of_both_areas() {
        let ws0 = WorkspaceId::new(0);
        let ws1 = WorkspaceId::new(1);
        let ws2 = WorkspaceId::new(2);
        let mut state = two_output_session();
        let id = WindowId::new(10);
        let mut window = Window::new(id, OUT_A, ws0);
        window.observed.membership = WindowMembership::set([ws0, ws1]);

        state.observe(ObservedChange::Rebuild(snapshot_with(
            ws0,
            vec![window],
            Some(id),
        )));

        assert_eq!(state.area_members(ws0, OUT_A), vec![id]);
        assert_eq!(state.area_members(ws1, OUT_A), vec![id]);
        assert!(state.area_members(ws2, OUT_A).is_empty());
        assert!(state.area_members(ws0, OUT_B).is_empty());
    }
}
#[path = "model/window_lifecycle.rs"]
mod window_lifecycle;
#[path = "model/window_limit_step.rs"]
mod window_limit_step;
#[path = "model/window_set_commands.rs"]
mod window_set_commands;
#[path = "model/workspace.rs"]
mod workspace;
#[path = "model/workspace_return.rs"]
mod workspace_return;

#[path = "model/arrangement.rs"]
mod arrangement;
