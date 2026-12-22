// SPDX-License-Identifier: GPL-3.0-or-later
//! Restoring a saved window session: windows already open are placed at once,
//! missing applications are launched and waited for, and the report comes when
//! every entry has an outcome.

use super::*;
use tessera_app::wiring::Clock;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{
    APP_WINDOW_TIMEOUT, AppKey, LaunchError, LaunchHandle, RESTORE_TIMEOUT, RestoreOutcome,
    SavedSession, SessionEntry, SessionName, SlotPlacement,
};
use tessera_i18n::ids as message_ids;

const CLASSES: [(u64, &str); 3] = [(1, "XTerm"), (2, "Firefox"), (3, "Code")];

/// A session over the three windows of `snapshot()`, each with an application class.
fn named() -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    for (id, class) in CLASSES {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            tessera_backend::facets::WindowMetadata {
                class: class.into(),
                ..app_metadata(&class.to_lowercase(), class, "")
            },
        );
        fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(id)));
    }
    fx.handle(Input::Tick).unwrap();
    fx
}

fn saved(fx: &Fixture) -> SavedSession {
    SavedSession::capture(
        fx.session.state(),
        SessionName::new("desk").unwrap(),
        0,
        false,
    )
}

fn key(class: &str) -> AppKey {
    AppKey {
        field: IdentityField::WmClass,
        value: class.into(),
    }
}

/// `saved` with one more entry, for application `class`, floating on the first output.
fn with_missing(mut saved: SavedSession, class: &str) -> SavedSession {
    let mut entry: SessionEntry = saved.entries[0].clone();
    entry.app = key(class);
    entry.slot = SlotPlacement::Floating { frame: None };
    saved.entries.push(entry);
    saved
}

fn gimp() -> LaunchHandle {
    LaunchHandle::Command(vec!["gimp".into()])
}

fn outcomes(fx: &Fixture) -> Vec<RestoreOutcome> {
    fx.session
        .last_restore_report()
        .expect("the restore ended")
        .outcomes
        .clone()
}

#[test]
fn a_session_whose_windows_are_in_place_is_reported_at_once() {
    let mut fx = named();
    let saved = saved(&fx);
    assert_eq!(saved.entries.len(), 3);

    fx.session
        .start_restore(saved, &FakeLauncher::default(), true)
        .unwrap();

    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx), vec![RestoreOutcome::AlreadyPlaced; 3]);
    assert!(
        fx.take_feedback()
            .iter()
            .any(|notice| notice.contains("desk"))
    );
}

#[test]
fn a_missing_application_is_not_launched_when_launching_is_off() {
    let mut fx = named();
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());

    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, false)
        .unwrap();

    assert!(launcher.launched().is_empty());
    assert_eq!(outcomes(&fx)[3], RestoreOutcome::NotRunning);
}

#[rstest::rstest]
#[case::refused(
    LaunchError::Failed(std::io::ErrorKind::PermissionDenied),
    RestoreOutcome::Failed { error: "error-session-launch-failed PermissionDenied".into() }
)]
#[case::missing(LaunchError::NotFound, RestoreOutcome::NotLaunchable)]
#[case::unsupported(LaunchError::Unsupported, RestoreOutcome::NotLaunchable)]
fn a_launch_that_fails_is_reported_for_what_it_is(
    #[case] error: LaunchError,
    #[case] outcome: RestoreOutcome,
) {
    let mut fx = named();
    let launcher = FakeLauncher::default()
        .with_app(key("Gimp"), gimp())
        .failing_with(error);

    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, true)
        .unwrap();

    assert_eq!(outcomes(&fx)[3], outcome);
}

#[test]
fn an_application_that_is_not_installed_is_not_launchable() {
    let mut fx = named();

    fx.session
        .start_restore(
            with_missing(saved(&fx), "Gimp"),
            &FakeLauncher::default(),
            true,
        )
        .unwrap();

    assert_eq!(outcomes(&fx)[3], RestoreOutcome::NotLaunchable);
}

#[test]
fn a_launched_application_whose_window_appears_is_launched_and_placed() {
    let mut fx = named();
    fx.manual_clock();
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, true)
        .unwrap();
    assert_eq!(launcher.launched(), vec![gimp()]);
    assert!(fx.session.restore_in_progress());

    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(window(4, SCREEN_A, rect(0, 0, 400, 400)));
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        app_metadata("gimp", "Gimp", "GNU Image Manipulation Program"),
    );
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    for _ in 0..3 {
        fx.handle(Input::Tick).unwrap();
    }

    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx)[3], RestoreOutcome::LaunchedAndPlaced);
    assert!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .is_floating()
    );
}

#[test]
fn a_launched_application_without_a_window_times_out_on_the_session_clock() {
    let mut fx = named();
    let clock = fx.manual_clock();
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, true)
        .unwrap();
    let deadline = fx.session.next_deadline().expect("the restore waits");
    assert!(deadline <= clock.now() + APP_WINDOW_TIMEOUT);

    clock.advance(APP_WINDOW_TIMEOUT - Duration::from_millis(1));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.restore_in_progress());

    clock.advance(Duration::from_millis(1));
    fx.handle(Input::Tick).unwrap();
    assert!(!fx.session.restore_in_progress());
    assert_eq!(
        outcomes(&fx),
        vec![
            RestoreOutcome::AlreadyPlaced,
            RestoreOutcome::AlreadyPlaced,
            RestoreOutcome::AlreadyPlaced,
            RestoreOutcome::TimedOut,
        ]
    );
    assert!(RESTORE_TIMEOUT > APP_WINDOW_TIMEOUT);
}

