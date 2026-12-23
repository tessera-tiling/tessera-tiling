// SPDX-License-Identifier: Elastic-2.0
//! The window-session submenu Pro adds to the tray menu.

use std::rc::Rc;

use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock, preferences_model};
use tessera_app_test_support::ISOLATED_FACTORY;
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_backend::BackendRegistry;

use tessera_core::model::{IdentityField, OutputKey};
use tessera_core::saved_session::{
    AppKey, LaunchHandle, SavedSession, SessionEntry, SessionName, SlotPlacement,
};

use tessera_pro::preferences::window_sessions::SECTION;
use tessera_pro::preferences::window_sessions_pane::WindowSessionChange;
use tessera_pro::preferences::window_sessions_tray::WindowSessionsTray;
use tessera_ui::PreferencesChange;
use tessera_ui::extension::contributed_change;

use tessera_ui::tray::TrayAction;
use tessera_ui_test_support::assert_eq;

#[test]
fn no_saved_session_leaves_the_submenu_entry_inert() {
    let (dir, app, _) = session_with_gimp_missing("");
    std::fs::remove_file(dir.path().join("sessions/work.json")).unwrap();
    let model = tessera_app::wiring::tray_model(&app);
    let entry = &model.entries[0];
    assert!(entry.id.to_string().ends_with("/restore-session"));
    assert!(entry.children.is_empty());
    assert!(!entry.enabled);
}

#[test]
fn tray_sessions_follow_the_grant_without_deleting_saved_data() {
    use tessera_app::wiring::tray_model;
    let (_dir, mut app, _) = session_with_gimp_missing("");
    let granted = app.license_access().clone();
    let model = tray_model(&app);
    assert_eq!(
        model.entries[0].children[0].action,
        Some(TrayAction::RestoreSession("work".into()))
    );
    app.with_feature_access(tessera_app_test_support::harness::free());
    assert!(tray_model(&app).entries.is_empty());
    app.with_feature_access(granted);
    assert_eq!(tray_model(&app).entries, model.entries);
}

fn session_with_gimp_missing(config: &str) -> (tempfile::TempDir, App, Rc<FakeLauncher>) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tessera.yml");
    std::fs::write(&file, format!("layouts:\n  - tall\n{config}")).unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let gimp = AppKey {
        field: IdentityField::WmClass,
        value: "Gimp".into(),
    };
    let work = SavedSession {
        version: 1,
        name: SessionName::new("work").unwrap(),
        saved_at_unix: 0,
        entries: vec![SessionEntry {
            app: gimp.clone(),
            title_pattern: None,
            output: OutputKey::new("DP-1"),
            workspace: None,
            slot: SlotPlacement::Floating { frame: None },
            state: Default::default(),
        }],
    };
    let work = serde_json::to_vec(&work).unwrap();
    std::fs::write(sessions.join("work.json"), work).unwrap();
    let launcher =
        Rc::new(FakeLauncher::default().with_app(gimp, LaunchHandle::Command(vec!["gimp".into()])));
    let (app, _) = App::load_with_registry_and_env(
        file,
        "en",
        &BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(sessions),
            launcher: launcher.clone(),
            extensions: Extensions::none()
                .with_tray(WindowSessionsTray)
                .with_pages(tessera_pro::preferences::pages::ProPages)
                .with_license(FakeLicense(tessera_app_test_support::harness::pro())),
            ..StartupEnv::hermetic()
        },
    )
    .expect("fake backend session");
    (dir, app, launcher)
}

/// "Launch missing applications" is a saved setting, on by default, that the tray follows.
#[rstest::rstest]
#[case::by_default("", 1)]
#[case::on("window-sessions-launch: true\n", 1)]
#[case::off("window-sessions-launch: false\n", 0)]
fn a_restore_from_the_tray_follows_the_launch_setting(
    #[case] config: &str,
    #[case] launches: usize,
) {
    let (_dir, mut app, launcher) = session_with_gimp_missing(config);

    app.handle(Input::Tray(TrayAction::RestoreSession("work".into())))
        .result
        .expect("the session is restored");

    assert_eq!(launcher.launched().len(), launches);
}

#[test]
fn the_switch_turned_off_is_saved_and_followed_by_the_page_and_the_tray() {
    let (_dir, mut app, launcher) = session_with_gimp_missing("");

    app.handle(Input::Preferences(
        PreferencesChange::SetWindowSessionsLaunch(false),
    ))
    .result
    .expect("the setting is saved");
    app.handle(Input::Reload).result.expect("the file reads");
    assert!(!preferences_model(&app).general.window_sessions_launch);

    let restore = WindowSessionChange::Restore("work".into());
    app.handle(Input::Preferences(contributed_change(
        SECTION, &restore, true,
    )))
    .result
    .expect("the session is restored");
    assert!(app.last_restore_report().is_some());
    app.handle(Input::Tray(TrayAction::RestoreSession("work".into())))
        .result
        .expect("the session is restored");
    assert_eq!(launcher.launched(), []);
}
