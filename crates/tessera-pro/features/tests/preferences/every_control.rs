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
    super::registered();
    let mut desk = Desk::public("layouts: [tall, wide]\n", Platform::Linux);
    desk.access = if licensed { pro } else { free };
    desk.extensions = || {
        Extensions::none()
            .with_mcp_listener(|_| {
                Box::new(tessera_app_test_support::FakeMcpListener::observing(
                    tessera_ui::preferences::McpListenerState::Running,
                ))
            })
            .with_mcp_tools(tessera_pro::mcp::tool_rows())
            .with_sections(&preferences::SECTIONS, preferences::pages())
            .with_sync_folder(tessera_pro::sync_folder::open)
            .with_pages(preferences::pages::ProPages)
            .with_license(FakeLicense(free()))
    };
    desk.present = |model| {
        let status = if model.custom_layouts == tessera_ui::extension::FeatureGate::Available {
            ProStatus::Licensed { holder: None }
        } else {
            ProStatus::Free(FreeReason::Absent)
        };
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
            d.exercise(license::SECTION,|b|{
                b.license_answer=answer.clone();
                if held {
                    press(b,license::deactivate_id(&page));
                    press(b,license::deactivate_confirm_id(&page));
                    assert!(matches!(b.sent.last(),Some((PreferencesChange::DeactivateSeat,_))));
                } else {
                    b.edit(&(license::key_field_id(&page),Edit::Text("fixture".into())));
                    press(b,license::activate_id(&page));
                    assert!(matches!(b.sent.last(),Some((PreferencesChange::ActivateLicense(text),_)) if text=="fixture"));
                }
                assert_eq!(b.tree().get(&license::key_field_id(&page)).is_some(),held==answer.is_ok());
                if answer.is_err(){assert!(b.tree().get(&license::reason_id(&page)).is_some(),"license refusal");}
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
