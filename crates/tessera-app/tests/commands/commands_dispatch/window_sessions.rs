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
pub(super) fn named() -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    fx.session.with_feature_access(pro());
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

pub(super) fn saved(fx: &Fixture) -> SavedSession {
    SavedSession::capture(
        fx.session.state(),
        SessionName::new("desk").unwrap(),
        0,
        false,
        None,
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

pub(super) fn outcomes(fx: &Fixture) -> Vec<RestoreOutcome> {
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
        .start_restore(saved, std::rc::Rc::new(FakeLauncher::default()), true)
        .unwrap();

    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx), vec![RestoreOutcome::AlreadyPlaced; 3]);
    assert!(
        fx.take_feedback()
            .iter()
            .any(|notice| notice.contains("desk"))
    );
}

/// A session of an earlier build names the monitors by their ports.
#[test]
fn a_session_with_the_old_names_of_the_monitors_finds_them() {
    let mut fx = named();
    let mut saved = saved(&fx);
    for entry in &mut saved.entries {
        let name = if entry.output.as_str() == "port-a" {
            "A"
        } else {
            "B"
        };
        entry.output = tessera_core::OutputKey::new(name);
    }

    fx.session
        .start_restore(saved, std::rc::Rc::new(FakeLauncher::default()), true)
        .unwrap();

    assert_eq!(outcomes(&fx), vec![RestoreOutcome::AlreadyPlaced; 3]);
}

/// A desktop whose integration has not connected: a start with the window open waits for it.
struct NotConnected;

impl tessera_backend::BackendFactory for NotConnected {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("kwin_wayland")
    }

    fn probe(&self) -> tessera_backend::Probe {
        tessera_backend::Probe::unavailable(tessera_backend::UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript,
        })
    }

    fn open(
        &self,
        _: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        unreachable!("an absent integration is never opened")
    }
}

#[test]
fn a_session_is_neither_restored_nor_replaced_before_the_desktop_is_read() {
    let saved = saved(&named());
    let dir = tempfile::tempdir().unwrap();
    tessera_config::write_session(dir.path(), &saved).unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, CONFIG).unwrap();
    let mut waiting = common::session::scripted_session(config, &NotConnected);
    waiting.with_feature_access(pro());
    let launcher = CLASSES
        .into_iter()
        .fold(FakeLauncher::default(), |launcher, (_, class)| {
            launcher.with_app(key(class), gimp())
        });
    let launcher = std::rc::Rc::new(launcher);

    let refused = [
        waiting.save_window_session(dir.path(), saved.name.clone(), true, 1),
        waiting.start_restore(saved.clone(), launcher.clone(), true),
    ];

    let kept = tessera_config::read_session(dir.path(), &saved.name).unwrap();
    assert_eq!((launcher.launched(), kept), (vec![], saved));
    for refused in refused {
        let text = refused
            .unwrap_err()
            .render(&tessera_i18n::Localizer::with_locale("en"));
        assert!(text.contains("Waiting for the window manager"), "{text}");
    }
}

/// macOS without the Accessibility grant: the monitors are listed and no window is.
struct NoPermission(NoPlacement);

impl tessera_backend::BackendFactory for NoPermission {
    fn id(&self) -> tessera_backend::BackendSlug {
        self.0.id()
    }

    fn permission_status(&self) -> tessera_backend::PermissionStatus {
        tessera_backend::PermissionStatus::Missing
    }

    fn probe(&self) -> tessera_backend::Probe {
        self.0.probe()
    }

    fn open(
        &self,
        probe: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        self.0.open(probe)
    }
}

