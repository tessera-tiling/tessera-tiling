// SPDX-License-Identifier: Elastic-2.0
//! The contributed pages in the same window as the public control walk.
use tessera_app::Extensions;
use tessera_app_test_support::control_walk::{Bench, Desk, Fault, walk_page};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::{free, pro};
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::{self, pro as license};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{ChangeFailure, Platform, PreferencesChange};

fn desk(licensed: bool) -> Desk {
    tessera_pro::i18n::register();
    super::registered();
    let mut desk = Desk::public("layouts: [tall, wide]\n", Platform::Linux);
    desk.configuration = r#"layouts: [tall, wide]
profiles:
  - name: evening
    when:
      time: { days: [mon], from: "18:00", to: "23:00" }
    set:
      window-margin-size: 12
  - name: morning
    when:
      time: { days: [mon], from: "08:00", to: "10:00" }
    set:
      window-margin-size: 9
"#;
    desk.access = if licensed { pro } else { free };
    desk.extensions = || {
        Extensions::none()
            .with_mcp_listener(|_| {
                Box::new(tessera_app_test_support::FakeMcpListener::observing(
                    tessera_ui::preferences::McpListenerState::Running,
                ))
            })
            .with_mcp_tools(tessera_pro::mcp::tool_rows())
            .with_context_profiles(|_| {
                use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
                use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
                let clock = std::sync::Arc::new(FakeWallClock::default());
                clock.set(Fact::Known(LocalTime {
                    day: Weekday::Mon,
                    minute: LocalMinute::from_hm(19, 0).unwrap(),
                }));
                Box::new(FakeContextProfiles::new(clock))
            })
            .with_sections(&preferences::SECTIONS, preferences::pages())
            .with_sync_folder(tessera_pro::sync_folder::open)
            .with_tray(preferences::window_sessions_tray::WindowSessionsTray)
            .with_pages(preferences::pages::ProPages)
            .with_license(FakeLicense(free()))
    };
    desk.present = |model| {
        let status = if model
            .features
            .shows(Some(tessera_ui::extension::Feature::CUSTOM_LAYOUTS))
        {
            ProStatus::Licensed { holder: None }
        } else {
            ProStatus::Free(FreeReason::Absent)
        };
        tessera_ui::extension::set_page_state(
            model,
            preferences::agents::SECTION,
            &preferences::agents_pane::AgentsPaneModel {
                program: "fixture-client".into(),
            },
        );
        preferences::set_access(model, &FeatureAccess::offered(status));
    };
    desk
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn press(b: &mut Bench, id: NodeId) {
    assert!(b.tree().get(&id).is_some_and(|n| n.enabled), "{id}");
    b.edit(&(id, Edit::Press));
}

#[test]
fn license_answers() {
    let page = license::page_id(&content());
    for held in [false, true] {
        let d = desk(held);
        d.exercise(license::SECTION, Bench::check_window_states);
        let found = walk_page(d, license::SECTION);
        assert!(found.faults.is_empty(), "license: {:?}", found.faults);
        for answer in [
            Ok(if held { free() } else { pro() }),
            Err(ChangeFailure::Rejected("refused".into())),
            Err(ChangeFailure::NoAnswer("offline".into())),
        ] {
            d.exercise(license::SECTION, |b| {
                b.license_answer = answer.clone();
                if held {
                    let count = b.sent.len();
                    press(b, license::deactivate_id(&page));
                    assert_eq!(count, b.sent.len(), "release before confirmation");
                    press(b, license::deactivate_confirm_id(&page));
                    assert!(matches!(
                        b.sent.last(),
                        Some((PreferencesChange::DeactivateSeat, _))
                    ));
                } else {
                    b.edit(&(license::key_field_id(&page), Edit::Text("fixture".into())));
                    press(b, license::activate_id(&page));
                    let Some((PreferencesChange::ActivateLicense(text), _)) = b.sent.last() else {
                        panic!("activation missing")
                    };
                    assert_eq!(text, "fixture");
                }
                assert_eq!(
                    b.tree().get(&license::key_field_id(&page)).is_some(),
                    held == answer.is_ok()
                );
                if answer.is_err() {
                    assert!(
                        b.tree().get(&license::reason_id(&page)).is_some(),
                        "license refusal"
                    );
                }
            });
        }
    }
}

fn check(section: tessera_ui::preferences::navigation::SectionId) {
    desk(true).exercise(section, Bench::check_window_states);
    let found = walk_page(desk(true), section);
    assert!(found.faults.is_empty(), "{section:?}: {:?}", found.faults);
}

#[test]
fn folder_sync() {
    use preferences::sync;
    check(sync::SECTION);
    desk(true).exercise(sync::SECTION, |b| {
        let page = sync::page_id(&content());
        press(b, sync::choose_id(&page));
        let state = sync::state(&b.model());
        assert!(
            state.enabled && state.folder.unwrap().ends_with("walk-sync"),
            "choose folder"
        );
        press(b, sync::now_id(&page));
        let (change, answer) = b.sent.last().unwrap();
        assert_eq!(
            tessera_ui::extension::contributed_of::<preferences::sync_pane::SyncChange>(
                change,
                sync::SECTION
            ),
            Some(preferences::sync_pane::SyncChange::Now)
        );
        assert!(answer.is_ok(), "{answer:?}");
        press(b, sync::disable_id(&page));
        assert!(!sync::state(&b.model()).enabled, "disable sync");
    });
}

#[path = "agent_walk.rs"]
mod agents;

#[test]
fn sync_conflict_answers_close_the_notice() {
    use preferences::{
        sync,
        sync_pane::{SyncChange, SyncPaneModel},
        sync_state::{SyncEffect, SyncPageState},
    };
    use std::{cell::RefCell, rc::Rc};
    use tessera_ui::extension::{contributed_change, set_page_state};
    for take_remote in [false, true] {
        desk(true).exercise(sync::SECTION, |b| {
            let mut pane = SyncPaneModel {
                enabled: true,
                folder: Some("walk-sync".into()),
                conflicts: vec![tessera_app::SyncConflict {
                    key: "gaps.inner".into(),
                    label: "other".into(),
                    local: Some(8.into()),
                    remote: Some(12.into()),
                }],
                ..Default::default()
            };
            let model = Rc::new(RefCell::new(b.model()));
            set_page_state(&mut model.borrow_mut(), sync::SECTION, &pane);
            let read = model.clone();
            let mut state = SyncPageState::new(content(), Rc::new(move || read.borrow().clone()));
            let page = state.page_id();
            let notice = page.child("conflict-notice");
            assert!(state.tree().get(&notice).is_some());
            let id = sync::take_id(&page, "gaps.inner", take_remote);
            assert!(state.tree().get(&id).is_some_and(|n| n.enabled));
            let answer = SyncChange::Resolve {
                key: "gaps.inner".into(),
                take_remote,
            };
            assert_eq!(
                state.handle_event(&id, Edit::Press).unwrap(),
                vec![SyncEffect::Change(contributed_change(
                    sync::SECTION,
                    &answer,
                    false
                ))]
            );
            assert!(state.tree().get(&notice).is_some());
            pane.restored.push("layouts".into());
            set_page_state(&mut model.borrow_mut(), sync::SECTION, &pane);
            state.session_changed();
            let close = sync::close_restored_id(&page);
            assert!(state.tree().get(&close).is_some_and(|node| node.enabled));
            assert_eq!(
                state.handle_event(&close, Edit::Press).unwrap(),
                vec![SyncEffect::Change(contributed_change(
                    sync::SECTION,
                    &SyncChange::CloseRestored,
                    false
                ))]
            );
            pane.restored.clear();
            pane.conflicts.clear();
            set_page_state(&mut model.borrow_mut(), sync::SECTION, &pane);
            state.session_changed();
            assert!(state.tree().get(&close).is_none());
            assert!(state.tree().get(&notice).is_none());
            assert!(state.tree().get(&id).is_none());
        });
    }
}

#[test]
fn saved_windows() {
    use preferences::window_sessions as sessions;
    check(sessions::SECTION);
    desk(true).exercise(sessions::SECTION, |b| {
        let page = sessions::page_id(&content());
        let launch = !b.model().general.window_sessions_launch;
        b.edit(&(sessions::launch_id(&page), Edit::Toggle(launch)));
        assert_eq!(b.model().general.window_sessions_launch, launch);
        b.edit(&(sessions::launch_id(&page), Edit::Toggle(false)));
        let names = |b: &Bench| {
            sessions::state(&b.model())
                .sessions
                .into_iter()
                .map(|row| row.name)
                .collect::<Vec<_>>()
        };
        b.edit(&(sessions::name_field_id(&page), Edit::Text("work".into())));
        press(b, sessions::save_id(&page));
        assert_eq!(names(b), ["work"]);
        press(b, sessions::rename_id(&page, "work"));
        b.edit(&(
            sessions::rename_field_id(&page, "work"),
            Edit::Text("later".into()),
        ));
        press(b, sessions::rename_confirm_id(&page, "work"));
        assert_eq!(names(b), ["later"]);
        press(b, sessions::restore_id(&page, "later"));
        let state = sessions::state(&b.model());
        assert!(state.restoring || state.report.is_some(), "restore later");
        press(b, sessions::delete_id(&page, "later"));
        assert_eq!(names(b), ["later"]);
        press(b, sessions::delete_confirm_id(&page, "later"));
        assert!(names(b).is_empty(), "delete later");
    });
}

#[test]
fn profile_rules() {
    use preferences::{profiles, profiles_pane::ProfilesPaneModel};
    // A profile chosen by hand holds until a restart, so a new session is automatic again.
    let found = walk_page(desk(true), profiles::SECTION);
    let ended_by_restart = [
        (
            "page:profiles/automatic/row:automatic/control",
            Fault::NotSaved,
        ),
        (
            "page:profiles/list/card/profile:morning/use",
            Fault::NotInForce,
        ),
    ];
    assert_eq!(
        found.faults,
        ended_by_restart
            .map(|(control, fault)| (control.to_owned(), fault))
            .into()
    );
    desk(true).exercise(profiles::SECTION, |b| {
        let page = profiles::page_id(&content());
        let state = |b: &Bench| {
            tessera_ui::extension::page_state::<ProfilesPaneModel>(&b.model(), profiles::SECTION)
        };
        assert_eq!(state(b).active.as_deref(), Some("evening"));
        let file = b.saved();
        press(b, profiles::use_id(&page, "morning"));
        assert!(state(b).manual);
        assert_eq!(state(b).active.as_deref(), Some("morning"));
        b.edit(&(profiles::automatic_id(&page), Edit::Toggle(true)));
        assert!(!state(b).manual);
        press(b, profiles::open_config_id(&page));
        assert!(matches!(
            b.sent.last(),
            Some((PreferencesChange::OpenConfigFolder, Ok(())))
        ));
        assert_eq!(state(b).active.as_deref(), Some("evening"));
        assert_eq!(b.saved(), file, "a choice is not a setting");
    });
}

#[test]
fn free_build_offers_only_activation() {
    let free_desk = desk(false);
    free_desk.exercise(license::SECTION, |b| {
        let mut model = b.model();
        (free_desk.present)(&mut model);
        assert!(
            b.tree()
                .get(&license::key_field_id(&license::page_id(&content())))
                .is_some()
        );
        assert!(model.pages.is_empty());
        assert!(!b.has_tray_entries());
        let index = tessera_ui::build_search_index(&tessera_i18n::Localizer::with_locale("en"))
            .offered(&model);
        let mut hidden = 0;
        for page in preferences::SECTIONS {
            if page.id == license::SECTION {
                assert!(page.id.offered(&model));
                continue;
            }
            hidden += 1;
            assert!(!page.id.offered(&model), "{:?}", page.id);
            assert!(index.entries_for(page.id).is_empty(), "{:?}", page.id);
        }
        assert_eq!(hidden, 4);
        for command in model.shortcuts.command_accelerators.keys() {
            assert!(
                ![
                    "restore-session",
                    "use-profile",
                    "select-custom-layout",
                    "apply-preset",
                    "save-preset",
                    "sync-now"
                ]
                .iter()
                .any(|prefix| command.starts_with(prefix)),
                "{command}"
            );
        }
    });
}

#[test]
fn profile_editor_saves_reorders_and_confirms_deletion() {
    use preferences::{profiles, profiles_pane::ProfilesPaneModel};
    use tessera_ui::toolkit::component::NodeState;
    let page = profiles::page_id(&content());
    let list = page.child("list");
    let editor = page.keyed("sheet", "edit");
    let delete = page.keyed("sheet", "delete");
    let action = |index: usize, key| {
        list.child("card")
            .keyed("actions", index.to_string())
            .keyed(key, index.to_string())
    };
    let names = |b: &Bench| {
        tessera_ui::extension::page_state::<ProfilesPaneModel>(&b.model(), profiles::SECTION)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect::<Vec<_>>()
    };
    desk(true).with_restart(profiles::SECTION, |b, restart| {
        let original = names(b);
        let before = b.saved();
        press(b, list.child("new"));
        b.edit(&(editor.child("name"), Edit::Text("Walk desk".into())));
        let gap = editor.child("gap");
        let tree = b.tree();
        let (edit, expected) =
            tessera_app_test_support::control_walk::inputs(tree.get(&gap).unwrap())
                .pop()
                .unwrap();
        let expected = expected.unwrap();
        assert!(expected.parse::<u8>().is_ok_and(|value| value <= 100));
        b.edit(&(gap, edit));
        press(b, editor.child("preview"));
        assert_eq!(
            b.tree().get(&editor.child("preview")).unwrap().state,
            NodeState::Checked(true)
        );
        assert_eq!(b.saved(), before);
        press(b, editor.child("save"));
        let added = names(b);
        assert_eq!(added.len(), original.len() + 1);
        assert_eq!(names(&restart()), added);
        let index = added.iter().position(|name| name == "walk-desk").unwrap();
        let (direction, next) = if index == 0 {
            ("down", 1)
        } else {
            ("up", index - 1)
        };
        press(b, action(index, direction));
        let mut moved = added;
        moved.swap(index, next);
        assert_eq!(names(b), moved);
        assert_eq!(names(&restart()), moved);
        press(b, action(next, "edit"));
        assert_eq!(
            b.tree().get(&editor.child("gap")).unwrap().state,
            NodeState::Text(expected)
        );
        press(b, editor.child("delete"));
        press(b, delete.child("cancel"));
        assert_eq!(names(b), moved);
        press(b, editor.child("delete"));
        press(b, delete.child("confirm"));
        assert_eq!(names(b), original);
        assert_eq!(names(&restart()), original);
    });
}
