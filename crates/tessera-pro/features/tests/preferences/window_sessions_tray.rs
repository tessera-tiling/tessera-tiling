// SPDX-License-Identifier: Elastic-2.0
//! The window-session submenu Pro adds to the tray menu.

use std::rc::Rc;

use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock, preferences_model, tray_model};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::Factory;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_backend::BackendRegistry;

use tessera_core::model::{IdentityField, OutputKey};
use tessera_core::saved_session::{
    AppKey, LaunchHandle, SavedSession, SessionEntry, SessionName, SlotPlacement,
};

use tessera_core::layout::LayoutId;
use tessera_pro::preferences::window_sessions::{self, SECTION};
use tessera_pro::preferences::window_sessions_pane::WindowSessionChange;
use tessera_pro::preferences::window_sessions_tray::WindowSessionsTray;
use tessera_ui::PreferencesChange;
use tessera_ui::extension::contributed_change;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::tray::tray_menu;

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
        &BackendRegistry::new().register(Factory::without_windows()),
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(sessions),
            launcher: launcher.clone(),
            extensions: Extensions::none()
                .with_tray(WindowSessionsTray)
                .with_sections(
                    &tessera_pro::preferences::SECTIONS,
                    tessera_pro::preferences::pages(),
                )
                .with_pages(tessera_pro::preferences::pages::ProPages)
                .with_license(FakeLicense(tessera_app_test_support::harness::pro())),
            ..StartupEnv::hermetic()
        },
    )
    .expect("fake backend session");
    (dir, app, launcher)
}

/// Two session files can hold the same name: the user copied one. The menu lists both, each by the
/// name of its file.
#[test]
fn the_menu_lists_a_copied_session_file_by_its_own_name() {
    let (dir, app, _) = session_with_gimp_missing("");
    let sessions = dir.path().join("sessions");
    std::fs::copy(sessions.join("work.json"), sessions.join("copy.json")).unwrap();

    let tree = tray_menu(&tray_model(&app));

    let listed: Vec<_> = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("/restore-session"))
        .expect("the restore session submenu")
        .children
        .iter()
        .map(|entry| entry.action.clone())
        .collect();
    assert_eq!(
        listed,
        ["copy", "work"].map(|name| Some(TrayAction::RestoreSession(name.into())))
    );
}

/// A file manager names a copy "work (copy).json", which no session can be called. The page says so
/// once, for all such files together, and lists the other sessions.
#[test]
fn the_page_names_the_session_files_it_cannot_list() {
    let (dir, app, _) = session_with_gimp_missing("");
    let sessions = dir.path().join("sessions");
    let notes = |app: &App| -> Vec<String> {
        let content = NodeId::root(Surface::Preferences).child("content");
        let page = window_sessions::page(&content, &preferences_model(app), &Default::default());
        Tree::new(page)
            .expect("every id is used once")
            .nodes()
            .filter_map(|node| node.text.as_ref().map(|text| format!("{text:?}")))
            .filter(|text| text.contains(".json"))
            .collect()
    };
    assert_eq!(notes(&app), Vec::<String>::new());

    for copy in ["work copy.json", "work (copy).json"] {
        std::fs::copy(sessions.join("work.json"), sessions.join(copy)).unwrap();
    }

    let shown = notes(&app);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].contains("work (copy).json, work copy.json"),
        "{shown:?}"
    );
    assert_eq!(
        window_sessions::state(&preferences_model(&app))
            .sessions
            .len(),
        1
    );
}

/// A settings file edited by hand can name one layout twice; the menu lists it once.
#[test]
fn the_menu_lists_a_layout_named_twice_in_the_settings_once() {
    let (_dir, app, _) = session_with_gimp_missing("  - grid\n  - tall\n");

    let tree = tray_menu(&tray_model(&app));

    let layouts: Vec<_> = tree
        .nodes()
        .filter_map(|node| match node.action {
            Some(TrayAction::SelectLayout(layout)) => Some(layout),
            _ => None,
        })
        .collect();
    assert_eq!(layouts, [LayoutId::Tall, LayoutId::Grid]);
    preferences_model(&app);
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