#[test]
fn a_session_is_not_replaced_while_a_missing_permission_hides_the_windows() {
    let saved = saved(&named());
    let dir = tempfile::tempdir().unwrap();
    tessera_config::write_session(dir.path(), &saved).unwrap();
    let mut inventory = snapshot();
    inventory.windows.clear();
    inventory.active_window = None;
    let shared = Arc::new(Shared::default());
    let factory = Box::leak(Box::new(NoPermission(NoPlacement(Factory(Arc::clone(
        &shared,
    ))))));
    let fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(inventory),
        shared,
        factory,
        "en",
    );
    assert!(!fx.session.state().outputs.is_empty());

    let refused = fx
        .session
        .save_window_session(dir.path(), saved.name.clone(), true, 1);

    let kept = tessera_config::read_session(dir.path(), &saved.name).unwrap();
    assert_eq!(kept, saved);
    assert_eq!(
        refused.unwrap_err().message_id(),
        message_ids::ERROR_APP_OPERATION_PERMISSION_REQUIRED
    );
}

#[test]
fn a_missing_application_is_not_launched_when_launching_is_off() {
    let mut fx = named();
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));

    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), false)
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
    let launcher = std::rc::Rc::new(
        FakeLauncher::default()
            .with_app(key("Gimp"), gimp())
            .failing_with(error),
    );

    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), true)
        .unwrap();

    assert_eq!(outcomes(&fx)[3], outcome);
}

#[test]
fn an_application_that_is_not_installed_is_not_launchable() {
    let mut fx = named();

    fx.session
        .start_restore(
            with_missing(saved(&fx), "Gimp"),
            std::rc::Rc::new(FakeLauncher::default()),
            true,
        )
        .unwrap();

    assert_eq!(outcomes(&fx)[3], RestoreOutcome::NotLaunchable);
}

#[test]
fn a_launched_application_whose_window_appears_is_launched_and_placed() {
    let mut fx = named();
    fx.manual_clock();
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), true)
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
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), true)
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
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), true)
        .unwrap();

    let mut second = saved(&fx);
    second.name = name("office");
    let refused = fx
        .session
        .start_restore(second, launcher.clone(), true)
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
                .save_window_session(dir.path(), name("desk"), false, 1)
        ),
        message_ids::ERROR_SESSION_EXISTS
    );
    let stored = || {
        tessera_config::read_session(dir.path(), &name("desk"))
            .unwrap()
            .saved_at_unix
    };
    assert_eq!(stored(), 0);
    fx.session
        .save_window_session(dir.path(), name("desk"), true, 2)
        .unwrap();
    assert_eq!(stored(), 2);
    fx.session
        .rename_window_session(dir.path(), &name("desk"), &name("work"))
        .unwrap();
    assert_eq!(
        refused(fx.session.restore_window_session(
            dir.path(),
            &name("desk"),
            std::rc::Rc::new(FakeLauncher::default()),
            true
        )),
        message_ids::ERROR_SESSION_NOT_FOUND
    );
    fx.session
        .restore_window_session(
            dir.path(),
            &name("work"),
            std::rc::Rc::new(FakeLauncher::default()),
            true,
        )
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
    tessera_app::uniform_state(tessera_app::FeatureGate::Unsupported),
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

    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    let file = with_missing(saved(&fx), "Gimp");
    assert_eq!(
        refused(fx.session.start_restore(file, launcher.clone(), true)),
        error
    );
    assert!(!fx.session.restore_in_progress());
    assert!(launcher.launched().is_empty());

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
            std::rc::Rc::new(FakeLauncher::default()),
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
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    fx.session
        .start_restore(with_missing(saved(&fx), "Gimp"), launcher.clone(), true)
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
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));

    fx.session
        .restore_window_session(dir.path(), &name("desk"), launcher.clone(), launch)
        .unwrap();

    assert_eq!(launcher.launched().len(), launches);
}

/// The session "desk" with one window, of application `class`.
fn with_only(class: &str) -> SavedSession {
    let mut saved = with_missing(saved(&named()), class);
    saved.entries.drain(..saved.entries.len() - 1);
    saved
}

/// An Xfce session: one application window, and around it the panel, the desktop, a dock and a
/// dialog without a parent, listed by the backend like any other window.
mod a_desktop_with_a_panel {
    use super::*;
    use tessera_backend::{BackendError, WindowDebugInfo};
    use tessera_core::observed::WindowMembership;
    use tessera_core::rules::{UnmanagedReason, WindowPlacementClass, WindowRuleSet, WindowType};

