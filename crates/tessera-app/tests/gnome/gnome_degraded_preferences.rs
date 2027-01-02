// SPDX-License-Identifier: GPL-3.0-or-later
//! A waiting session offers integration setup without claiming any operation.
// linux-only: the GNOME backend is only served on Linux (macOS: error-app-platform-unsupported-backend)

#[allow(unused_imports)]
use crate::common;

use tessera_app::platform::{SessionFacts, backend_registry_for};
use tessera_app::wiring::{App, preferences_model};
use tessera_backend::{BackendOperation, BackendSlug};
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::{
    Confirmed, IntegrationError, IntegrationKind, IntegrationOutcome, IntegrationProvider,
    IntegrationState, IntegrationStatus,
};

/// An integration that reports the extension absent and installs nothing.
struct Absent;

impl IntegrationProvider for Absent {
    fn status(&self) -> IntegrationStatus {
        IntegrationStatus {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                tessera_i18n::ids::UI_SECTION_INTEGRATION,
            ),
            state: IntegrationState::Absent,
            location: "/data/gnome-shell/extensions/tessera".to_owned(),
        }
    }

    fn apply(&self, _: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        unreachable!("the model is built, nothing is confirmed")
    }
}

#[test]
fn the_window_opens_on_the_page_that_offers_the_install() {
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _) =
        App::load_with_registry(dir.path().join("config.yml"), "en", &gnome_registry()).unwrap();
    assert_eq!(
        preferences_model(&session).active_tab,
        PreferenceTab::Session,
        "with no integration to offer, the window opens as it always does"
    );
    session.bind_ui(tessera_app::wiring::UiBinding {
        integration: Some(std::sync::Arc::new(Absent)),
        ..tessera_app::wiring::UiBinding::new(tessera_ui::Design::Gnome)
    });
    let model = preferences_model(&session);
    assert_eq!(model.active_tab, PreferenceTab::Session);
    assert!(model.debug.integration.is_some());
}

fn gnome_registry() -> tessera_backend::BackendRegistry {
    let facts = SessionFacts::default()
        .with_desktop(Some("GNOME"))
        .with_session_type(Some("wayland"))
        .with_display(None);
    backend_registry_for(facts).expect("GNOME/wayland is served")
}

fn config() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    (dir, path)
}

#[test]
fn the_daemon_waits_in_a_gnome_session_without_the_extension() {
    let (_dir, path) = config();
    let waiting = App::load_with_registry(path, "en", &gnome_registry());
    assert!(waiting.is_ok());
}

#[test]
fn the_preferences_window_opens_unreachable_and_claims_nothing() {
    let (_dir, path) = config();
    let (session, _) = App::load_with_registry(path, "en", &gnome_registry())
        .expect("preferences open without the extension");

    let backend = session.backend();
    assert_eq!(backend.id(), BackendSlug::new("gnome_wayland"));
    for operation in BackendOperation::ALL {
        assert!(
            !backend.capabilities().is_available(operation),
            "{operation} must not be claimed"
        );
    }
    assert!(!session.state().policy.tiling_enabled, "tiling stays off");
    assert!(
        !session.missing_tiling_operations().is_empty(),
        "the Diagnostics page lists what is missing"
    );

    let model = preferences_model(&session);
    assert!(
        !model.debug.window_manager_reachable(),
        "the controls that act through the window manager are disabled"
    );
    let facts = model.debug.backend.expect("the report names the backend");
    assert_eq!(facts.id, "gnome_wayland");
    assert!(!facts.experimental, "GNOME is a verified backend");
    assert!(
        facts
            .capabilities
            .iter()
            .all(|(_, code)| *code == "unavailable")
    );
}

#[test]
fn only_kde_wayland_waits_while_xfce_requires_a_window_manager() {
    let sessions = [("XFCE", "x11", Some(":99")), ("KDE", "wayland", None)];
    for (desktop, session_type, display) in sessions {
        let facts = SessionFacts::default()
            .with_desktop(Some(desktop))
            .with_session_type(Some(session_type))
            .with_display(display);
        let registry = backend_registry_for(facts)
            .unwrap_or_else(|error| panic!("{desktop}/{session_type} must be served: {error}"));
        assert!(
            registry.select_unreachable().is_ok()
                == (desktop == "KDE" && registry.select_diagnostic().is_err()),
            "{desktop}/{session_type}: only a missing integration permits waiting"
        );
        let reachable = registry.select_diagnostic().is_ok();
        let (_dir, path) = config();
        let loaded = App::load_with_registry(path, "en", &registry);
        if desktop == "KDE" && !reachable {
            assert!(loaded.is_ok());
            continue;
        }
        if reachable {
            let (session, _) = loaded.unwrap_or_else(|error| {
                panic!("{desktop}/{session_type}: a reachable window system opens: {error}")
            });
            assert!(
                BackendOperation::ALL
                    .into_iter()
                    .any(|operation| session.backend().capabilities().is_available(operation)),
                "{desktop}/{session_type}: preferences must not open unreachable"
            );
        } else {
            let error = loaded
                .err()
                .unwrap_or_else(|| panic!("{desktop}/{session_type}: preferences must refuse"));
            assert_eq!(
                error.message_id(),
                tessera_app::message_ids::BACKEND,
                "{desktop}/{session_type}: the refusal is the backend start error"
            );
        }
    }
}

