// SPDX-License-Identifier: GPL-3.0-or-later
//! Saved window sessions: capture, matching and the restore planner.

mod capture {
    use std::sync::Arc;

    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{IdentityField, OutputId, OutputKey, Session, WorkspaceId};
    use tessera_core::observed::{Observed, ParentRelation, Window, WindowMembership, Workspace};
    use tessera_core::saved_session::{
        AppKey, RelativeRect, RestoreOutcome, RestoreReport, SavedSession, SessionEntry,
        SessionName, SlotPlacement, WindowStateFlags, WorkspacePlacement,
    };

    fn window(id: u64, class: &str, output: u32) -> Window {
        let mut window = Window::new(
            WindowId::new(id),
            OutputId::new(output),
            WorkspaceId::new(0),
        );
        window.observed.identity.class = Arc::from(class);
        window
    }

    /// Two outputs side by side, two workspaces, and one window of every kind capture sees.
    fn desktop() -> Session {
        let mut session = Session::default();
        session.class_field = IdentityField::WmClass;
        session.set_work_area(OutputId::new(0), Rect::new(0, 0, 1000, 800).unwrap());
        session.set_work_area(OutputId::new(1), Rect::new(1000, 0, 1000, 800).unwrap());
        session.workspaces = vec![
            Workspace {
                id: WorkspaceId::new(0),
                name: "Main".into(),
            },
            Workspace {
                id: WorkspaceId::new(1),
                name: "Mail".into(),
            },
        ];
        let mut own = window(3, "tessera", 0);
        own.observed.own_process = tessera_core::observed::Observed::Known(true);
        let mut transient = window(4, "XTerm", 0);
        transient.observed.parent = ParentRelation::Parent(WindowId::new(1));
        let mut floating = window(6, "Gimp", 1);
        floating.model.set_user_float(true);
        floating.observed.frame = Rect::new(1100, 80, 500, 400);
        floating.observed.membership = WindowMembership::One(WorkspaceId::new(1));
        let mut sticky = window(7, "Clock", 1);
        sticky.observed.membership = WindowMembership::All;
        let mut maximized = window(8, "Thunar", 1);
        maximized.observed.maximized = Observed::Known(true);
        for window in [
            window(1, "XTerm", 0),
            window(2, "firefox", 0),
            own,
            transient,
            window(5, "", 0),
            floating,
            sticky,
            maximized,
        ] {
            session.windows.insert(window.id(), window);
        }
        session
            .areas
            .entry((WorkspaceId::new(0), OutputId::new(0)))
            .or_default()
            .rank = vec![WindowId::new(2), WindowId::new(1)];
        session
    }

    fn entry(
        class: &str,
        output: &str,
        workspace: Option<(u32, &str)>,
        slot: SlotPlacement,
    ) -> SessionEntry {
        SessionEntry {
            app: AppKey {
                field: IdentityField::WmClass,
                value: class.into(),
            },
            title_pattern: None,
            output: OutputKey::new(output),
            workspace: workspace.map(|(index, name)| WorkspacePlacement {
                index,
                name: name.into(),
            }),
            slot,
            state: WindowStateFlags {
                maximized: Some(false),
                fullscreen: Some(false),
                sticky: false,
            },
        }
    }

    fn name(text: &str) -> SessionName {
        SessionName::new(text).unwrap()
    }

    #[test]
    fn capture_keeps_tiled_windows_in_output_and_layout_order_then_untiled_ones_with_their_state() {
        let saved = SavedSession::capture(&desktop(), name("work"), 1_700_000_000, true, None);
        let unknown_frame = SlotPlacement::Floating { frame: None };
        let mut sticky = entry("Clock", "output-1", None, unknown_frame);
        sticky.state.sticky = true;
        let mut maximized = entry("Thunar", "output-1", Some((0, "Main")), unknown_frame);
        maximized.state.maximized = Some(true);
        assert_eq!(
            saved,
            SavedSession {
                version: 2,
                name: name("work"),
                saved_at_unix: 1_700_000_000,
                entries: vec![
                    entry(
                        "firefox",
                        "output-0",
                        Some((0, "Main")),
                        SlotPlacement::Tiled { order: 0 }
                    ),
                    entry(
                        "XTerm",
                        "output-0",
                        Some((0, "Main")),
                        SlotPlacement::Tiled { order: 1 }
                    ),
                    sticky,
                    maximized,
                    entry(
                        "Gimp",
                        "output-1",
                        Some((1, "Mail")),
                        SlotPlacement::Floating {
                            frame: Some(RelativeRect {
                                x: 1000,
                                y: 1000,
                                width: 5000,
                                height: 5000,
                            }),
                        },
                    ),
                ],
            }
        );
    }