    const PANEL: (u64, &str, WindowType) = (10, "Xfce4-panel", WindowType::Dock);
    const DESKTOP: (u64, &str, WindowType) = (11, "Xfdesktop", WindowType::Desktop);
    const DOCK: (u64, &str, WindowType) = (12, "Plank", WindowType::Dock);
    const DIALOG: (u64, &str, WindowType) = (13, "Settings", WindowType::Dialog);
    const PARTS: [(u64, &str, WindowType); 3] = [PANEL, DESKTOP, DOCK];
    const UNMANAGED: [(u64, &str, WindowType); 4] = [PANEL, DESKTOP, DOCK, DIALOG];

    /// Lists every unmanaged window, or fails.
    struct Inspection {
        fails: bool,
    }

    impl tessera_backend::InspectionFacet for Inspection {
        fn windows(
            &self,
            request: InspectionRequest,
            _rules: &WindowRuleSet,
        ) -> Result<Vec<WindowDebugInfo>, BackendError> {
            if self.fails {
                return Err(BackendError::malformed("windows", "not scripted"));
            }
            assert!(request.scope.includes_unmanaged());
            let unmanaged = |(id, class, _): (u64, &str, WindowType)| WindowDebugInfo {
                id,
                title: String::new(),
                app_name: class.into(),
                application_instance: class.to_lowercase(),
                frame: rect(0, 0, 2000, 24),
                frame_extents: None,
                is_managed: false,
                unmanaged_reason: Some(UnmanagedReason::NonTileableType),
                placement: WindowPlacementClass::Excluded,
                fullscreen: tessera_core::observed::Observed::Known(false),
                pid: None,
            };
            Ok(UNMANAGED.map(unmanaged).to_vec())
        }

        fn apps(
            &self,
            _scope: tessera_backend::InspectionScope,
            _rules: &WindowRuleSet,
        ) -> Result<Vec<tessera_backend::AppDebugInfo>, BackendError> {
            Err(BackendError::malformed("apps", "not scripted"))
        }

        fn environment(&self) -> Result<tessera_backend::EnvironmentDebugInfo, BackendError> {
            Err(BackendError::malformed("environment", "not scripted"))
        }
    }

    struct Factory {
        shared: Arc<Shared>,
        fails: bool,
    }

    impl tessera_backend::BackendFactory for Factory {
        fn id(&self) -> tessera_backend::BackendSlug {
            tessera_backend::BackendSlug::new("xfwm4")
        }

        fn probe(&self) -> tessera_backend::Probe {
            tessera_backend::Probe::available(
                FULL_X11_OPERATIONS.with(tessera_backend::BackendOperation::WindowInspect),
            )
        }

        fn open(
            &self,
            probe: &tessera_backend::Probe,
        ) -> Result<Box<dyn tessera_backend::SessionDriver>, BackendError> {
            let driver = common::Factory(Arc::clone(&self.shared)).open(probe)?;
            Ok(Box::new(common::Decorated::new(driver).with_inspection(
                Arc::new(Inspection { fails: self.fails }),
            )))
        }
    }

