// SPDX-License-Identifier: GPL-3.0-or-later
use crate::fake_application::{Callback, activate, application, own};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_app::wiring::{
    App, REOPEN_BACKEND_ACTION, claim_application, configure_preferences, install_reopen_action,
};
use tessera_app::{StartupMode, message_ids};
use tessera_app_test_support::{ISOLATED_FACTORY, XFWM4_SLUG};
use tessera_backend::BackendRegistry;
use tessera_ui::PREFERENCES_ACTION;

type ReopenFixture = (Rc<RefCell<App>>, Callback, tempfile::TempDir);

#[test]
fn a_foreign_application_id_is_refused_before_registering() {
    let (handle, seen) = application(Some("org.example.Other"), false, Ok(()));
    let error = claim_application(&handle, StartupMode::Preferences)
        .expect_err("a foreign id must not claim the instance");
    assert_eq!(error.message_id(), message_ids::APPLICATION_ID);
    assert_eq!(error.detail(), Some("org.example.Other"));
    assert_eq!(seen.registered.get(), 0, "nothing was registered");

    let (handle, _) = application(None, false, Ok(()));
    let error = claim_application(&handle, StartupMode::Controller)
        .expect_err("an application without id must not claim the instance");
    assert_eq!(error.message_id(), message_ids::APPLICATION_ID);
    assert_eq!(error.detail(), Some("none"));
}

#[test]
fn a_registration_failure_is_reported_with_its_reason() {
    let (handle, _) = application(
        Some(tessera_app::APPLICATION_ID),
        false,
        Err("bus gone".into()),
    );
    let error = claim_application(&handle, StartupMode::Preferences)
        .expect_err("a failed registration is an error");
    assert_eq!(error.message_id(), message_ids::GTK);
    assert_eq!(error.detail(), Some("bus gone"));
}

#[test]
fn the_preferences_mode_presents_the_window_on_the_first_activation() {
    let (handle, seen) = own(false);
    assert!(!claim_application(&handle, StartupMode::Preferences).expect("claim"));
    assert_eq!(seen.registered.get(), 1);
    assert_eq!(
        seen.activations.get(),
        0,
        "a local instance activates nothing"
    );
    assert!(seen.actions.borrow().is_empty());

    activate(&seen);
    assert_eq!(*seen.actions.borrow(), [PREFERENCES_ACTION]);
    activate(&seen);
    assert_eq!(
        seen.actions.borrow().len(),
        2,
        "every activation presents it"
    );
}

#[test]
fn the_controller_mode_swallows_only_the_first_activation() {
    let (handle, seen) = own(false);
    assert!(!claim_application(&handle, StartupMode::Controller).expect("claim"));
    assert_eq!(seen.activations.get(), 0);

    activate(&seen);
    assert!(
        seen.actions.borrow().is_empty(),
        "the autostart activation shows no window"
    );
    activate(&seen);
    assert_eq!(*seen.actions.borrow(), [PREFERENCES_ACTION]);
    activate(&seen);
    assert_eq!(seen.actions.borrow().len(), 2);
}

#[test]
fn a_start_without_the_backend_permission_opens_no_window() {
    let (handle, seen) = own(false);
    let mode = StartupMode::Preferences.on_start(true);
    assert!(!claim_application(&handle, mode).expect("claim"));

    activate(&seen);
    assert!(
        seen.actions.borrow().is_empty(),
        "the launch activation shows no window while the permission is missing"
    );
    activate(&seen);
    assert_eq!(
        *seen.actions.borrow(),
        [PREFERENCES_ACTION],
        "a later activation still presents Preferences"
    );
}

#[test]
fn a_start_with_the_backend_permission_keeps_its_mode() {
    for mode in [
        StartupMode::Preferences,
        StartupMode::Controller,
        StartupMode::PreferencesWindow(None),
    ] {
        assert_eq!(mode.on_start(false), mode);
    }
    assert_eq!(
        StartupMode::PreferencesWindow(None).on_start(true),
        StartupMode::PreferencesWindow(None),
        "the window a running controller asked for still opens"
    );
}

#[test]
fn a_remote_instance_forwards_an_activation_only_when_it_presents_preferences() {
    let (handle, seen) = own(true);
    assert!(claim_application(&handle, StartupMode::Preferences).expect("claim"));
    assert_eq!(
        seen.activations.get(),
        1,
        "the running controller is asked to show"
    );
    assert!(
        seen.actions.borrow().is_empty(),
        "a preferences launch forwards no reopen request"
    );

    let (handle, seen) = own(true);
    assert!(claim_application(&handle, StartupMode::Controller).expect("claim"));
    assert_eq!(
        seen.activations.get(),
        0,
        "an autostart duplicate shows no window"
    );
    assert_eq!(
        *seen.actions.borrow(),
        [REOPEN_BACKEND_ACTION],
        "an autostart duplicate asks the live instance to re-run backend selection"
    );
}