    #[test]
    fn capture_saves_an_unread_window_state_as_absent_not_off() {
        use tessera_core::observed::Unobserved;
        let mut session = desktop();
        let window = session.windows.get_mut(&WindowId::new(8)).unwrap();
        window.observed.maximized = Observed::Unknown(Unobserved::Unread);
        window.observed.fullscreen = Observed::Unknown(Unobserved::Unsupported);
        let saved = SavedSession::capture(&session, name("work"), 0, false, None);
        let thunar = saved
            .entries
            .iter()
            .find(|entry| entry.app.value == "Thunar")
            .unwrap();
        assert_eq!(
            (thunar.state.maximized, thunar.state.fullscreen),
            (None, None)
        );
        let json = serde_json::to_string(thunar).unwrap();
        assert!(
            !json.contains("maximized") && !json.contains("fullscreen"),
            "{json}"
        );
    }

    #[test]
    fn working_set_capture_uses_only_the_choice() {
        let saved = SavedSession::capture(
            &desktop(),
            name("desk"),
            0,
            false,
            Some(&[WindowId::new(2), WindowId::new(3)]),
        );
        assert_eq!(saved.entries.len(), 1);
        assert_eq!(saved.entries[0].app.value, "firefox");
    }

    #[test]
    fn capture_without_workspace_moves_stores_no_workspace() {
        let saved = SavedSession::capture(&desktop(), name("work"), 0, false, None);
        assert_eq!(saved.entries.len(), 5);
        assert!(saved.entries.iter().all(|entry| entry.workspace.is_none()));
    }

    #[test]
    fn capture_records_the_field_the_backend_fills() {
        let mut session = desktop();
        session.class_field = IdentityField::BundleId;
        let saved = SavedSession::capture(&session, name("work"), 0, false, None);
        assert!(
            saved
                .entries
                .iter()
                .all(|entry| entry.app.field == IdentityField::BundleId)
        );
    }

    #[test]
    fn the_saved_file_carries_no_title_pid_or_command_and_reads_back() {
        let saved = SavedSession::capture(&desktop(), name("work"), 7, true, None);
        let json = serde_json::to_string(&saved).unwrap();
        for forbidden in ["title", "pid", "command", "exec", "path"] {
            assert!(!json.contains(forbidden), "{forbidden} in {json}");
        }
        assert!(json.contains("\"version\":2"));
        assert_eq!(serde_json::from_str::<SavedSession>(&json).unwrap(), saved);
    }

    #[test]
    fn a_session_name_is_1_to_64_lowercase_letters_digits_or_dashes() {
        for valid in ["work", "work-2", "a", &"a".repeat(64)] {
            assert_eq!(SessionName::new(valid).unwrap().as_str(), valid);
        }
        for invalid in ["", "Work", "a b", "a/b", "../a", "a.json", &"a".repeat(65)] {
            assert!(SessionName::new(invalid).is_err(), "{invalid:?}");
        }
        assert!(serde_json::from_str::<SessionName>("\"Bad\"").is_err());
    }

    #[test]
    fn a_report_is_complete_only_when_every_entry_is_placed() {
        let placed = RestoreReport {
            outcomes: vec![
                RestoreOutcome::Placed,
                RestoreOutcome::AlreadyPlaced,
                RestoreOutcome::LaunchedAndPlaced,
            ],
        };
        assert!(placed.is_complete());
        for partial in [
            RestoreOutcome::NotLaunchable,
            RestoreOutcome::TimedOut,
            RestoreOutcome::OutputMissing { fallback: None },
            RestoreOutcome::WorkspaceUnsupported,
            RestoreOutcome::MovedByUser,
            RestoreOutcome::Failed {
                error: "error-pro-required".into(),
            },
        ] {
            let report = RestoreReport {
                outcomes: vec![RestoreOutcome::Placed, partial],
            };
            assert!(!report.is_complete());
        }
        assert_eq!(
            serde_json::to_string(&RestoreOutcome::MovedByUser).unwrap(),
            r#"{"outcome":"moved_by_user"}"#
        );
    }
}

mod matcher {
    use tessera_core::layout::WindowId;
    use tessera_core::model::{ApplicationIdentity, IdentityField, OutputKey};
    use tessera_core::observed::WindowTitle;
    use tessera_core::saved_session::{
        AppKey, OpenWindow, SessionEntry, SlotPlacement, WindowStateFlags, match_windows,
    };

    fn entry(field: IdentityField, value: &str, title_pattern: Option<&str>) -> SessionEntry {
        SessionEntry {
            app: AppKey {
                field,
                value: value.into(),
            },
            title_pattern: title_pattern.map(Into::into),
            output: OutputKey::new("output-0"),
            workspace: None,
            slot: SlotPlacement::Tiled { order: 0 },
            state: WindowStateFlags::default(),
        }
    }