    fn desktop(fails: bool) -> Fixture {
        let shared = Arc::new(Shared::default());
        let mut inventory = snapshot();
        inventory.windows.truncate(1);
        for (id, class, window_type) in UNMANAGED {
            let mut info = window(id, SCREEN_A, rect(0, 0, 1000, 24));
            if window_type != WindowType::Dialog {
                info.membership = WindowMembership::All;
            }
            inventory.windows.push(info);
            shared.metadata.lock().unwrap().insert(
                WindowId::new(id),
                tessera_backend::facets::WindowMetadata {
                    window_types: vec![window_type],
                    ..app_metadata(&class.to_lowercase(), class, "")
                },
            );
        }
        inventory.active_window = Some(WindowId::new(DESKTOP.0));
        shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(1), app_metadata("xterm", "XTerm", ""));
        let factory: &'static Factory = Box::leak(Box::new(Factory {
            shared: Arc::clone(&shared),
            fails,
        }));
        let mut fx = common::load_fixture_in(
            tempfile::tempdir().unwrap(),
            CONFIG,
            Some(inventory),
            shared,
            factory,
            "en",
        );
        fx.handle(Input::Tick).unwrap();
        fx.session.with_feature_access(pro());
        fx.shared.take();
        fx
    }

    /// `saved` as the builds that listed the parts of the desktop wrote it: each of them
    /// floating and on every workspace, with a frame outside the work area.
    fn old_file(fx: &Fixture) -> SavedSession {
        let mut saved = saved(fx);
        saved.version = 1;
        for (_, class, _) in [PANEL, PANEL, DESKTOP, DESKTOP, DOCK, DIALOG] {
            saved = with_missing(saved, class);
            let entry = saved.entries.last_mut().unwrap();
            entry.state.sticky = true;
            entry.slot = SlotPlacement::Floating {
                frame: Some(tessera_core::saved_session::RelativeRect {
                    x: 0,
                    y: -158,
                    width: 10_000,
                    height: 158,
                }),
            };
        }
        saved
    }

    fn installed() -> FakeLauncher {
        UNMANAGED
            .into_iter()
            .fold(FakeLauncher::default(), |launcher, (_, class, _)| {
                launcher.with_app(key(class), LaunchHandle::Command(vec![class.into()]))
            })
    }

    #[test]
    fn only_the_application_window_is_saved() {
        let fx = desktop(false);
        let apps: Vec<_> = saved(&fx)
            .entries
            .into_iter()
            .map(|entry| entry.app.value)
            .collect();
        assert_eq!(apps, ["XTerm"]);
    }

    #[test]
    fn a_part_of_the_desktop_is_no_window_of_the_session() {
        let fx = desktop(false);
        let state = fx.session.state();
        for (id, class, _) in PARTS {
            assert!(state.window(WindowId::new(id)).is_none(), "{class}");
        }
        assert_eq!(state.active_window(), None);
    }

    #[test]
    fn a_dialog_that_names_no_parent_is_listed_and_never_tiled() {
        let fx = desktop(false);
        let dialog = fx.session.state().window(WindowId::new(DIALOG.0)).unwrap();
        assert!(!dialog.placement().is_tiled());
        assert_eq!(
            dialog.window_role(),
            tessera_core::model::WindowRole::Dialog
        );
    }

    #[rstest::rstest]
    #[case::the_restore_may_launch(true)]
    #[case::the_restore_may_not_launch(false)]
    fn an_old_file_leaves_unmanaged_windows_alone_and_reports_them(#[case] launch: bool) {
        let mut fx = desktop(false);
        let launcher = std::rc::Rc::new(installed());
        let file = old_file(&fx);

        fx.session
            .start_restore(file, launcher.clone(), launch)
            .unwrap();

        assert!(!fx.session.restore_in_progress());
        assert_eq!(launcher.launched(), Vec::<LaunchHandle>::new());
        let mut expected = vec![RestoreOutcome::Unmanaged; 7];
        expected[0] = RestoreOutcome::AlreadyPlaced;
        assert_eq!(outcomes(&fx), expected);
        assert_eq!(fx.shared.take(), Vec::<String>::new());
    }

    /// Without the list of the unmanaged windows nothing says whether a missing application is a
    /// part of the desktop, so none is started.
    #[test]
    fn a_restore_that_cannot_list_the_unmanaged_windows_starts_nothing() {
        let mut fx = desktop(true);
        let launcher = std::rc::Rc::new(installed());
        let file = with_missing(saved(&fx), "Plank");

        fx.session
            .start_restore(file, launcher.clone(), true)
            .unwrap();

        assert_eq!(launcher.launched(), Vec::<LaunchHandle>::new());
        assert!(matches!(outcomes(&fx)[1], RestoreOutcome::Failed { .. }));
    }

    /// The type of a program that does not run cannot be read. In an old file its entry can be a
    /// closed dock; a new file holds no such entry, so there it is a window the user pinned.
    #[rstest::rstest]
    #[case::old_file(1, RestoreOutcome::NotRunning, vec![])]
    #[case::new_file(2, RestoreOutcome::TimedOut, vec![gimp()])]
    fn a_pinned_floating_entry_is_launched_only_from_a_new_file(
        #[case] version: u32,
        #[case] outcome: RestoreOutcome,
        #[case] launched: Vec<LaunchHandle>,
    ) {
        let mut fx = desktop(false);
        let clock = fx.manual_clock();
        let launcher = std::rc::Rc::new(installed().with_app(key("Gimp"), gimp()));
        let mut file = with_missing(saved(&fx), "Gimp");
        file.version = version;
        file.entries[1].state.sticky = true;

        fx.session
            .start_restore(file, launcher.clone(), true)
            .unwrap();
        clock.advance(APP_WINDOW_TIMEOUT);
        fx.handle(Input::Tick).unwrap();

        assert_eq!(launcher.launched(), launched);
        assert_eq!(outcomes(&fx)[1], outcome);
    }

    #[test]
    fn a_pinned_floating_window_of_an_old_file_is_placed_while_it_is_open() {
        let mut fx = desktop(false);
        let mut file = saved(&fx);
        file.version = 1;
        file.entries[0].state.sticky = true;
        file.entries[0].slot = SlotPlacement::Floating { frame: None };

        fx.session
            .start_restore(file, std::rc::Rc::new(installed()), true)
            .unwrap();

        let window = fx.session.state().window(WindowId::new(1)).unwrap();
        assert!(window.is_floating());
    }

    #[test]
    fn a_missing_application_is_still_launched_beside_the_panel() {
        let mut fx = desktop(false);
        let launcher = std::rc::Rc::new(installed().with_app(key("Gimp"), gimp()));
        let file = with_missing(old_file(&fx), "Gimp");

        fx.session
            .start_restore(file, launcher.clone(), true)
            .unwrap();

        assert_eq!(launcher.launched(), vec![gimp()]);
    }
}

