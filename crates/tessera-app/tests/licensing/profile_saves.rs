// SPDX-License-Identifier: GPL-3.0-or-later
//! What a configuration save writes while a context profile is in force: never
//! a value the profile projected. And the profile the tray chooses by hand.

use std::fs;
use std::sync::Arc;

use tessera_app::wiring::{App, Input, tray_model};
use tessera_app_test_support::harness::pro;
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_ui::PreferencesChange;
use tessera_ui::tray::{TrayAction, TrayProfiles};

const EVENING: &str = "\
window-margin-size: 4
window-margins: true
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      layouts: [wide]
      window-margin-size: 12
      window-margins: false
      output-layouts: { DP-9: monocle }
";

fn monday(hour: u8) -> Fact<LocalTime> {
    Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    })
}

/// A Pro session on [`EVENING`] whose wall clock the test moves.
fn evening_session() -> (tempfile::TempDir, App, Arc<FakeWallClock>) {
    let (dir, mut session) = session_with_config(EVENING);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    session.with_feature_access(pro());
    tick(&mut session);
    session.drain_feedback();
    (dir, session, clock)
}

fn active(session: &App) -> Option<String> {
    session
        .active_profile()
        .map(|name| name.as_str().to_owned())
}

fn tick(session: &mut App) {
    session.handle(Input::Tick).result.expect("tick");
}

#[test]
fn a_save_during_a_profile_writes_only_the_users_change() {
    let (dir, mut session, clock) = evening_session();
    let path = dir.path().join("tessera.yml");
    let before = fs::read_to_string(&path).unwrap();
    clock.set(monday(19));
    tick(&mut session);

    session.save().expect("save");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);

    session
        .handle(Input::Preferences(PreferencesChange::SetHudDuration(2500)))
        .result
        .expect("change");
    session.save().expect("save");
    let after = fs::read_to_string(&path).unwrap();
    let without_edit: String = after
        .lines()
        .filter(|line| !line.starts_with("hud-duration-ms:"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(without_edit, before);
    assert!(after.contains("hud-duration-ms: 2500"), "{after}");
    assert_eq!(session.config().window_margin_size, 12);
}

#[test]
fn the_users_choice_wins_until_the_next_switch() {
    let (dir, mut session, clock) = evening_session();
    let path = dir.path().join("tessera.yml");
    let before = fs::read_to_string(&path).unwrap();
    clock.set(monday(19));
    tick(&mut session);
    assert!(!session.config().window_margins);

    session
        .handle(Input::Preferences(PreferencesChange::SetWindowMargins(
            true,
        )))
        .result
        .expect("change");
    tick(&mut session);
    assert!(session.config().window_margins);
    session.save().expect("save");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);

    clock.set(monday(23));
    tick(&mut session);
    clock.set(monday(20));
    tick(&mut session);
    assert_eq!(active(&session), Some("evening".to_owned()));
    assert!(!session.config().window_margins);
}

#[test]
fn a_pinned_output_layout_never_reaches_the_file() {
    let (dir, mut session, clock) = evening_session();
    let path = dir.path().join("tessera.yml");
    let before = fs::read_to_string(&path).unwrap();
    clock.set(monday(19));
    tick(&mut session);
    session
        .handle(Input::Preferences(PreferencesChange::SetHudDuration(2500)))
        .result
        .expect("change");
    session.save().expect("save");

    let after = fs::read_to_string(&path).unwrap();
    assert!(!before.contains("tessera-output-layouts"), "{before}");
    assert!(!after.contains("tessera-output-layouts"), "{after}");
}

const DOCKED: &str = "\
profiles:
  - name: docked
    priority: 10
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
";

fn choose(session: &mut App, name: Option<&str>) {
    session
        .handle(Input::Tray(TrayAction::UseProfile(name.map(str::to_owned))))
        .result
        .expect("the choice is applied");
}

#[test]
fn choosing_a_profile_makes_it_the_one_in_force_and_automatic_lets_go() {
    let (_dir, mut session) = session_with_config(DOCKED);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    session.with_feature_access(pro());
    choose(&mut session, Some("docked"));
    assert_eq!(
        session.active_profile().map(|name| name.as_str()),
        Some("docked")
    );
    let manual = |session: &App| tray_model(session).profiles.and_then(|tray| tray.manual);
    assert_eq!(manual(&session).as_deref(), Some("docked"));
    choose(&mut session, None);
    assert_eq!(session.active_profile(), None);
    assert_eq!(manual(&session), None);
}

#[test]
fn the_tray_shows_the_profile_chosen_from_it() {
    let (_dir, mut session) = session_with_config(DOCKED);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    session.with_feature_access(pro());
    session
        .handle(Input::Tray(TrayAction::UseProfile(Some(
            "docked".to_owned(),
        ))))
        .result
        .expect("the tray chooses a valid profile");
    assert_eq!(
        tray_model(&session).profiles,
        Some(TrayProfiles {
            names: vec!["docked".to_owned()],
            manual: Some("docked".to_owned()),
            locked: false,
        })
    );
}

#[test]
fn profile_page_facts_use_base_and_reject_stale_revision() {
    use tessera_app::PageHost;
    use tessera_config::ProfileEdit;
    let (dir, mut app, _) = evening_session();
    PageHost::use_profile(&mut app, Some("evening")).unwrap();
    let facts = app.profile_facts();
    assert_eq!(facts.gap, 4);
    let edit = ProfileEdit::Save {
        index: Some(0),
        fields: serde_json::json!({"name":"desk"}),
    };
    app.save_profiles(&facts.revision, &edit).unwrap();
    assert_eq!(active(&app).as_deref(), Some("desk"));
    let delete = ProfileEdit::Delete { index: 0 };
    let path = dir.path().join("tessera.yml");
    let before = fs::read(&path).unwrap();
    assert!(app.save_profiles(&facts.revision, &delete).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    let fresh = app.profile_facts();
    app.save_profiles(&fresh.revision, &delete).unwrap();
    assert!(app.manual_profile().is_none());
    assert_eq!(active(&app), None);
}