    fn open(id: u64, stacking: u32, wm_class: &str, title: Option<&str>) -> OpenWindow {
        OpenWindow {
            id: WindowId::new(id),
            stacking,
            identity: ApplicationIdentity::default().with_wm_class(wm_class),
            title: title.map(WindowTitle::new),
        }
    }

    fn ids(matched: Vec<Option<WindowId>>) -> Vec<Option<u64>> {
        matched
            .into_iter()
            .map(|id| id.map(|id| id.raw()))
            .collect()
    }

    #[test]
    fn entries_take_the_topmost_free_window_of_their_application_in_file_order() {
        let entries = [
            entry(IdentityField::WmClass, "firefox", None),
            entry(IdentityField::WmClass, "XTerm", None),
            entry(IdentityField::WmClass, "firefox", None),
            entry(IdentityField::WmClass, "firefox", None),
        ];
        let windows = [
            open(1, 2, "firefox", None),
            open(2, 0, "firefox", None),
            open(3, 1, "XTerm", None),
        ];
        assert_eq!(
            ids(match_windows(&entries, &windows)),
            [Some(2), Some(3), Some(1), None]
        );
    }

    #[test]
    fn equal_stacking_falls_back_to_the_lowest_window_id_whatever_the_input_order() {
        let entries = [entry(IdentityField::WmClass, "firefox", None)];
        let mut windows = vec![open(9, 0, "firefox", None), open(4, 0, "firefox", None)];
        assert_eq!(ids(match_windows(&entries, &windows)), [Some(4)]);
        windows.reverse();
        assert_eq!(ids(match_windows(&entries, &windows)), [Some(4)]);
    }

    #[test]
    fn the_identity_value_is_exact_and_case_sensitive_in_the_saved_field() {
        let windows = [open(1, 0, "firefox", None)];
        for unmatched in [
            entry(IdentityField::WmClass, "Firefox", None),
            entry(IdentityField::WmClass, "fire*", None),
            entry(IdentityField::AppId, "firefox", None),
            entry(IdentityField::Any, "firefox", None),
        ] {
            assert_eq!(ids(match_windows(&[unmatched], &windows)), [None]);
        }
        let bundle = OpenWindow {
            identity: ApplicationIdentity::default().with_bundle_id("org.mozilla.firefox"),
            ..open(2, 0, "", None)
        };
        let saved = entry(IdentityField::BundleId, "org.mozilla.firefox", None);
        assert_eq!(ids(match_windows(&[saved], &[bundle])), [Some(2)]);
    }

    #[test]
    fn a_title_pattern_picks_among_windows_of_the_application_and_needs_a_title() {
        let entries = [
            entry(IdentityField::WmClass, "firefox", Some("*Mail*")),
            entry(IdentityField::WmClass, "firefox", None),
        ];
        let windows = [
            open(1, 0, "firefox", None),
            open(2, 1, "firefox", Some("News")),
            open(3, 2, "firefox", Some("Inbox - Mail")),
        ];
        assert_eq!(ids(match_windows(&entries, &windows)), [Some(3), Some(1)]);
        let untitled = [open(1, 0, "firefox", None)];
        assert_eq!(ids(match_windows(&entries[..1], &untitled)), [None]);
    }
}

mod planner {
    use std::sync::Arc;

    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{IdentityField, OutputId, OutputKey, Session, WorkspaceId};
    use tessera_core::observed::{Observed, Window, WindowMembership, Workspace};
    use tessera_core::saved_session::{
        AppKey, EntryPlan, PlacementStep, RelativeRect, RestoreOutcome, SessionEntry,
        SlotPlacement, WindowStateFlags, WorkspacePlacement, plan_entry,
    };

    /// Two outputs, two workspaces, and two tiled windows on output 0, workspace 0.
    fn desktop() -> Session {
        let mut session = Session::default();
        session.set_work_area(OutputId::new(0), Rect::new(0, 0, 1000, 800).unwrap());
        session.set_work_area(OutputId::new(1), Rect::new(1000, 0, 2000, 1000).unwrap());
        session.workspaces = vec![
            Workspace {
                id: WorkspaceId::new(0),
                name: "Main".into(),
            },
            Workspace {
                id: WorkspaceId::new(1),
                name: "Mail".into(),
            },
        ];
        for id in [1, 2] {
            let mut window = Window::new(WindowId::new(id), OutputId::new(0), WorkspaceId::new(0));
            window.observed.identity.class = Arc::from("XTerm");
            session.windows.insert(window.id(), window);
        }
        session
            .areas
            .entry((WorkspaceId::new(0), OutputId::new(0)))
            .or_default()
            .rank = vec![WindowId::new(1), WindowId::new(2)];
        session
    }

