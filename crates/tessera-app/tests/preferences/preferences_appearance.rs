// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::AppError;
use tessera_app::wiring::{Announcement, App, Input, Reply};
use tessera_app_test_support::harness::session::isolated_session;
use tessera_ui::PreferencesChange;

/// Hands one preferences change to the session's entry point; the announcement it asks for, if any.
fn apply_change(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    session
        .handle(Input::Preferences(change))
        .result
        .map(|reply| match reply {
            Reply::Applied => None,
            Reply::Announce(announcement) => Some(announcement),
            other => panic!("a preferences change answered {other:?}"),
        })
}

/// The configuration file as a reload reads it back.
fn reloaded(path: &std::path::Path) -> tessera_config::AppConfig {
    tessera_config::load_config(path)
        .expect("the saved file loads")
        .0
}

/// "Test notice" is not a preference: it leaves the configuration alone and
/// asks the caller for an announcement, which reaches the notifier whatever
/// the overlay switches say.
#[test]
fn a_test_notice_announces_without_touching_the_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\nenables-layout-hud: false\n").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    let mut session = isolated_session(path.clone());

    let announcement = apply_change(&mut session, PreferencesChange::TestNotification)
        .expect("a test notice is always accepted");

    assert_eq!(announcement, Some(Announcement::TestNotice));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

/// The theme is a saved preference: a reload reads back the chosen value.
#[test]
fn set_theme_is_saved_and_survives_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());

    apply_change(
        &mut session,
        PreferencesChange::SetTheme(tessera_settings::ThemePreference::Dark),
    )
    .unwrap();

    assert_eq!(
        reloaded(&path).preferences().unwrap().theme,
        tessera_settings::ThemePreference::Dark
    );
}

/// The accent choice is saved and a reload reads it back as the override.
#[test]
fn accent_choice_is_saved_and_survives_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());
    for change in [
        PreferencesChange::SetAccentColor("#336699".to_owned()),
        PreferencesChange::SetAccentFollow(false),
    ] {
        apply_change(&mut session, change).unwrap();
    }
    assert_eq!(
        reloaded(&path).preferences().unwrap().accent_override(),
        Some([0x33, 0x66, 0x99])
    );
}

/// A save the disk refuses leaves the new choice in force, and the file as it was.
#[cfg(unix)]
#[test]
fn a_theme_whose_save_is_refused_is_in_force_and_not_in_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    // root ignores directory permissions (container package builds), so nothing is refused
    if std::fs::File::create(dir.path().join("probe")).is_ok() {
        return;
    }

    let result = apply_change(
        &mut session,
        PreferencesChange::SetTheme(tessera_settings::ThemePreference::Dark),
    );

    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err(), "a read-only directory refuses the save");
    assert_eq!(
        session.config().preferences().unwrap().theme,
        tessera_settings::ThemePreference::Dark
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "tiling-enabled: true\n"
    );
}
