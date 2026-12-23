// SPDX-License-Identifier: Elastic-2.0
//! The state of the Profiles page the session fills, and the choice the page sends back.

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::pro;
use tessera_pro::preferences::profiles::SECTION;
use tessera_pro::preferences::profiles_pane::{ProfileChange, ProfilesPaneModel};
use tessera_ui::extension::{FeatureGate, contributed_change, page_state};

use crate::session::session_with_access;

const PROFILES: &str = "\
profiles:
  - name: docked
    priority: 10
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
      window-margins: false
  - name: broken
    priority: 500
";

fn choose(session: &mut App, name: &str) -> tessera_app::AppError {
    let change = contributed_change(SECTION, &ProfileChange::Use(Some(name.to_owned())), false);
    session
        .handle(Input::Preferences(change))
        .result
        .expect_err("the choice is refused")
}

#[test]
fn the_page_lists_each_profile_with_what_it_changes_and_the_refused_ones() {
    let (_dir, session) = session_with_access(PROFILES, pro());
    let model = page_state::<ProfilesPaneModel>(&preferences_model(&session), SECTION);
    assert_eq!(model.rows.len(), 2);
    assert_eq!(model.rows[0].name, "docked", "{:?}", model.rows[0].error);
    assert_eq!(model.rows[0].priority, 10, "{:?}", model.rows[0].error);
    assert_eq!(
        model.rows[0].changes,
        ["window-margins", "window-margin-size"]
    );
    assert_eq!(model.rows[0].error, None);
    assert_eq!(model.rows[1].name, "broken");
    assert!(model.rows[1].error.is_some());
    assert_eq!(model.active, None);
    assert!(!model.manual);
}

#[test]
fn without_pro_or_for_an_unknown_name_the_choice_is_refused() {
    let (_dir, mut session) =
        session_with_access(PROFILES, tessera_app::uniform_state(FeatureGate::Locked));
    assert_eq!(
        choose(&mut session, "docked").message_id(),
        tessera_i18n::ids::ERROR_PRO_REQUIRED
    );
    let (_dir, mut session) = session_with_access(PROFILES, pro());
    assert_eq!(
        choose(&mut session, "absent").message_id(),
        tessera_i18n::ids::ERROR_PROFILE_NOT_FOUND
    );
    assert_eq!(session.active_profile(), None);
}

#[test]
fn profiles_save_preserves_manual_identity_and_base_until_delete() {
    use tessera_app::PageHost;
    use tessera_config::ProfileEdit;
    let (_dir, mut session) = session_with_access(PROFILES, pro());
    session.install_context_profiles(Box::new(tessera_pro::profiles::ProfileFollower::new(
        std::sync::Arc::new(tessera_pro::profiles::SystemWallClock),
        None,
    )));
    PageHost::use_profile(&mut session, Some("docked")).unwrap();
    let rev = session.profile_facts().revision;
    session
        .save_profiles(
            &rev,
            &ProfileEdit::Save {
                index: Some(0),
                fields: serde_json::json!({"name":"desk"}),
            },
        )
        .unwrap();
    assert_eq!(session.manual_profile().unwrap().as_str(), "desk");
    assert_eq!(session.active_profile().unwrap().as_str(), "desk");
    let rev = session.profile_facts().revision;
    session
        .save_profiles(&rev, &ProfileEdit::Delete { index: 0 })
        .unwrap();
    assert!(session.manual_profile().is_none());
}
#[test]
fn profiles_refuse_stale_and_unwritable_file_without_mutating_session() {
    use tessera_app::PageHost;
    let (dir, mut session) = session_with_access(PROFILES, pro());
    let path = dir.path().join("tessera.yml");
    let rev = session.profile_facts().revision;
    let other = PROFILES.replace("docked", "remote");
    std::fs::write(&path, &other).unwrap();
    let delete = tessera_config::ProfileEdit::Delete { index: 0 };
    assert!(session.save_profiles(&rev, &delete).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), other);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(session.save_profiles(&rev, &delete).is_err());
    assert_eq!(session.config().profiles().0[0].name.as_str(), "docked");
}