    fn entry(output: &str, workspace: Option<u32>, slot: SlotPlacement) -> SessionEntry {
        SessionEntry {
            app: AppKey {
                field: IdentityField::WmClass,
                value: "XTerm".into(),
            },
            title_pattern: None,
            output: OutputKey::new(output),
            workspace: workspace.map(|index| WorkspacePlacement {
                index,
                name: String::new(),
            }),
            slot,
            state: WindowStateFlags::default(),
        }
    }

    fn plan(session: &Session, id: u64, entry: &SessionEntry, workspace_moves: bool) -> EntryPlan {
        plan_entry(
            entry,
            &session.windows[&WindowId::new(id)],
            session,
            workspace_moves,
        )
    }

    #[test]
    fn a_single_changed_platform_flag_needs_a_state_step() {
        let mut session = desktop();
        session
            .window_mut(WindowId::new(1))
            .unwrap()
            .observed
            .maximized = Observed::Known(false);
        let mut saved = entry("output-0", None, SlotPlacement::Tiled { order: 0 });
        saved.state.maximized = Some(true);
        assert_eq!(
            plan(&session, 1, &saved, true).steps,
            [PlacementStep::SetState(saved.state)]
        );
    }

    #[test]
    fn reordering_on_the_same_output_still_needs_a_slot_step() {
        let saved = entry("output-0", None, SlotPlacement::Tiled { order: 1 });
        assert_eq!(
            plan(&desktop(), 1, &saved, true).steps,
            [PlacementStep::SlotOrder(1)]
        );
    }

    #[test]
    fn a_window_already_where_it_was_saved_needs_no_step() {
        let session = desktop();
        let saved = entry("output-0", Some(0), SlotPlacement::Tiled { order: 1 });
        assert_eq!(
            plan(&session, 2, &saved, true),
            EntryPlan {
                steps: vec![],
                outcome: RestoreOutcome::AlreadyPlaced,
            }
        );
    }

    #[test]
    fn a_tiled_entry_moves_the_window_to_its_output_workspace_and_slot() {
        let session = desktop();
        let saved = entry("output-1", Some(1), SlotPlacement::Tiled { order: 0 });
        assert_eq!(
            plan(&session, 1, &saved, true),
            EntryPlan {
                steps: vec![
                    PlacementStep::MoveToOutput(OutputId::new(1)),
                    PlacementStep::MoveToWorkspace(WorkspaceId::new(1)),
                    PlacementStep::SlotOrder(0),
                ],
                outcome: RestoreOutcome::Placed,
            }
        );
        let reordered = entry("output-0", Some(0), SlotPlacement::Tiled { order: 0 });
        assert_eq!(
            plan(&session, 2, &reordered, true).steps,
            [PlacementStep::SlotOrder(0)]
        );
    }

    #[test]
    fn a_floating_entry_floats_the_window_at_its_frame_in_the_target_work_area() {
        let session = desktop();
        let saved = entry(
            "output-1",
            None,
            SlotPlacement::Floating {
                frame: Some(RelativeRect {
                    x: 1000,
                    y: 2000,
                    width: 5000,
                    height: 4000,
                }),
            },
        );
        assert_eq!(
            plan(&session, 1, &saved, true).steps,
            [
                PlacementStep::MoveToOutput(OutputId::new(1)),
                PlacementStep::SetFloating(true),
                PlacementStep::Frame(Rect::new(1200, 200, 1000, 400).unwrap()),
            ]
        );
        let mut floating = desktop();
        let window = floating.windows.get_mut(&WindowId::new(1)).unwrap();
        window.model.set_user_float(true);
        window.observed.output = OutputId::new(1);
        window.observed.frame = Rect::new(1200, 200, 1000, 400);
        assert_eq!(
            plan(&floating, 1, &saved, true).outcome,
            RestoreOutcome::AlreadyPlaced
        );
    }

    #[test]
    fn a_floating_window_that_did_not_move_is_already_placed() {
        let mut session = desktop();
        session.set_work_area(OutputId::new(1), Rect::new(1000, 0, 1920, 1040).unwrap());
        let window = session.windows.get_mut(&WindowId::new(1)).unwrap();
        window.model.set_user_float(true);
        window.observed.output = OutputId::new(1);
        window.observed.frame = Rect::new(1201, 101, 643, 421);
        let area = session.output_work_area(OutputId::new(1)).unwrap();
        let frame = Some(RelativeRect::of(
            Rect::new(1201, 101, 643, 421).unwrap(),
            area,
        ));
        let saved = entry("output-1", None, SlotPlacement::Floating { frame });
        assert_eq!(
            plan(&session, 1, &saved, true),
            EntryPlan {
                steps: vec![],
                outcome: RestoreOutcome::AlreadyPlaced,
            }
        );
    }

