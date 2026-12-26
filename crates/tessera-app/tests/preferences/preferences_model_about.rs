// SPDX-License-Identifier: GPL-3.0-or-later
use crate::fake_application::own;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use tessera_app::platform::SessionEnvironment;
use tessera_app::wiring::{App, UiBinding, install_reopen_action, preferences_model};
use tessera_app_test_support::harness::session::{scripted_session, session_with_config};
use tessera_app_test_support::{ISOLATED_FACTORY, XFWM4_SLUG};
use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendFactory, EnvironmentDebugInfo,
    InspectionFacet, SessionDriver, WindowDebugInfo,
};

/// A backend that names its window manager when asked, counting the asks. Without `full` it
/// offers no tiling operation, so a session on it is degraded.
struct Named {
    name: Mutex<&'static str>,
    reads: AtomicUsize,
    full: AtomicBool,
}

impl Named {
    const fn new(name: &'static str, full: bool) -> Self {
        Self {
            name: Mutex::new(name),
            reads: AtomicUsize::new(0),
            full: AtomicBool::new(full),
        }
    }
}

struct NamedDriver(Box<dyn SessionDriver>, &'static Named);

impl SessionDriver for NamedDriver {
    fn snapshot(&self) -> Result<tessera_backend::Snapshot, BackendError> {
        self.0.snapshot()
    }
    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.0.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }
    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        self.0.screen_space()
    }
    fn native_drag_tiling(&self) -> bool {
        self.0.native_drag_tiling()
    }
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.0.as_ref())
    }
    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        Some(self)
    }
}

impl InspectionFacet for NamedDriver {
    fn windows(
        &self,
        _: tessera_backend::InspectionRequest,
        _: &tessera_core::rules::WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Ok(Vec::new())
    }
    fn apps(
        &self,
        _: tessera_backend::InspectionScope,
        _: &tessera_core::rules::WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        Ok(Vec::new())
    }
    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        self.1.reads.fetch_add(1, SeqCst);
        Ok(EnvironmentDebugInfo {
            window_manager: Some((*self.1.name.lock().unwrap()).to_owned()),
            ..EnvironmentDebugInfo::default()
        })
    }
}

struct NamedBackend(&'static Named);

impl BackendFactory for NamedBackend {
    fn id(&self) -> tessera_backend::BackendSlug {
        XFWM4_SLUG
    }
    fn probe(&self) -> tessera_backend::registry::Probe {
        if self.0.full.load(SeqCst) {
            ISOLATED_FACTORY.probe()
        } else {
            tessera_backend::registry::Probe::available(tessera_backend::OperationSet::empty())
        }
    }
    fn open(
        &self,
        probe: &tessera_backend::registry::Probe,
    ) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(NamedDriver(ISOLATED_FACTORY.open(probe)?, self.0)))
    }
}

/// A [`Named`] backend and its factory on statics of their own: the statics belong to one test.
macro_rules! window_manager {
    ($name:expr, $full:expr) => {{
        static STATE: Named = Named::new($name, $full);
        static FACTORY: NamedBackend = NamedBackend(&STATE);
        (&STATE, &FACTORY)
    }};
}

/// A session whose backend names `name` as its window manager.
fn session_named(factory: &'static NamedBackend) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    (dir, scripted_session(path, factory))
}

/// The open preferences window rebuilds this snapshot every second, and the macOS
/// `environment` enumerates every window: the window manager is read when the backend
/// opens, never per snapshot, and a reopened backend names its own.
#[test]
fn the_window_manager_is_read_once_per_backend_opening() {
    let (backend, factory) = window_manager!("First WM", false);
    let (_dir, session) = session_named(factory);
    let session = Rc::new(RefCell::new(session));
    let window_manager = || preferences_model(&session.borrow()).about.window_manager;

    assert_eq!(
        window_manager(),
        tessera_ui::preferences::WindowManagerId::Named("First WM".to_owned())
    );
    let reads = backend.reads.load(SeqCst);
    for _ in 0..5 {
        let _ = window_manager();
    }
    assert_eq!(
        backend.reads.load(SeqCst),
        reads,
        "a snapshot reads no environment"
    );

    *backend.name.lock().unwrap() = "Second WM";
    backend.full.store(true, SeqCst);
    let (application, seen) = own(false);
    install_reopen_action(&application, &session);
    let reopen = Rc::clone(&seen.added.borrow()[0].1);
    reopen();
    assert_eq!(
        window_manager(),
        tessera_ui::preferences::WindowManagerId::Named("Second WM".to_owned())
    );
}