#[test]
fn working_set_cancel_stops_pending_launch_and_preserves_confirmations() {
    let mut fx = named();
    let clock = fx.manual_clock();
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    let mut desk = with_missing(saved(&fx), "Gimp");
    desk.entries[0].slot = SlotPlacement::Floating { frame: None };
    fx.session
        .start_restore(desk, launcher.clone(), true)
        .unwrap();
    assert!(launcher.launched().is_empty());
    fx.session.cancel_opening();
    clock.advance(Duration::from_secs(2));
    fx.handle(Input::Tick).unwrap();
    assert!(launcher.launched().is_empty());
    assert_eq!(outcomes(&fx)[3], RestoreOutcome::Canceled);
    assert_eq!(outcomes(&fx)[2], RestoreOutcome::AlreadyPlaced);
}

#[test]
fn working_set_aliases_of_one_installed_app_start_only_once() {
    let mut fx = named();
    let launcher = std::rc::Rc::new(
        FakeLauncher::default()
            .with_app(key("Gimp"), gimp())
            .with_app(key("org.gimp.GIMP"), gimp()),
    );
    let desk = with_missing(with_missing(saved(&fx), "Gimp"), "org.gimp.GIMP");
    fx.session
        .start_restore(desk, launcher.clone(), true)
        .unwrap();
    assert_eq!(launcher.launched(), [gimp()]);
}