    #[test]
    fn a_floating_entry_without_a_frame_only_floats_the_window() {
        let session = desktop();
        let saved = entry("output-0", None, SlotPlacement::Floating { frame: None });
        assert_eq!(
            plan(&session, 1, &saved, true).steps,
            [PlacementStep::SetFloating(true)]
        );
    }

    #[test]
    fn a_tiled_entry_tiles_a_floating_window() {
        let mut session = desktop();
        session
            .windows
            .get_mut(&WindowId::new(2))
            .unwrap()
            .model
            .set_user_float(true);
        let saved = entry("output-0", None, SlotPlacement::Tiled { order: 1 });
        assert_eq!(
            plan(&session, 2, &saved, true).steps,
            [
                PlacementStep::SetFloating(false),
                PlacementStep::SlotOrder(1)
            ]
        );
    }

    #[test]
    fn a_missing_output_falls_back_to_the_primary_output_and_is_reported() {
        let session = desktop();
        let saved = entry("monitor:gone", None, SlotPlacement::Tiled { order: 0 });
        assert_eq!(
            plan(&session, 1, &saved, true),
            EntryPlan {
                steps: vec![],
                outcome: RestoreOutcome::OutputMissing {
                    fallback: Some(OutputKey::new("output-0")),
                },
            }
        );
        let empty = {
            let mut session = desktop();
            session.outputs.clear();
            session
        };
        assert_eq!(
            plan(&empty, 1, &saved, true).outcome,
            RestoreOutcome::OutputMissing { fallback: None }
        );
    }

    #[test]
    fn a_saved_workspace_without_workspace_moves_is_reported_and_the_rest_still_applies() {
        let session = desktop();
        let saved = entry("output-1", Some(1), SlotPlacement::Tiled { order: 0 });
        assert_eq!(
            plan(&session, 1, &saved, false),
            EntryPlan {
                steps: vec![
                    PlacementStep::MoveToOutput(OutputId::new(1)),
                    PlacementStep::SlotOrder(0),
                ],
                outcome: RestoreOutcome::WorkspaceUnsupported,
            }
        );
    }

    #[test]
    fn a_window_state_unknown_on_either_side_is_not_restored() {
        use tessera_core::observed::Unobserved;
        let mut session = desktop();
        let mut saved = entry("output-0", None, SlotPlacement::Floating { frame: None });
        saved.state.maximized = Some(true);
        let window = session.windows.get_mut(&WindowId::new(1)).unwrap();
        window.model.set_user_float(true);
        window.observed.maximized = Observed::Unknown(Unobserved::Unread);
        assert_eq!(
            plan(&session, 1, &saved, true).outcome,
            RestoreOutcome::AlreadyPlaced
        );
        saved.state.maximized = None;
        let window = session.windows.get_mut(&WindowId::new(1)).unwrap();
        window.observed.maximized = Observed::Known(true);
        assert_eq!(
            plan(&session, 1, &saved, true).outcome,
            RestoreOutcome::AlreadyPlaced
        );
    }

    #[test]
    fn saved_state_flags_that_differ_from_the_window_are_set() {
        let mut session = desktop();
        let mut saved = entry("output-0", None, SlotPlacement::Floating { frame: None });
        saved.state = WindowStateFlags {
            maximized: Some(true),
            fullscreen: Some(false),
            sticky: true,
        };
        let window = session.windows.get_mut(&WindowId::new(1)).unwrap();
        window.model.set_user_float(true);
        assert_eq!(
            plan(&session, 1, &saved, true).steps,
            [PlacementStep::SetState(saved.state)]
        );
        let window = session.windows.get_mut(&WindowId::new(1)).unwrap();
        window.observed.maximized = Observed::Known(true);
        window.observed.membership = WindowMembership::All;
        assert_eq!(
            plan(&session, 1, &saved, true).outcome,
            RestoreOutcome::AlreadyPlaced
        );
    }
}

mod run {
    use std::time::Duration;

    use tessera_core::layout::WindowId;
    use tessera_core::model::{ApplicationIdentity, IdentityField, OutputKey};
    use tessera_core::saved_session::{
        APP_WINDOW_TIMEOUT, AppKey, OpenWindow, RESTORE_TIMEOUT, RestoreOutcome, RestoreRun,
        SessionEntry, SlotPlacement, WindowStateFlags,
    };

    fn key(class: &str) -> AppKey {
        AppKey {
            field: IdentityField::WmClass,
            value: class.into(),
        }
    }

    fn entry(class: &str) -> SessionEntry {
        SessionEntry {
            app: key(class),
            title_pattern: None,
            output: OutputKey::new("output-0"),
            workspace: None,
            slot: SlotPlacement::Tiled { order: 0 },
            state: WindowStateFlags::default(),
        }
    }

