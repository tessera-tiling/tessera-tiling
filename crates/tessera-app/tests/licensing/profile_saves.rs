// SPDX-License-Identifier: GPL-3.0-or-later
//! What a configuration save writes while a context profile is in force: never
//! a value the profile projected. And the profile the tray chooses by hand.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;

use tessera_app::PageHost;
use tessera_app::wiring::{App, Input, preferences_model, tray_model};
use tessera_app_test_support::harness::session::session_with_config;
use tessera_app_test_support::harness::{block_saves, pro};
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_i18n::Localizer;
use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::spacing::sides_id;
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::tray::{TrayAction, TrayProfiles};
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{ChangeFailure, PreferencesChange};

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
    profile_session(EVENING)
}

fn profile_session(text: &str) -> (tempfile::TempDir, App, Arc<FakeWallClock>) {
    let (dir, mut session) = session_with_config(text);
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
fn automatic_gives_the_choice_back_to_the_rules() {
    let config = format!(
        "{EVENING}  - name: docked\n    when:\n      time: {{ days: [tue], from: \"18:00\", to: \"23:00\" }}\n    set:\n      window-margin-size: 20\n"
    );
    let (_dir, mut session) = session_with_config(&config);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(19));
    session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    session.with_feature_access(pro());
    tick(&mut session);
    assert_eq!(active(&session).as_deref(), Some("evening"));
    choose(&mut session, Some("docked"));
    assert_eq!(active(&session).as_deref(), Some("docked"));
    choose(&mut session, None);
    assert_eq!(active(&session).as_deref(), Some("evening"));
    assert_eq!(session.config().window_margin_size, 12);
}

#[test]
fn a_restart_starts_with_the_automatic_choice() {
    let (dir, mut session) = session_with_config(DOCKED);
    let start = |session: &mut App| {
        let clock = Arc::new(FakeWallClock::default());
        clock.set(monday(12));
        session.install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
        session.with_feature_access(pro());
        tick(session);
    };
    start(&mut session);
    let path = dir.path().join("tessera.yml");
    let before = fs::read_to_string(&path).unwrap();
    for choice in [Some("docked"), None] {
        choose(&mut session, choice);
        session.save().expect("save");
        let saved = fs::read_to_string(&path).unwrap();
        assert_eq!(saved, before, "the choice is for the running session");
        let (_later_dir, mut later) = session_with_config(&saved);
        start(&mut later);
        assert_eq!(active(&later), None);
        assert_eq!(tray_model(&later).profiles.unwrap().manual, None);
    }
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
        })
    );
}

const PADDED: &str = "\
screen-padding-top: 5
screen-padding-right: 5
screen-padding-bottom: 5
screen-padding-left: 5
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      screen-padding-top: 10
";

/// The core decides the page, so it needs no native role.
struct Plain;

impl Profile for Plain {
    type Role = ();
    fn role(_kind: NodeKind) {}
    fn sidebar_role() {}
    fn accent_uptake(_part: AccentPart) -> AccentUptake {
        AccentUptake::SystemAccent
    }
}

fn side(page: &SettingsState<Plain>, control: ControlId) -> (NodeId, u32) {
    let mut nodes = page.tree().nodes();
    nodes
        .find_map(|node| match &node.state {
            NodeState::Number(number) if node.id.key("row") == Some(control.id()) => {
                Some((node.id.clone(), number.value))
            }
            _ => None,
        })
        .expect("the page has a field for each side")
}