/// The session file cannot go, and from then on the settings file takes no save either.
#[test]
fn working_set_rename_that_fails_twice_keeps_the_shortcut_on_the_old_name() {
    let config = format!("{CONFIG}session-shortcuts: {{ desk: '<Control><Alt>F9' }}\n");
    let mut fx = fixture_with(&config, Some(snapshot()));
    fx.session.with_feature_access(pro());
    let dir = tempfile::tempdir().unwrap();
    fx.session
        .save_window_session(dir.path(), name("desk"), false, 0)
        .unwrap();
    let original = fx.session.config().session_shortcuts();
    assert!(original.contains_key("desk"));

    let desk = tessera_config::session_path(dir.path(), &name("desk"));
    let work = tessera_config::session_path(dir.path(), &name("work"));
    let settings = fx.config.clone();
    let mut armed = true;
    *fx.shared.on_shortcut_register.lock().unwrap() = Some(Box::new(move || {
        if std::mem::take(&mut armed) {
            std::fs::write(&desk, "{").unwrap();
            tessera_app_test_support::harness::block_saves(&settings);
        }
    }));

    fx.session
        .rename_window_session(dir.path(), &name("desk"), &name("work"))
        .unwrap_err();
    assert!(!work.exists());
    assert_eq!(fx.session.config().session_shortcuts(), original);
}

/// What happens to the frame of the floating window while an application waits to be opened.
#[derive(Clone, Copy, PartialEq)]
enum FloatingFrame {
    /// The entry has no frame, so the window is in place once it floats.
    NotSaved,
    ConnectionLost,
    /// The window is never seen at its frame.
    GoesBack,
}

#[rstest::rstest]
#[case::confirmed(FloatingFrame::NotSaved)]
#[case::failed(FloatingFrame::ConnectionLost)]
#[case::quiet(FloatingFrame::GoesBack)]
fn working_set_waits_for_placement_before_resolving(#[case] frame: FloatingFrame) {
    use tessera_core::saved_session::RelativeRect;
    let mut fx = named();
    if frame == FloatingFrame::GoesBack {
        fx.every_window_goes_back();
    }
    let clock = fx.manual_clock();
    let launcher = std::rc::Rc::new(FakeLauncher::default().with_app(key("Gimp"), gimp()));
    let mut desk = with_missing(saved(&fx), "Gimp");
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: (frame != FloatingFrame::NotSaved).then_some(RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    fx.session
        .start_restore(desk, launcher.clone(), true)
        .unwrap();
    assert!(launcher.resolved().is_empty());
    // The first tick sees the change to floating and can now request the frame.
    clock.advance(Duration::from_millis(500));
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() =
        frame == FloatingFrame::ConnectionLost;
    let mut tick = |after: Duration, sends: bool| {
        clock.advance(after);
        let ticked = fx.handle(Input::Tick).map(drop);
        if sends && frame == FloatingFrame::ConnectionLost {
            assert_eq!(
                ticked.unwrap_err().detail(),
                Some("request-failed: operation=window_move detail=mock connection lost")
            );
        } else {
            ticked.unwrap();
        }
    };
    tick(Duration::ZERO, true);
    if frame != FloatingFrame::NotSaved {
        tick(Duration::from_millis(1999), true);
        assert!(launcher.resolved().is_empty());
        assert!(launcher.launched().is_empty());
        tick(Duration::from_millis(1), false);
    }
    assert_eq!(launcher.resolved(), [key("Gimp")]);
    assert_eq!(launcher.launched(), [gimp()]);
    if frame == FloatingFrame::ConnectionLost {
        tick(Duration::from_millis(500), false);
        tick(Duration::from_secs(2), false);
    }
    fx.session.cancel_opening();
    let result = outcomes(&fx);
    match frame {
        FloatingFrame::NotSaved => assert_eq!(result[0], RestoreOutcome::Placed),
        FloatingFrame::ConnectionLost => {
            assert!(matches!(result[0], RestoreOutcome::Failed { .. }));
        }
        FloatingFrame::GoesBack => assert_eq!(result[0], RestoreOutcome::Canceled),
    }
}

#[test]
fn rename_keeps_a_valid_session_edited_during_shortcut_registration() {
    let config = format!("{CONFIG}session-shortcuts: {{ desk: '<Control><Alt>F9' }}\n");
    let mut fx = fixture_with(&config, Some(snapshot()));
    fx.session.with_feature_access(pro());
    let dir = tempfile::tempdir().unwrap();
    fx.session
        .save_window_session(dir.path(), name("desk"), false, 0)
        .unwrap();
    let original = fx.session.config().session_shortcuts();
    let desk = tessera_config::session_path(dir.path(), &name("desk"));
    let mut edited = std::fs::read(&desk).unwrap();
    edited.push(b'\n');
    let expected = edited.clone();
    let source = desk.clone();
    let mut armed = true;
    *fx.shared.on_shortcut_register.lock().unwrap() = Some(Box::new(move || {
        if std::mem::take(&mut armed) {
            std::fs::write(&source, &edited).unwrap();
        }
    }));
    assert_eq!(
        refused(
            fx.session
                .rename_window_session(dir.path(), &name("desk"), &name("work"))
        ),
        message_ids::ERROR_SESSION_WRITE
    );
    assert_eq!(std::fs::read(desk).unwrap(), expected);
    assert!(!tessera_config::session_path(dir.path(), &name("work")).exists());
    assert_eq!(fx.session.config().session_shortcuts(), original);
}

#[test]
fn a_window_moved_to_another_monitor_during_restore_stays_there() {
    use tessera_core::saved_session::RelativeRect;
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = SavedSession {
        entries: vec![saved(&fx).entries[0].clone()],
        ..saved(&fx)
    };
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: Some(RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(1), Duration::from_secs(60));
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    clock.advance(Duration::from_millis(500));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.restore_in_progress());
    // The person drags window 1 to monitor B before the floating frame finishes.
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .output = Some(SCREEN_B);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .frame = rect(1100, 100, 400, 300);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .client = rect(1100, 100, 400, 300);
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame: rect(1100, 100, 400, 300),
    });
    fx.shared.take();
    fx.handle(Input::Tick).unwrap();
    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx), [RestoreOutcome::MovedByUser]);
    let log = fx.shared.take();
    assert!(
        !log.iter()
            .any(|line| line.starts_with("geometry:1:0,") || line.starts_with("geometry:1:10,")),
        "the restore must not pull window 1 back to monitor A: {log:?}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .output,
        output_id(&fx.session, "B")
    );
}