    fn open(id: u64, class: &str) -> OpenWindow {
        OpenWindow {
            id: WindowId::new(id),
            stacking: 0,
            identity: ApplicationIdentity::default().with_wm_class(class),
            title: None,
        }
    }

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn legacy_desktop_detection_considers_every_window_of_only_that_app() {
        use tessera_core::saved_session::{SavedSession, SessionName};
        let mut panel = entry("Panel");
        panel.state.sticky = true;
        panel.slot = SlotPlacement::Floating { frame: None };
        let app = panel.app.clone();
        let mut saved = SavedSession {
            version: 1,
            name: SessionName::new("desk").unwrap(),
            saved_at_unix: 0,
            entries: vec![panel.clone(), entry("Editor")],
        };
        assert!(saved.may_be_desktop_part(&app));
        saved.version = 2;
        assert!(!saved.may_be_desktop_part(&app));
        saved.version = 1;
        panel.state.sticky = false;
        saved.entries.push(panel);
        assert!(!saved.may_be_desktop_part(&app));
        saved.entries[1].state.sticky = true;
        assert!(!saved.may_be_desktop_part(&saved.entries[1].app));
    }

    #[test]
    fn expiration_preserves_the_completed_entry_and_its_result() {
        let saved = entry("XTerm");
        let mut run = RestoreRun::new(vec![saved.clone()]);
        assert_eq!(run.entries(), &[saved]);
        run.claim(&[open(1, "XTerm")]);
        run.confirm(0, RestoreOutcome::Placed);
        run.expire(RESTORE_TIMEOUT);
        assert_eq!(run.report().unwrap().outcomes, [RestoreOutcome::Placed]);
    }

    #[test]
    fn unsupported_launcher_cannot_report_a_successful_launch() {
        use tessera_core::saved_session::{
            LaunchError, LaunchHandle, Launcher, UnsupportedLauncher,
        };
        assert_eq!(
            UnsupportedLauncher.launch(&LaunchHandle::Command(vec!["editor".into()])),
            Err(LaunchError::Unsupported)
        );
    }

    #[test]
    fn working_set_cancel_keeps_results_and_counts_only_placements() {
        let mut run = RestoreRun::new(vec![entry("A"), entry("B"), entry("C")]);
        run.claim(&[open(1, "A"), open(2, "B")]);
        assert_eq!(run.progress(), (0, 3, Some((0, true))));
        run.confirm(0, RestoreOutcome::AlreadyPlaced);
        run.confirm(1, RestoreOutcome::OutputMissing { fallback: None });
        assert_eq!(run.progress(), (1, 3, Some((2, false))));
        run.cancel(RestoreOutcome::Canceled);
        assert_eq!(
            run.report().unwrap().outcomes,
            [
                RestoreOutcome::AlreadyPlaced,
                RestoreOutcome::OutputMissing { fallback: None },
                RestoreOutcome::Canceled
            ]
        );
        assert!(run.claim(&[open(3, "C")]).is_empty());
        assert!(run.placing().is_empty());
    }

    #[test]
    fn the_timeouts_are_twenty_seconds_per_application_and_a_minute_in_all() {
        assert_eq!(APP_WINDOW_TIMEOUT, secs(20));
        assert_eq!(RESTORE_TIMEOUT, secs(60));
    }

    #[test]
    fn the_same_executable_does_not_override_a_saved_class() {
        let mut run = RestoreRun::new(vec![entry("Start")]);
        let mut start = open(1, "Start");
        start.identity = start.identity.with_process_name("soffice");
        let mut writer = open(1, "Writer");
        writer.identity = writer.identity.with_process_name("soffice");
        assert_eq!(run.claim(&[start]), [(0, WindowId::new(1))]);
        run.claim(&[writer]);
        assert!(run.placing().is_empty());
    }

    #[test]
    fn a_reused_number_cannot_finish_another_applications_placement() {
        let mut run = RestoreRun::new(vec![entry("XTerm")]);
        assert_eq!(run.claim(&[open(1, "XTerm")]), [(0, WindowId::new(1))]);
        run.claim(&[open(1, "Editor")]);
        assert!(run.placing().is_empty());
    }

    #[test]
    fn open_windows_are_claimed_once_and_confirmed_entries_make_the_report() {
        let mut run = RestoreRun::new(vec![entry("XTerm"), entry("XTerm")]);
        let claimed = run.claim(&[open(1, "XTerm")]);
        assert_eq!(claimed, [(0, WindowId::new(1))]);
        // A claimed window is not offered to the next entry of its application.
        assert_eq!(run.claim(&[open(1, "XTerm")]), []);
        assert_eq!(run.unmatched_apps(), [key("XTerm")]);
        run.launch_failed(&key("XTerm"), RestoreOutcome::NotLaunchable);
        assert_eq!(run.report(), None);
        run.confirm(0, RestoreOutcome::Placed);
        let report = run.report().expect("every entry has its outcome");
        assert_eq!(
            report.outcomes,
            [RestoreOutcome::Placed, RestoreOutcome::NotLaunchable]
        );
    }