/// A GNOME factory whose component can appear later: its probe follows `present`, and its
/// inspection session reads what the shared fake reports (a failing inventory is the dial
/// that does not connect yet).
struct Appearing {
    opens: std::sync::atomic::AtomicUsize,
    shared: std::sync::Arc<common::Shared>,
    present: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// How many times the session asked this factory whether its component is usable.
    probes: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl tessera_backend::BackendFactory for Appearing {
    fn id(&self) -> tessera_backend::BackendSlug {
        BackendSlug::new("gnome_wayland")
    }

    fn probe(&self) -> tessera_backend::Probe {
        self.probes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.present.load(std::sync::atomic::Ordering::SeqCst) {
            tessera_backend::Probe::available(common::INTERACTIVE_WINDOW_OPERATIONS)
        } else {
            tessera_backend::Probe::unavailable(
                tessera_backend::UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::ShellExtension,
                },
            )
        }
    }

    fn open(
        &self,
        _: &tessera_backend::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        Ok(Box::new(common::Driver(std::sync::Arc::clone(
            &self.shared,
        ))))
    }

    fn open_inspection(
        &self,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, tessera_backend::BackendError> {
        self.opens.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.open(&self.probe())
    }
}

#[test]
fn a_degraded_session_stays_inert_until_the_normal_selection_accepts_the_extension() {
    use std::sync::atomic::Ordering;
    let shared = std::sync::Arc::new(common::Shared::default());
    let present = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    static FACTORY: std::sync::OnceLock<Appearing> = std::sync::OnceLock::new();
    let registry =
        tessera_backend::BackendRegistry::new().register(FACTORY.get_or_init(|| Appearing {
            opens: Default::default(),
            shared: std::sync::Arc::clone(&shared),
            present: std::sync::Arc::clone(&present),
            probes: Default::default(),
        }));
    let (_dir, path) = config();
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("opens degraded");
    let claims_nothing = |session: &App| {
        BackendOperation::ALL
            .into_iter()
            .all(|operation| !session.backend().capabilities().is_available(operation))
    };
    let tick = |session: &mut App| session.handle(common::Input::Tick).result.unwrap();

    // The dial does not connect: ticks observe nothing and nothing is mutated.
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    tick(&mut session);
    assert!(claims_nothing(&session));
    assert!(!session.state().policy.tiling_enabled);
    assert!(shared.take().is_empty(), "no operation reached the backend");

    // The observer reconnects but the normal selection still refuses (integrity not
    // validated): the session claims nothing and tiling stays off.
    *shared.faults.fail_snapshot.lock().unwrap() = false;
    tick(&mut session);
    assert!(
        claims_nothing(&session),
        "a snapshot alone proves no operation"
    );
    assert!(!session.state().policy.tiling_enabled);

    // The component is fixed and reconnects (the Shell restarted): a new connection asks
    // again, the normal selection accepts, and the session claims what the backend announces.
    present.store(true, Ordering::SeqCst);
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    tick(&mut session);
    *shared.faults.fail_snapshot.lock().unwrap() = false;
    tick(&mut session);
    assert!(
        session
            .backend()
            .capabilities()
            .is_available(BackendOperation::WindowMove),
        "after the validated selection the operations are real"
    );
}

#[test]
fn a_refused_selection_is_asked_once_not_on_every_tick() {
    use std::sync::atomic::Ordering;
    let shared = std::sync::Arc::new(common::Shared::default());
    let probes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    static FACTORY: std::sync::OnceLock<Appearing> = std::sync::OnceLock::new();
    let registry =
        tessera_backend::BackendRegistry::new().register(FACTORY.get_or_init(|| Appearing {
            opens: Default::default(),
            shared,
            present: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            probes: std::sync::Arc::clone(&probes),
        }));
    let (_dir, path) = config();
    use tracing_subscriber::prelude::*;
    struct Warnings(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Warnings {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            if *event.metadata().level() == tracing::Level::WARN
                && event.metadata().target().ends_with("lifecycle::backend")
            {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    let warnings = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let _guard = tracing::subscriber::set_default(
        tracing_subscriber::registry().with(Warnings(warnings.clone())),
    );
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("opens degraded");

    // The observer is connected from the first tick and the selection keeps refusing.
    session.handle(common::Input::Tick).result.unwrap();
    let after_first = probes.load(Ordering::SeqCst);
    for _ in 0..50 {
        session.handle(common::Input::Tick).result.unwrap();
    }
    assert_eq!(FACTORY.get().unwrap().opens.load(Ordering::SeqCst), 1);
    assert_eq!(warnings.load(Ordering::SeqCst), 1);
    assert_eq!(
        probes.load(Ordering::SeqCst),
        after_first,
        "a refusal that did not change was probed again"
    );
}

#[test]
fn integration_provider_follows_wayland_desktop() {
    use tessera_app_test_support::test_env::{is_rerun, rerun_with_env};
    if !is_rerun() {
        let test = "gnome_degraded_preferences::integration_provider_follows_wayland_desktop";
        assert!(rerun_with_env(&["--exact", test], &[], &[]).success());
        return;
    }
    for (desktop, protocol, offered) in [
        ("GNOME", "wayland", true),
        ("KDE", "wayland", true),
        ("XFCE", "x11", false),
        ("KDE", "x11", false),
    ] {
        let facts = SessionFacts::default()
            .with_desktop(Some(desktop))
            .with_session_type(Some(protocol));
        assert_eq!(
            tessera_app::platform::integration_for(facts).is_some(),
            offered,
            "{desktop} {protocol}"
        );
    }
}