/// The About facts come from the session; the one the session does not
/// know stays empty instead of being invented.
#[test]
fn the_about_facts_come_from_the_session_and_unknown_ones_stay_empty() {
    let (_dir, mut session) = session_with_config("");
    let x11 = SessionEnvironment {
        session_type: Some("x11".to_owned()),
        ..SessionEnvironment::default()
    };
    session.bind_ui(UiBinding {
        environment: x11,
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });

    let before = preferences_model(&session).about;
    assert_eq!(before.ui_provider, "", "no provider was reported yet");
    assert_eq!(
        before.session,
        tessera_ui::preferences::SessionKind::Desktop {
            desktop: None,
            display: Some(tessera_ui::preferences::DisplayServer::X11),
        }
    );
    assert_eq!(before.language, tessera_i18n::language_name("en"));
    assert_eq!(
        before.window_manager,
        tessera_ui::preferences::WindowManagerId::Named(
            tessera_app_test_support::XFWM4_SLUG.as_str().to_owned()
        ),
        "a backend that cannot inspect names itself"
    );
    session.bind_ui(UiBinding::new(tessera_ui::Design::Gnome));
    let none = preferences_model(&session).about;
    assert_eq!(
        none.session,
        tessera_ui::preferences::SessionKind::Unreported,
        "no session type is not guessed"
    );
    session.bind_ui(UiBinding {
        native_session: tessera_ui::preferences::SessionKind::Windows { major: 11 },
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    assert_eq!(
        preferences_model(&session).about.session,
        tessera_ui::preferences::SessionKind::Windows { major: 11 },
        "no session type falls back to the session the OS named (a926ebec9)"
    );
    assert_eq!(
        preferences_model(&session)
            .about
            .session
            .text(&tessera_i18n::Localizer::with_locale("en")),
        "Windows 11"
    );

    session.bind_ui(UiBinding {
        choice: Some(tessera_ui::UiChoice {
            id: tessera_ui::UiProviderId::GTK,
            fallback: None,
        }),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    assert_eq!(preferences_model(&session).about.ui_provider, "gtk");
}

/// The model is built from the environment the session was given, not
/// from the process: no `std::env` is touched or needed.
#[test]
fn the_model_states_the_session_environment_it_was_given() {
    let (_dir, mut session) = session_with_config("");
    session.bind_ui(UiBinding {
        environment: SessionEnvironment {
            session_type: Some("wayland".to_owned()),
            ..SessionEnvironment::default()
        },
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });

    assert_eq!(
        preferences_model(&session).about.session,
        tessera_ui::preferences::SessionKind::Desktop {
            desktop: None,
            display: Some(tessera_ui::preferences::DisplayServer::Wayland),
        }
    );

    session.bind_ui(UiBinding::new(tessera_ui::Design::Gnome));
    assert_eq!(
        preferences_model(&session).about.session,
        tessera_ui::preferences::SessionKind::Unreported,
        "an environment without a session type states none"
    );
}

/// The GNOME profile states the chips the way the design names them; any other desktop
/// states what its session reported.
#[test]
fn the_about_chips_follow_the_desktop_profile() {
    let (_, factory) = window_manager!("GNOME Shell", true);
    let (_dir, mut session) = session_named(factory);
    session.bind_ui(UiBinding {
        environment: SessionEnvironment {
            desktop: Some("ubuntu:GNOME".to_owned()),
            session_type: Some("wayland".to_owned()),
            ..SessionEnvironment::default()
        },
        toolkit: Some("libadwaita 1.10.0".to_owned()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    let gnome = preferences_model(&session).about;
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(gnome.ui_provider, "GTK 4 · libadwaita");
    assert_eq!(
        gnome.session,
        tessera_ui::preferences::SessionKind::desktop(Some("GNOME"), Some("wayland"))
    );
    assert_eq!(
        gnome.window_manager.text(&localizer),
        localizer.text("ui-about-gnome-shell-extension")
    );

    let (_, factory) = window_manager!("Xfwm4", true);
    let (_dir, mut session) = session_named(factory);
    session.bind_ui(UiBinding {
        environment: SessionEnvironment {
            desktop: Some("XFCE".to_owned()),
            session_type: Some("x11".to_owned()),
            ..SessionEnvironment::default()
        },
        toolkit: Some("GTK 4.24.1".to_owned()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    let xfce = preferences_model(&session).about;
    assert_eq!(xfce.ui_provider, "GTK 4.24.1");
    assert_eq!(
        xfce.session,
        tessera_ui::preferences::SessionKind::desktop(Some("XFCE"), Some("x11"))
    );
    assert_eq!(xfce.window_manager.text(&localizer), "Xfwm4");
    let (_, factory) = window_manager!("KWin", true);
    let (_dir, mut session) = session_named(factory);
    session.bind_ui(UiBinding {
        environment: SessionEnvironment {
            desktop: Some("KDE".to_owned()),
            session_type: Some("wayland".to_owned()),
            ..SessionEnvironment::default()
        },
        toolkit: Some("Qt 6.8.2".to_owned()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    let plasma = preferences_model(&session).about;
    assert_eq!(plasma.ui_provider, "Qt 6 · Kirigami");
    assert_eq!(plasma.toolkit_version, "Qt 6.8.2");
    assert_eq!(
        plasma.session,
        tessera_ui::preferences::SessionKind::desktop(Some("Plasma"), Some("wayland"))
    );
    assert_eq!(
        plasma.window_manager.text(&localizer),
        localizer.text("ui-about-kwin-script")
    );
}

/// The Environment row joins the desktop and the session type the way a person names them
/// (`XFCE · X11`); a half-known environment states what is known, never a guess.
#[test]
fn the_environment_row_names_the_desktop_and_the_session_type() {
    let (_dir, mut session) = session_with_config("");
    let environment = |desktop: Option<&str>, session_type: Option<&str>| SessionEnvironment {
        desktop: desktop.map(str::to_owned),
        session_type: session_type.map(str::to_owned),
        ..SessionEnvironment::default()
    };
    let localizer = tessera_i18n::Localizer::with_locale("en");
    for (desktop, session_type, shown) in [
        (Some("XFCE"), Some("x11"), "XFCE · X11"),
        (Some("KDE"), Some("wayland"), "Plasma · Wayland"),
        (Some("ubuntu:GNOME"), Some("wayland"), "GNOME · Wayland"),
        (Some("XFCE"), None, "XFCE"),
        (None, Some("tty"), "tty"),
        (None, None, ""),
    ] {
        session.bind_ui(UiBinding {
            environment: environment(desktop, session_type),
            ..UiBinding::new(tessera_ui::Design::Gnome)
        });
        assert_eq!(
            preferences_model(&session).about.session.text(&localizer),
            shown,
            "{desktop:?} {session_type:?}"
        );
    }
}

/// The rows that name a desktop (the usable-area title, the system notification channel)
/// get it from the session's `XDG_CURRENT_DESKTOP`, on Linux only; any other desktop, or
/// none, keeps the generic wording.
#[test]
fn the_model_names_the_desktop_the_session_reported() {
    let (_dir, mut session) = session_with_config("");
    for (desktop, named) in [
        (Some("GNOME"), Some(tessera_ui::Desktop::Gnome)),
        (Some("ubuntu:GNOME"), Some(tessera_ui::Desktop::Gnome)),
        (Some("KDE"), Some(tessera_ui::Desktop::Plasma)),
        (Some("XFCE"), Some(tessera_ui::Desktop::Xfce)),
        (Some("LXQt"), None),
        (None, None),
    ] {
        session.bind_ui(UiBinding {
            environment: SessionEnvironment {
                desktop: desktop.map(str::to_owned),
                ..SessionEnvironment::default()
            },
            ..UiBinding::new(tessera_ui::Design::Gnome)
        });
        let expected = named.filter(|_| cfg!(target_os = "linux"));
        assert_eq!(
            preferences_model(&session).general.usable_area_copy,
            expected.map(tessera_ui::Desktop::usable_area_copy),
            "{desktop:?}"
        );
    }
}

/// The Interface row carries the toolkit and its run-time version the provider named;
/// without one it keeps the provider's id, never an empty row for a known provider.
#[test]
fn the_interface_row_carries_the_toolkit_version_the_provider_named() {
    let (_dir, mut session) = session_with_config("");
    let gtk = || tessera_ui::UiChoice {
        id: tessera_ui::UiProviderId::GTK,
        fallback: None,
    };
    session.bind_ui(UiBinding {
        choice: Some(gtk()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    assert_eq!(preferences_model(&session).about.ui_provider, "gtk");

    session.bind_ui(UiBinding {
        choice: Some(gtk()),
        toolkit: Some("GTK 4.24.1".to_owned()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    assert_eq!(preferences_model(&session).about.ui_provider, "GTK 4.24.1");
    assert_eq!(
        preferences_model(&session).about.ui_provider,
        "GTK 4.24.1",
        "the neutral model every provider reads carries it"
    );
}

/// The Diagnostics page offers the integration only when the session holds one, and each
/// build reads its state again.
#[test]
fn the_model_offers_the_integration_only_when_the_session_has_one() {
    use tessera_ui::{
        Confirmed, IntegrationError, IntegrationKind, IntegrationOutcome, IntegrationProvider,
        IntegrationState, IntegrationStatus,
    };

    struct Probe(std::sync::Mutex<IntegrationState>);
    impl IntegrationProvider for Probe {
        fn status(&self) -> IntegrationStatus {
            IntegrationStatus {
                kind: IntegrationKind::new(
                    tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                    tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                    tessera_i18n::ids::UI_SECTION_INTEGRATION,
                ),
                state: self.0.lock().unwrap().clone(),
                location: "/x".to_owned(),
            }
        }
        fn apply(&self, _: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
            unreachable!("the model never changes the integration")
        }
    }

    let (_dir, mut session) = session_with_config("");
    assert!(
        preferences_model(&session).debug.integration.is_none(),
        "a session without an integration shows no row"
    );

    let provider = std::sync::Arc::new(Probe(std::sync::Mutex::new(IntegrationState::Absent)));
    session.bind_ui(UiBinding {
        integration: Some(provider.clone()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
    let state = |session: &App| {
        preferences_model(session)
            .debug
            .integration
            .expect("the session has one")
            .status()
            .state
            .clone()
    };
    assert_eq!(state(&session), IntegrationState::Absent);
    *provider.0.lock().unwrap() = IntegrationState::Connected;
    assert_eq!(state(&session), IntegrationState::Connected);
}
