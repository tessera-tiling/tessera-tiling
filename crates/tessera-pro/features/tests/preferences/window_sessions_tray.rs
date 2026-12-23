// SPDX-License-Identifier: Elastic-2.0
//! The window-session submenu Pro adds to the tray menu.

use std::rc::Rc;

use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock, preferences_model, tray_model};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::Factory;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_backend::BackendRegistry;
use tessera_core::layout::LayoutId;
use tessera_core::model::{IdentityField, OutputKey};
use tessera_core::saved_session::{
    AppKey, LaunchHandle, SavedSession, SessionEntry, SessionName, SlotPlacement,
};
use tessera_pro::access::{FeatureAccess, ProFeature};
use tessera_pro::preferences::window_sessions::{self, SECTION};
use tessera_pro::preferences::window_sessions_pane::WindowSessionChange;
use tessera_pro::preferences::window_sessions_tray::WindowSessionsTray;
use tessera_ui::PreferencesChange;
use tessera_ui::extension::{FeatureGate, contributed_change};
use tessera_ui::toolkit::component::{TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::tray::tray_menu_with;
use tessera_ui::tray::{TrayAction, TrayMenuModel};
use tessera_ui_test_support::assert_eq;

fn model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Bsp])
}

fn menu(model: &TrayMenuModel) -> Tree {
    tray_menu_with(model, &[std::rc::Rc::new(WindowSessionsTray)])
}

fn restore_submenu(tree: &Tree) -> Option<&TreeNode> {
    tree.root().children.iter().find(|child| {
        child.text
            == Some(TextRef::new(
                tessera_pro::i18n::ids::UI_TRAY_RESTORE_SESSION,
            ))
    })
}

/// Where window sessions are not offered, the tray names none: no submenu, no entry.
#[test]
fn an_unsupported_platform_shows_no_restore_session_submenu() {
    let names = vec!["work".to_owned()];
    let access = |access: FeatureAccess| access.access(ProFeature::WindowSessions).into();
    for model in [
        model(),
        model().with_window_sessions(FeatureGate::Unsupported, names.clone()),
        model().with_window_sessions(access(FeatureAccess::unknown_platform()), names),
    ] {
        assert!(restore_submenu(&menu(&model)).is_none());
    }
}

/// With Pro, each saved session restores from the submenu, by its own name.
#[test]
fn each_saved_session_restores_from_the_submenu_with_pro() {
    let tree = menu(&model().with_window_sessions(
        FeatureGate::Available,
        vec!["home".to_owned(), "work".to_owned()],
    ));
    let submenu = restore_submenu(&tree).expect("the restore session submenu");
    assert!(submenu.enabled);
    let entries: Vec<_> = submenu
        .children
        .iter()
        .map(|child| (child.text.clone(), child.enabled, child.action.clone()))
        .collect();
    assert_eq!(
        entries,
        ["home", "work"].map(|name| (
            Some(TextRef::verbatim(name)),
            true,
            Some(TrayAction::RestoreSession(name.to_owned()))
        ))
    );
}

/// Without Pro the sessions stay listed but inert, and one entry says Pro is required and
/// opens the Pro page.
#[test]
fn a_locked_submenu_lists_inert_sessions_and_leads_to_pro() {
    let tree = menu(&model().with_window_sessions(FeatureGate::Locked, vec!["work".to_owned()]));
    let submenu = restore_submenu(&tree).expect("the restore session submenu");
    let (pro, sessions) = submenu.children.split_last().expect("entries");
    assert_eq!(sessions.len(), 1);
    assert!(!sessions[0].enabled);
    assert_eq!(sessions[0].text, Some(TextRef::verbatim("work")));
    assert_eq!(
        pro.text,
        Some(TextRef::new(tessera_i18n::ids::ERROR_PRO_REQUIRED))
    );
    assert_eq!(
        pro.action,
        Some(TrayAction::OpenPage(tessera_pro::preferences::pro::SECTION))
    );
}

/// With nothing saved the submenu entry stays, inert.
#[test]
fn no_saved_session_leaves_the_submenu_entry_inert() {
    let tree = menu(&model().with_window_sessions(FeatureGate::Available, Vec::new()));
    let submenu = restore_submenu(&tree).expect("the restore session submenu");
    assert!(!submenu.enabled);
    assert!(submenu.children.is_empty());
}

/// A licensed session on `config` whose saved session "work" holds Gimp, which is installed
/// and not running.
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

    let tree = menu(&tray_model(&app));

    let listed: Vec<_> = restore_submenu(&tree)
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

    let tree = menu(&tray_model(&app));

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