/// A backend factory whose probe is degraded (no tiling operation) until
/// `full` is set, counting how many sessions it opened.
struct Degradable {
    full: std::sync::atomic::AtomicBool,
    opens: std::sync::atomic::AtomicUsize,
}

impl Degradable {
    const fn new(full: bool) -> Self {
        Self {
            full: std::sync::atomic::AtomicBool::new(full),
            opens: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl tessera_backend::BackendFactory for Degradable {
    fn id(&self) -> tessera_backend::BackendSlug {
        XFWM4_SLUG
    }

    fn probe(&self) -> tessera_backend::registry::Probe {
        use std::sync::atomic::Ordering::SeqCst;
        if self.full.load(SeqCst) {
            ISOLATED_FACTORY.probe()
        } else {
            tessera_backend::registry::Probe::available(tessera_backend::OperationSet::empty())
        }
    }

    fn open(
        &self,
        probe: &tessera_backend::registry::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        self.opens.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ISOLATED_FACTORY.open(probe)
    }
}

/// Loads a session on `factory`, registers the reopen action on a fake
/// application, and returns the session, the recorded callback and the
/// tempdir guarding the configuration.
fn session_with_reopen_action(factory: &'static Degradable) -> ReopenFixture {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let registry = BackendRegistry::new().register(factory);
    let (session, _) =
        App::load_with_registry(dir.path().join("tessera.yml"), "en", &registry).expect("session");
    let session = Rc::new(RefCell::new(session));
    let (handle, seen) = own(false);
    install_reopen_action(&handle, &session);
    let added = seen.added.borrow();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].0, REOPEN_BACKEND_ACTION);
    (session, Rc::clone(&added[0].1), dir)
}

struct Mute;

impl tessera_ui::NotificationStrategy for Mute {
    fn try_deliver(
        &self,
        _: &str,
        _: &tessera_ui::hud::HudNotice,
    ) -> Result<(), tessera_ui::NotificationError> {
        Ok(())
    }
}

/// The controller's own preferences wiring registers the reopen action,
/// not just the helper a test calls directly.
#[test]
fn configure_preferences_registers_the_reopen_action() {
    static FACTORY: Degradable = Degradable::new(true);
    let dir = tempfile::tempdir().expect("temporary config tree");
    let registry = BackendRegistry::new().register(&FACTORY);
    let (session, _) =
        App::load_with_registry(dir.path().join("tessera.yml"), "en", &registry).expect("session");
    let session = Rc::new(RefCell::new(session));
    let notifier = Rc::new(RefCell::new(tessera_ui::Notifier::with_strategies(
        tessera_settings::NotificationStyle::Hud,
        Rc::new(Mute),
        Rc::new(Mute),
    )));
    let (handle, seen) = own(false);

    configure_preferences(
        &handle,
        &session,
        &notifier,
        &Rc::new(Cell::new("en")),
        |_| Ok(()),
    );

    let added = seen.added.borrow();
    assert_eq!(
        added
            .iter()
            .filter(|(name, _)| name == REOPEN_BACKEND_ACTION)
            .count(),
        1,
        "the controller wiring registers {REOPEN_BACKEND_ACTION}"
    );
}

#[test]
fn the_reopen_action_re_runs_backend_selection_on_a_degraded_session() {
    use std::sync::atomic::Ordering::SeqCst;
    static FACTORY: Degradable = Degradable::new(false);
    let (session, reopen, _dir) = session_with_reopen_action(&FACTORY);
    assert!(
        !session.borrow().missing_tiling_operations().is_empty(),
        "the session started degraded"
    );
    let opened = FACTORY.opens.load(SeqCst);

    FACTORY.full.store(true, SeqCst);
    reopen();

    assert_eq!(FACTORY.opens.load(SeqCst), opened + 1, "selection re-ran");
    assert!(session.borrow().missing_tiling_operations().is_empty());
}

#[test]
fn the_reopen_action_leaves_a_healthy_session_untouched() {
    use std::sync::atomic::Ordering::SeqCst;
    static FACTORY: Degradable = Degradable::new(true);
    let (session, reopen, _dir) = session_with_reopen_action(&FACTORY);
    assert!(session.borrow().missing_tiling_operations().is_empty());
    let opened = FACTORY.opens.load(SeqCst);

    reopen();

    assert_eq!(
        FACTORY.opens.load(SeqCst),
        opened,
        "a healthy session keeps its backend and shortcut grabs"
    );
}