    #[test]
    fn a_launched_application_is_asked_for_once_and_its_windows_are_launched_and_placed() {
        let mut run = RestoreRun::new(vec![entry("firefox"), entry("firefox")]);
        assert_eq!(run.claim(&[]), []);
        assert_eq!(run.unmatched_apps(), [key("firefox")]);
        run.launched(&key("firefox"), secs(0));
        assert_eq!(run.unmatched_apps(), []);
        assert_eq!(
            run.claim(&[open(4, "firefox"), open(5, "firefox")]),
            [(0, WindowId::new(4)), (1, WindowId::new(5))]
        );
        assert_eq!(
            run.placing(),
            [(0, WindowId::new(4)), (1, WindowId::new(5))]
        );
        run.confirm(0, RestoreOutcome::Placed);
        run.confirm(1, RestoreOutcome::AlreadyPlaced);
        assert_eq!(
            run.report().unwrap().outcomes,
            [
                RestoreOutcome::LaunchedAndPlaced,
                RestoreOutcome::LaunchedAndPlaced
            ]
        );
    }

    #[test]
    fn a_launched_application_without_a_window_times_out_after_its_own_timeout() {
        let mut run = RestoreRun::new(vec![entry("XTerm"), entry("firefox")]);
        run.launched(&key("XTerm"), secs(0));
        run.launched(&key("firefox"), secs(5));
        assert_eq!(run.next_deadline(), Some(secs(20)));
        run.expire(secs(20) - Duration::from_millis(1));
        assert_eq!(run.report(), None);
        run.expire(secs(20));
        assert_eq!(run.next_deadline(), Some(secs(25)));
        run.claim(&[open(2, "firefox")]);
        run.confirm(1, RestoreOutcome::Placed);
        let report = run.report().unwrap();
        assert_eq!(
            report.outcomes,
            [RestoreOutcome::TimedOut, RestoreOutcome::LaunchedAndPlaced]
        );
        assert!(!report.is_complete());
    }

    #[test]
    fn the_whole_restore_ends_at_its_deadline_and_unconfirmed_windows_time_out() {
        let mut run = RestoreRun::new(vec![entry("XTerm"), entry("Gimp")]);
        run.claim(&[open(1, "XTerm")]);
        run.launched(&key("Gimp"), secs(50));
        assert_eq!(run.next_deadline(), Some(secs(60)));
        run.expire(secs(60));
        assert_eq!(
            run.report().unwrap().outcomes,
            [RestoreOutcome::TimedOut, RestoreOutcome::TimedOut]
        );
        assert_eq!(run.next_deadline(), None);
    }

    #[test]
    fn a_failed_step_ends_its_entry_and_a_late_confirmation_does_not_change_it() {
        let mut run = RestoreRun::new(vec![entry("XTerm")]);
        run.claim(&[open(1, "XTerm")]);
        let failed = RestoreOutcome::Failed {
            error: "error-app-command-unsupported".into(),
        };
        run.confirm(0, failed.clone());
        run.confirm(0, RestoreOutcome::Placed);
        assert_eq!(run.placing(), []);
        assert_eq!(run.report().unwrap().outcomes, [failed]);
    }

    #[test]
    fn a_window_that_is_given_up_has_two_seconds_to_land_and_then_fails() {
        let mut run = RestoreRun::new(vec![entry("Slow"), entry("Stuck")]);
        run.claim(&[open(1, "Slow"), open(2, "Stuck")]);
        run.give_up(0, secs(1), "error-x");
        run.give_up(1, secs(1), "error-x");
        assert_eq!(run.next_deadline(), Some(secs(3)));

        run.confirm(0, RestoreOutcome::Placed);
        run.give_up(1, secs(3) - Duration::from_millis(1), "error-x");
        assert_eq!(run.placing(), [(1, WindowId::new(2))]);
        run.give_up(1, secs(3), "error-x");

        assert_eq!(
            run.report().unwrap().outcomes,
            [
                RestoreOutcome::Placed,
                RestoreOutcome::Failed {
                    error: "error-x".into()
                }
            ]
        );
    }

    #[test]
    fn a_new_step_starts_the_wait_again() {
        let mut run = RestoreRun::new(vec![entry("XTerm")]);
        run.claim(&[open(1, "XTerm")]);
        run.give_up(0, secs(1), "error-x");
        run.ask(0);
        assert_eq!(run.next_deadline(), Some(RESTORE_TIMEOUT));
        run.give_up(0, secs(4), "error-x");
        assert!(run.report().is_none());
    }