#[test]
fn a_second_restore_is_refused_while_one_runs() {
    let mut fx = named();
    fx.manual_clock();
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, true)
        .unwrap();

    let refused = fx
        .session
        .start_restore(saved(&fx), &launcher, true)
        .expect_err("one restore at a time");

    assert_eq!(refused.message_id(), message_ids::ERROR_SESSION_BUSY);
    assert!(fx.session.restore_in_progress());
}

fn name(text: &str) -> SessionName {
    SessionName::new(text).unwrap()
}

fn refused(result: Result<(), tessera_app::AppError>) -> tessera_i18n::Message {
    result.expect_err("refused").message_id()
}

#[test]
fn a_saved_session_is_restored_renamed_and_deleted_by_name() {
    let mut fx = named();
    fx.session.with_feature_access(pro());
    let dir = tempfile::tempdir().unwrap();

    fx.session
        .save_window_session(dir.path(), name("desk"), false, 0)
        .unwrap();
    assert_eq!(
        refused(
            fx.session
                .save_window_session(dir.path(), name("desk"), false, 0)
        ),
        message_ids::ERROR_SESSION_EXISTS
    );
    fx.session
        .save_window_session(dir.path(), name("desk"), true, 0)
        .unwrap();
    fx.session
        .rename_window_session(dir.path(), &name("desk"), &name("work"))
        .unwrap();
    assert_eq!(
        refused(fx.session.restore_window_session(
            dir.path(),
            &name("desk"),
            &FakeLauncher::default(),
            true
        )),
        message_ids::ERROR_SESSION_NOT_FOUND
    );
    fx.session
        .restore_window_session(dir.path(), &name("work"), &FakeLauncher::default(), true)
        .unwrap();
    assert_eq!(outcomes(&fx), vec![RestoreOutcome::AlreadyPlaced; 3]);

    fx.session
        .delete_window_session(dir.path(), &name("work"), false)
        .unwrap();
    assert_eq!(
        refused(
            fx.session
                .delete_window_session(dir.path(), &name("work"), false)
        ),
        message_ids::ERROR_SESSION_NOT_FOUND
    );
}

#[rstest::rstest]
#[case::locked(free(), message_ids::ERROR_PRO_REQUIRED)]
#[case::unsupported(
    tessera_app::uniform_state(tessera_ui::extension::FeatureGate::Unsupported),
    message_ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE
)]
fn save_restore_and_rename_need_pro_and_delete_is_free(
    #[case] access: tessera_app::LicenseState,
    #[case] error: tessera_i18n::Message,
) {
    let mut fx = named();
    let dir = tempfile::tempdir().unwrap();
    fx.session.with_feature_access(pro());
    fx.session
        .save_window_session(dir.path(), name("desk"), false, 0)
        .unwrap();
    fx.session.with_feature_access(access);

    assert_eq!(
        refused(
            fx.session
                .save_window_session(dir.path(), name("other"), false, 0)
        ),
        error
    );
    assert_eq!(
        refused(fx.session.restore_window_session(
            dir.path(),
            &name("desk"),
            &FakeLauncher::default(),
            true
        )),
        error
    );
    assert_eq!(
        refused(
            fx.session
                .rename_window_session(dir.path(), &name("desk"), &name("work"))
        ),
        error
    );
    assert!(fx.session.last_restore_report().is_none());
    fx.session
        .delete_window_session(dir.path(), &name("desk"), false)
        .unwrap();
}

#[test]
fn losing_pro_during_a_restore_fails_what_is_still_pending() {
    let mut fx = named();
    fx.session.with_feature_access(pro());
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), &launcher, true)
        .unwrap();
    assert!(fx.session.restore_in_progress());

    fx.session.with_feature_access(free());

    assert!(!fx.session.restore_in_progress());
    let outcomes = outcomes(&fx);
    assert_eq!(outcomes[..3], vec![RestoreOutcome::AlreadyPlaced; 3]);
    assert_eq!(
        outcomes[3],
        RestoreOutcome::Failed {
            error: message_ids::ERROR_PRO_REQUIRED.as_str().to_owned()
        }
    );
}

/// `launch` can turn launching off for one restore; it never turns the setting on.
#[rstest::rstest]
#[case::the_setting_launches("", true, 1)]
#[case::not_this_time("", false, 0)]
#[case::the_setting_is_off("window-sessions-launch: false\n", true, 0)]
fn a_restore_launches_what_the_setting_and_the_request_allow(
    #[case] config: &str,
    #[case] launch: bool,
    #[case] launches: usize,
) {
    let mut fx = fixture_with(&format!("{CONFIG}{config}"), Some(snapshot()));
    fx.session.with_feature_access(pro());
    let dir = tempfile::tempdir().unwrap();
    tessera_config::write_session(dir.path(), &with_only("Gimp")).unwrap();
    let launcher = FakeLauncher::default().with_app(key("Gimp"), gimp());

    fx.session
        .restore_window_session(dir.path(), &name("desk"), &launcher, launch)
        .unwrap();

    assert_eq!(launcher.launched().len(), launches);
}

/// The session "desk" with one window, of application `class`.
fn with_only(class: &str) -> SavedSession {
    let mut saved = with_missing(saved(&named()), class);
    saved.entries.drain(..saved.entries.len() - 1);
    saved
}