/// The user sets the distance at the left and the file cannot be written; then a profile sets the
/// one at the top. Neither undoes the other, on the page or in force.
#[test]
fn an_unsaved_side_and_the_side_of_a_profile_leave_each_other_alone() {
    let (dir, session) = session_with_config(PADDED);
    let path = dir.path().join("tessera.yml");
    let session = Rc::new(RefCell::new(session));
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    let profiles = Box::new(FakeContextProfiles::new(clock.clone()));
    session.borrow_mut().install_context_profiles(profiles);
    session.borrow_mut().with_feature_access(pro());
    tick(&mut session.borrow_mut());
    let content = NodeId::root(Surface::Preferences).child("content");
    let read = Rc::clone(&session);
    let mut page = SettingsState::<Plain>::new(
        content.clone(),
        SectionId::Spacing,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || {
            let mut ui = UiModel::for_locale("en");
            ui.preferences = preferences_model(&read.borrow());
            PreferencesDraft::from_model(ui)
        }),
    )
    .expect("the page builds");
    let give = |page: &mut SettingsState<Plain>, control: ControlId, value: u32| {
        let (node, _) = side(page, control);
        let effects = page.on_event(&node, Edit::Number(value));
        for effect in effects.expect("the page builds") {
            let PageEffect::Submit(change) = effect else {
                continue;
            };
            let answer = session
                .borrow_mut()
                .handle(Input::Preferences(change.clone()))
                .result;
            let answer = answer.map(|_| ()).map_err(|error| ChangeFailure::NotSaved {
                message: error.to_string(),
                detail: String::new(),
            });
            page.change_answered(&change, &answer);
        }
    };
    page.on_event(&sides_id(&content), Edit::Toggle(true))
        .expect("the page builds");

    let file = fs::read_to_string(&path).unwrap();
    block_saves(&path);
    give(&mut page, ControlId::PaddingLeft, 30);
    assert_eq!(
        session.borrow().config().screen_padding_left,
        30,
        "in force before it is saved"
    );
    fs::remove_dir(&path).unwrap();
    fs::write(&path, file).unwrap();
    clock.set(monday(19));
    tick(&mut session.borrow_mut());
    assert_eq!(session.borrow().config().screen_padding_top, 10);
    page.session_changed().expect("the page builds");

    assert_eq!(side(&page, ControlId::PaddingTop).1, 10);
    assert_eq!(side(&page, ControlId::PaddingLeft).1, 30);

    give(&mut page, ControlId::PaddingRight, 7);
    let session = session.borrow();
    let config = session.config();
    assert_eq!(
        [
            config.screen_padding_top,
            config.screen_padding_right,
            config.screen_padding_bottom,
            config.screen_padding_left
        ],
        [10, 7, 5, 30]
    );
}

/// A profile that sets the same limit covers a window limit whose save failed: the session looks
/// like the file with its profile. The reset still sees the open limit and keeps it.
#[test]
fn a_reset_keeps_an_unsaved_setting_that_the_profile_covers() {
    let text = EVENING.replace("    set:\n", "    set:\n      window-max-count: 3\n");
    let (dir, mut app, _) = profile_session(&text);
    let path = dir.path().join("tessera.yml");
    let reset = |app: &mut App| {
        app.handle(Input::Preferences(PreferencesChange::ResetLayouts))
            .result
    };

    let file = fs::read(&path).unwrap();
    block_saves(&path);
    app.handle(Input::Preferences(PreferencesChange::SetWindowMaxCount(3)))
        .result
        .unwrap_err();
    PageHost::use_profile(&mut app, Some("evening")).unwrap();
    assert_eq!(app.config().window_margin_size, 12, "the profile is active");
    assert!(reset(&mut app).unwrap_err().is_config_save());

    fs::remove_dir(&path).unwrap();
    fs::write(&path, file).unwrap();
    reset(&mut app).unwrap();
    PageHost::use_profile(&mut app, None).unwrap();
    assert_eq!(app.config().window_max_count, 3);
    let (saved, _) = tessera_config::load_config(&path).unwrap();
    assert_eq!(
        saved.window_max_count, 3,
        "in the file, outside the profile"
    );
}

#[test]
fn profile_page_facts_use_base_and_reject_stale_revision() {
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

/// The file took the edit; only the arrangement of the windows failed after it.
#[test]
fn a_saved_profile_edit_is_not_reported_as_unsaved() {
    use tessera_config::ProfileEdit;
    let mut fx = tessera_app_test_support::harness::fixture(EVENING);
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(Arc::new(
            FakeWallClock::default(),
        ))));
    fx.session.with_feature_access(pro());
    PageHost::use_profile(&mut fx.session, Some("evening")).unwrap();
    // The windows are arranged, so the new padding moves them.
    fx.session.handle(Input::Start).result.unwrap();
    fx.session.handle(Input::Tick).result.unwrap();
    let rev = fx.session.profile_facts().revision;
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    let answer = fx.session.save_profiles(
        &rev,
        &ProfileEdit::Save {
            index: Some(0),
            fields: serde_json::json!({"name":"desk","set":{"screen-padding-top":90}}),
        },
    );
    let text = fs::read_to_string(&fx.config).unwrap();
    assert!(text.contains("name: desk"), "{answer:?}\n{text}");
    assert!(
        answer.is_ok(),
        "saved, but the page hears a failure: {answer:?}"
    );
}