    #[test]
    fn a_cancelled_restore_ends_only_the_unfinished_entries() {
        let mut run = RestoreRun::new(vec![entry("XTerm"), entry("Gimp")]);
        run.claim(&[open(1, "XTerm")]);
        run.confirm(0, RestoreOutcome::Placed);
        run.launched(&key("Gimp"), secs(1));
        let cancelled = RestoreOutcome::Failed {
            error: "error-pro-required".into(),
        };
        run.cancel(cancelled.clone());
        assert_eq!(
            run.report().unwrap().outcomes,
            [RestoreOutcome::Placed, cancelled]
        );
        assert_eq!(run.next_deadline(), None);
    }
}

mod relative_frame {
    use tessera_core::geometry::Rect;
    use tessera_core::saved_session::RelativeRect;

    /// The work areas of common monitors at common scales, each at the origin and beside or above
    /// another monitor, with a bar of the desktop at the top.
    fn work_areas() -> Vec<Rect> {
        let mut areas = Vec::new();
        for (width, height) in [
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3440, 1440),
            (3840, 2160),
            (1080, 1920),
            (7680, 4320),
        ] {
            for scale in [100, 125, 150, 175, 200] {
                let (width, height) = (width * 100 / scale, height * 100 / scale);
                for (x, y) in [(0, 0), (0, 27), (1920, 0), (-1707, -961)] {
                    areas.push(Rect::new(x, y, width, height - 27).unwrap());
                }
            }
        }
        areas
    }

    /// Frames at odd places and of odd sizes, also partly outside of `area`.
    fn frames(area: Rect) -> impl Iterator<Item = Rect> {
        let (across, down) = (area.width() as i32, area.height() as i32);
        let places = (-201..across)
            .step_by(97)
            .zip((-101..down).step_by(37).cycle());
        places.enumerate().map(move |(n, (x, y))| {
            let n = n as u32;
            Rect::new(area.x() + x, area.y() + y, 1 + n * 61, 1 + n * 43).unwrap()
        })
    }

    #[test]
    fn offsets_follow_the_work_area_and_saturate_on_the_correct_side() {
        let area = Rect::new(-1000, 100, 1000, 800).unwrap();
        let frame = Rect::new(-900, 200, 400, 300).unwrap();
        assert_eq!(RelativeRect::of(frame, area).within(area), Some(frame));
        let far = Rect::new(-500_000, 500_000, 1, 1).unwrap();
        let tiny = Rect::new(0, 0, 1, 1).unwrap();
        let relative = RelativeRect::of(far, tiny);
        assert_eq!((relative.x, relative.y), (i32::MIN, i32::MAX));
    }

    #[test]
    fn a_frame_stays_on_its_pixel_through_fifty_saves_and_restores() {
        for area in work_areas() {
            for frame in frames(area) {
                let mut now = frame;
                for round in 1..=50 {
                    let back = RelativeRect::of(now, area).within(area);
                    assert_eq!(back, Some(frame), "round {round} in {area:?}");
                    now = back.unwrap();
                }
            }
        }
    }

    /// The files of before hold parts that were rounded towards zero, and were read the same way.
    #[test]
    fn a_file_of_before_opens_at_its_place_or_one_pixel_nearer_to_the_true_one() {
        let saved = |offset: i32, length: u32| i64::from(offset) * 10_000 / i64::from(length);
        let read = |part: i64, length: u32| (part * i64::from(length) / 10_000) as i32;
        for area in work_areas() {
            for frame in frames(area) {
                let true_place = [
                    (frame.x() - area.x(), area.width()),
                    (frame.y() - area.y(), area.height()),
                    (frame.width() as i32, area.width()),
                    (frame.height() as i32, area.height()),
                ];
                let [x, y, width, height] =
                    true_place.map(|(offset, length)| saved(offset, length));
                let opened = RelativeRect {
                    x: x as i32,
                    y: y as i32,
                    width: width as u32,
                    height: height as u32,
                }
                .within(area)
                .unwrap();
                let opened = [
                    opened.x() - area.x(),
                    opened.y() - area.y(),
                    opened.width() as i32,
                    opened.height() as i32,
                ];
                for ((part, (truth, length)), now) in [x, y, width, height]
                    .into_iter()
                    .zip(true_place)
                    .zip(opened)
                {
                    let before = read(part, length);
                    assert!(
                        now == before
                            || (now - before).abs() == 1
                                && (now - truth).abs() < (before - truth).abs(),
                        "true {truth}, before {before}, now {now} of {length}"
                    );
                }
            }
        }
    }
}