#[test]
fn a_window_moved_to_another_workspace_during_restore_stays_there() {
    use tessera_core::saved_session::RelativeRect;
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = SavedSession {
        entries: vec![saved(&fx).entries[0].clone()],
        ..saved(&fx)
    };
    desk.entries[0].workspace = Some(tessera_core::saved_session::WorkspacePlacement {
        index: 0,
        name: "1".into(),
    });
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: Some(RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(1), Duration::from_secs(60));
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    clock.advance(Duration::from_millis(500));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.restore_in_progress());
    // The person moves window 1 to workspace 2 before the floating frame finishes.
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .membership = tessera_core::WorkspaceId::new(1).into();
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame: rect(10, 10, 400, 300),
    });
    fx.shared.take();
    fx.handle(Input::Tick).unwrap();
    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx), [RestoreOutcome::MovedByUser]);
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|line| line.starts_with("workspace:1:")),
        "the restore must not pull window 1 back to workspace 0: {log:?}"
    );
}

#[test]
fn a_window_moved_to_a_third_monitor_while_moving_during_restore_stays_there() {
    let mut desktop = snapshot();
    desktop.screen = rect(0, 0, 3000, 800);
    let screen_c = tessera_backend::OutputId::new(3);
    desktop.outputs.push(tessera_backend::OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: screen_c,
        name: "C".into(),
        connector: None,
        frame: Some(rect(2000, 0, 1000, 800)),
        primary: false,
        connected: true,
    });
    let mut fx = fixture_with(CONFIG, Some(desktop));
    fx.session.with_feature_access(pro());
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
    let _clock = fx.manual_clock();
    let mut desk = saved(&fx);
    let output_b = desk.entries[2].output.clone();
    desk.entries.truncate(1);
    assert_ne!(desk.entries[0].output, output_b);
    desk.entries[0].output = output_b;
    desk.entries[0].slot = SlotPlacement::Tiled { order: 0 };
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(1), Duration::from_secs(60));
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    assert!(fx.session.restore_in_progress());
    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .intent
            .output
            .is_some()
    );
    // The person moves window 1 to monitor C while the move order toward monitor B is still out.
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let first = &mut inventory.as_mut().unwrap().windows[0];
        first.output = Some(screen_c);
        first.frame = rect(2100, 100, 400, 300);
        first.client = rect(2100, 100, 400, 300);
    }
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame: rect(2100, 100, 400, 300),
    });
    fx.shared.take();
    fx.handle(Input::Tick).unwrap();
    assert!(!fx.session.restore_in_progress());
    assert_eq!(outcomes(&fx), [RestoreOutcome::MovedByUser]);
    let log = fx.shared.take();
    assert!(
        !log.iter()
            .any(|line| line.starts_with("geometry:1:0,") || line.starts_with("geometry:1:1000,")),
        "the restore must not pull window 1 back to monitor A or B: {log:?}"
    );
    let moved = fx.session.state().window(WindowId::new(1)).unwrap();
    assert_eq!(moved.observed.output, output_id(&fx.session, "C"));
    assert!(moved.intent.output.is_none());
}

