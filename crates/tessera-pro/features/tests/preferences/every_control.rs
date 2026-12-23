// SPDX-License-Identifier: Elastic-2.0
//! The contributed pages in the same window as the public control walk.
use tessera_app::Extensions;
use tessera_app_test_support::control_walk::{Bench, Desk, walk_page};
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
                    press(b, license::deactivate_id(&page));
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
        press(b, sync::disable_id(&page));
        assert!(!sync::state(&b.model()).enabled, "disable sync");
    });
}

#[test]
fn agents() {
    let found = walk_page(desk(true), preferences::agents::SECTION);
    assert!(found.faults.is_empty(), "agents: {:?}", found.faults);
    for id in tessera_ui::preferences::edit::ControlId::ALL {
        if id.id().starts_with("application.mcp-") {
            assert!(found.settings.contains(id.id()), "agents: {}", id.id());
        }
    }
}

#[test]
fn saved_windows() {
    use preferences::window_sessions as sessions;
    check(sessions::SECTION);
    desk(true).exercise(sessions::SECTION, |b| {
        let page = sessions::page_id(&content());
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
        press(b, sessions::delete_confirm_id(&page, "later"));
        assert!(names(b).is_empty(), "delete later");
    });
}

#[test]
fn profile_rules() {
    use preferences::{profiles, profiles_pane::ProfilesPaneModel};
    check(profiles::SECTION);
    desk(true).exercise(profiles::SECTION, |b| {
        let page = profiles::page_id(&content());
        let state = |b: &Bench| {
            tessera_ui::extension::page_state::<ProfilesPaneModel>(&b.model(), profiles::SECTION)
        };
        assert_eq!(state(b).active.as_deref(), Some("evening"));
        press(b, profiles::use_id(&page, "morning"));
        assert!(state(b).manual);
        assert_eq!(state(b).active.as_deref(), Some("morning"));
        b.edit(&(profiles::automatic_id(&page), Edit::Toggle(true)));
        assert!(!state(b).manual);
        assert_eq!(state(b).active.as_deref(), Some("evening"));
    });
}

#[test]
fn free_build_offers_only_activation() {
    desk(false).exercise(license::SECTION, |b| {
        let model = b.model();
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