#[test]
fn a_denied_move_to_the_saved_monitor_is_not_reported_as_moved_by_user() {
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = saved(&fx);
    let other = desk.entries.last().unwrap().output.clone();
    desk.entries.truncate(1);
    assert_ne!(desk.entries[0].output, other);
    desk.entries[0].output = other;
    desk.entries[0].slot = SlotPlacement::Floating { frame: None };
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(1));
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    // The window never left monitor A because the backend refused the move; it keeps its retry
    // budget and reports the refusal rather than MovedByUser.
    for _ in 0..3 {
        clock.advance(Duration::from_millis(500));
        fx.handle(Input::Tick).unwrap();
        assert!(fx.session.restore_in_progress());
    }
    clock.advance(Duration::from_secs(2));
    fx.handle(Input::Tick).unwrap();
    assert!(!fx.session.restore_in_progress());
    assert_eq!(
        outcomes(&fx),
        [RestoreOutcome::Failed {
            error: message_ids::ERROR_APP_OPERATION_REQUEST_FAILED
                .as_str()
                .to_owned(),
        }]
    );
}

#[test]
fn a_monitor_unplug_during_restore_is_not_reported_as_moved_by_user() {
    use tessera_core::saved_session::RelativeRect;
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = SavedSession {
        entries: vec![saved(&fx).entries[2].clone()],
        ..saved(&fx)
    };
    // Window 3 was saved floating on monitor B.
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: Some(RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(3), Duration::from_secs(60));
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    clock.advance(Duration::from_millis(500));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.restore_in_progress());
    // Monitor B unplugs; the desktop moves window 3 to monitor A.
    let mut unplugged = snapshot();
    unplugged.outputs.retain(|output| output.output != SCREEN_B);
    unplugged.screen = rect(0, 0, 1000, 800);
    unplugged.windows[2].output = Some(SCREEN_A);
    unplugged.windows[2].frame = rect(50, 50, 400, 300);
    unplugged.windows[2].client = rect(50, 50, 400, 300);
    *fx.shared.inventory.lock().unwrap() = Some(unplugged);
    fx.push_event(BackendEvent::OutputsChanged);
    clock.advance(Duration::from_millis(500));
    fx.handle(Input::Tick).unwrap();
    if !fx.session.restore_in_progress() {
        assert_ne!(outcomes(&fx), [RestoreOutcome::MovedByUser]);
    } else {
        // Still placing against surviving monitor A, never abandoned as MovedByUser.
        fx.session.cancel_opening();
        assert_eq!(outcomes(&fx), [RestoreOutcome::Canceled]);
    }
}
