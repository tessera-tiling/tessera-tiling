// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless startup contract for the Tessera composition root.
//!
//! Every assertion here must hold without a display: locale precedence and fallback, XDG
//! configuration-path resolution, localized fatal errors, startup argument handling, and GTK
//! application identity when a display exists.

#[cfg(target_os = "linux")]
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

#[cfg(target_os = "linux")]
use crate::commands_and_focus::ui_plugin;
#[cfg(target_os = "linux")]
use tessera_app::bundled_data_dir_from;
use tessera_app::{APPLICATION_ID, AppError, CliMode, StartupMode, message_ids, parse_args};
use tessera_i18n::{LocaleSources, resolve_locale};
use tessera_i18n::{Localizer, shipped_locales};

use crate::commands_and_focus::common::test_env;

/// Renders `error` the way `main` does for one locale.
fn render(error: &AppError, locale: &str) -> String {
    error.render(&Localizer::with_locale(locale))
}

#[test]
fn tessera_lang_overrides_the_environment() {
    let choice = resolve_locale(LocaleSources {
        tessera_lang: Some("pt_BR.UTF-8"),
        language: None,
        system: &[
            "en_US.UTF-8".into(),
            "en_US.UTF-8".into(),
            "en_US.UTF-8".into(),
        ],
    });

    assert_eq!(choice.locale, "pt-BR");
    assert_eq!(choice.rejected_override, None);

    // A valid English tag still wins over a Portuguese environment.
    let choice = resolve_locale(LocaleSources {
        tessera_lang: Some("en_GB.UTF-8"),
        language: None,
        system: &["pt_BR.UTF-8".into()],
    });

    assert_eq!(choice.locale, "en");
    assert_eq!(choice.rejected_override, None);
}

#[test]
fn blank_tessera_lang_defers_to_the_environment() {
    for blank in [None, Some(""), Some("   ")] {
        let choice = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &["pt_BR.UTF-8".into(), "en_US.UTF-8".into()],
        });

        assert_eq!(choice.locale, "pt-BR", "TESSERA_LANG={blank:?}");
        assert_eq!(choice.rejected_override, None, "TESSERA_LANG={blank:?}");
    }
}

/// `TESSERA_LANG=auto` (any case, blanks around it) is the same as an unset
/// variable: the environment decides and no override is rejected, so no
/// warning is printed.
#[test]
fn tessera_lang_auto_defers_to_the_environment_without_a_warning() {
    for auto in ["auto", "AUTO", " auto "] {
        let choice = resolve_locale(LocaleSources {
            tessera_lang: Some(auto),
            language: None,
            system: &["pt_BR.UTF-8".into(), "en_US.UTF-8".into()],
        });

        assert_eq!(choice.locale, "pt-BR", "TESSERA_LANG={auto:?}");
        assert_eq!(choice.rejected_override, None, "TESSERA_LANG={auto:?}");
    }
}

#[test]
fn fatal_errors_render_localized_text_and_keep_the_detail() {
    let error = AppError::with_detail(message_ids::CONFIG_LOAD, "permission denied");

    assert_eq!(error.message_id(), message_ids::CONFIG_LOAD);
    assert_eq!(error.detail(), Some("permission denied"));

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let rendered = error.render(&localizer);

        assert!(
            rendered.starts_with(&localizer.text(message_ids::CONFIG_LOAD)),
            "localized prefix missing for locale {locale}: {rendered}"
        );
        assert!(
            rendered.contains("permission denied"),
            "diagnostic detail was dropped for locale {locale}: {rendered}"
        );
    }
}

#[test]
fn startup_mode_defaults_to_the_preferences_window() {
    assert_eq!(
        parse_args(["--preferences"]).map(|cli| cli.mode),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parse_args(["--autostart"]).map(|cli| cli.mode),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
    assert_eq!(
        parse_args(std::iter::empty::<&str>()).map(|cli| cli.mode),
        Ok(CliMode::Gui(StartupMode::Preferences)),
        "launching from the application menu must show preferences"
    );
}

#[test]
fn startup_mode_rejects_unknown_arguments() {
    let error = parse_args(["--bogus"]).expect_err("unknown arguments must be rejected");

    assert_eq!(error.message_id(), message_ids::USAGE);

    for locale in shipped_locales() {
        assert!(
            render(&error, locale).contains("--bogus"),
            "the rejected argument must stay visible for locale {locale}"
        );
    }
}

#[test]
fn application_id_is_stable_and_matches_ui() {
    assert_eq!(APPLICATION_ID, "app.tesseratiling.Tessera");
    assert_eq!(
        APPLICATION_ID,
        tessera_ui::APPLICATION_ID,
        "the desktop entries, the GTK application, and this crate must agree"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn bundled_data_dir_uses_the_override_then_the_installed_prefix() {
    let overridden = PathBuf::from("/staged/share/tessera");
    assert_eq!(
        bundled_data_dir_from(
            Some(overridden.clone().into_os_string()),
            Some(Path::new("/usr/bin/tessera"))
        ),
        overridden,
        "TESSERA_BUNDLED_DATA_DIR wins over the installed prefix"
    );

    // A blank override is not a directory: it defers to the installed prefix.
    let temp = tempfile::tempdir().unwrap();
    let installed = temp.path().join("share/tessera");
    std::fs::create_dir_all(&installed).unwrap();
    let executable = temp.path().join("bin/tessera");
    assert_eq!(
        bundled_data_dir_from(Some(std::ffi::OsString::new()), Some(&executable)),
        installed,
        "an installed prefix is resolved relative to the executable"
    );

    // Nothing is installed: a build tree keeps reading the repository files.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        bundled_data_dir_from(None, Some(&empty.path().join("bin/tessera"))),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("data"),
        "a build tree falls back to the repository data directory"
    );
}

#[cfg(target_os = "linux")]
#[test]

fn ui_application_carries_the_stable_id() {
    use tessera_ui::UiProviderFactory;
    let facts = tessera_ui::UiSessionFacts::new(tessera_ui::Platform::Linux);
    let application = tessera_ui_gtk::GtkProvider
        .open(&facts)
        .expect("the GTK provider opens");
    assert_eq!(
        application.lifecycle().application_id().as_deref(),
        Some(APPLICATION_ID)
    );
}

/// `main` selects the UI provider first and hands the selection to the
/// startup, which claims the application name only on the provider that won:
/// a provider that lost the selection never registers anything.
// run_mode resolves native configuration directories and claims the platform instance.
#[cfg(target_os = "linux")]
mod ui_selection {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_app::StartupMode;
    use tessera_config::ConfigOverrides;
    use tessera_ui::preferences::{OpenWindows, WindowPicker};
    use tessera_ui::{
        ActionBus, AppLifecycle, ApplicationHandle, HudHost, HudSurface, Platform,
        PreferencesChange, PreferencesHost, PreferencesModel, Timers, TrayHost, UiApplicationHold,
        UiProbe, UiProviderFactory, UiProviderId, UiRegistry, UiSessionFacts, UiUnavailableReason,
    };

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn log(entry: &str) {
        LOG.with(|log| log.borrow_mut().push(entry.to_owned()));
    }

    /// A runtime that is already running elsewhere: the startup registers
    /// it, sees a remote instance, and stops there.
    struct RemoteRuntime;

    impl AppLifecycle for RemoteRuntime {
        fn application_id(&self) -> Option<String> {
            Some(tessera_app::APPLICATION_ID.to_owned())
        }
        fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
            log("register");
            Ok(())
        }
        fn is_remote(&self) -> bool {
            true
        }
        fn activate(&self) {
            log("activate");
        }
        fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
        fn hold(&self) -> Box<dyn UiApplicationHold> {
            unimplemented!("a remote instance is never held")
        }
        fn run(&self, _args: &[&str]) -> u8 {
            unimplemented!("a remote instance never runs")
        }
        fn quit(&self) {}
    }

    impl ActionBus for RemoteRuntime {
        fn activate_action(&self, _name: &str) {}
        fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
        fn has_action(&self, _name: &str) -> bool {
            false
        }
    }

    impl PreferencesHost for RemoteRuntime {
        fn configure_preferences(
            &self,
            _model: PreferencesModel,
            _snapshot: Rc<dyn Fn() -> PreferencesModel>,
            _open_windows: Rc<dyn Fn() -> OpenWindows>,
            _click_picker: Option<Rc<dyn WindowPicker>>,
            _on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
        ) {
        }
    }

    impl Timers for RemoteRuntime {
        fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}
        fn register_wake(
            &self,
            _callback: Box<dyn FnMut() -> bool>,
        ) -> Result<
            (tessera_ui::WakeRegistration, tessera_ui::WakeTrigger),
            tessera_ui::UiRuntimeError,
        > {
            Err(tessera_ui::UiRuntimeError::Unsupported)
        }
        fn once_after(&self, _delay: Duration, _callback: Box<dyn FnOnce()>) {}
    }

    impl HudHost for RemoteRuntime {
        fn create_hud(
            &self,
            _timeout: Duration,
            _localizer: std::sync::Arc<tessera_i18n::Localizer>,
            _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        ) -> Box<dyn HudSurface> {
            unimplemented!("a remote instance shows no HUD")
        }
    }

    impl TrayHost for RemoteRuntime {
        fn create_tray(
            &self,
            _icon: tessera_ui::tray::TrayIcon,
            _tree: &tessera_ui::toolkit::component::Tree,
            _localizer: std::sync::Arc<tessera_i18n::Localizer>,
            _on_action: tessera_ui::tray::TrayActionCallback,
            _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
            unimplemented!("a remote instance shows no tray")
        }
        fn create_notifier(
            &self,
            _drawn: tessera_ui::toolkit::drawn::DrawnValues,
            _callback: tessera_ui::tray::TrayActionCallback,
        ) -> Rc<dyn tessera_ui::NotificationStrategy> {
            unimplemented!("a remote instance delivers no notification")
        }
    }

    struct Provider {
        id: &'static str,
        priority: u8,
        available: bool,
    }

    impl UiProviderFactory for Provider {
        fn id(&self) -> UiProviderId {
            UiProviderId::new(self.id)
        }
        fn platforms(&self) -> &'static [Platform] {
            &[Platform::Linux]
        }
        fn priority(&self) -> u8 {
            self.priority
        }
        fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
            log(&format!("probe {}", self.id));
            if self.available {
                UiProbe::Available
            } else {
                UiProbe::Unavailable {
                    reason: UiUnavailableReason::NotCompiled,
                }
            }
        }
        fn open(
            &self,
            _facts: &UiSessionFacts<'_>,
        ) -> Result<ApplicationHandle, UiUnavailableReason> {
            log(&format!("open {}", self.id));
            Ok(ApplicationHandle::from_runtime(RemoteRuntime))
        }
    }

    static RICH: Provider = Provider {
        id: "rich",
        priority: 100,
        available: false,
    };
    static PLAIN: Provider = Provider {
        id: "plain",
        priority: 50,
        available: true,
    };

    #[test]
    fn the_startup_registers_the_name_after_selecting() {
        use super::test_env::{is_rerun, rerun_with_env};
        if !is_rerun() {
            let test = "commands_and_focus::startup::ui_selection::the_startup_registers_the_name_after_selecting";
            assert!(rerun_with_env(&["--exact", test], &[], &[]).success());
            return;
        }
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("XFCE"))
            .with_session_type(Some("x11"))
            .with_display(Some(":97"));
        let selection = UiRegistry::new()
            .register(&RICH)
            .register(&PLAIN)
            .select(&facts)
            .expect("plain opens");
        log("selected");

        tessera_app::run_mode(
            StartupMode::Preferences,
            &ConfigOverrides::default(),
            selection,
        )
        .expect("a remote instance takes the activation");

        assert_eq!(
            LOG.with(|log| log.borrow().clone()),
            [
                "probe rich",
                "probe plain",
                "open plain",
                "selected",
                "register",
                "activate"
            ]
        );
    }
}

#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[path = "startup/iced_handoff.rs"]
mod iced_handoff;

/// A backend failure keeps the backend's own words as the detail, and the
/// constructor's name says which id it renders: start-up or runtime.
#[test]
fn backend_failures_name_their_id_and_keep_the_backend_words() {
    let error = tessera_backend::BackendError::protocol(
        tessera_backend::BackendOperation::WindowMove,
        "BadWindow",
    );

    let runtime = AppError::backend_runtime(&error);
    assert_eq!(runtime.message_id(), message_ids::BACKEND_RUNTIME);
    assert_eq!(runtime.detail(), Some(error.to_string().as_str()));

    let start = AppError::backend_start(&error);
    assert_eq!(start.message_id(), message_ids::BACKEND);
    assert_eq!(start.detail(), Some(error.to_string().as_str()));
}

/// An operation the running backend refuses for a missing facet renders the
/// unsupported text; a request the backend failed renders the request-failed
/// text. Both keep the backend's own words as the detail.
#[test]
fn a_backend_operation_failure_takes_its_id_from_the_error_code() {
    let unsupported = tessera_backend::BackendError::UnsupportedOperation {
        operation: tessera_backend::BackendOperation::WindowPick,
        reason: tessera_backend::UnsupportedReason::NotImplemented,
    };
    let error = AppError::backend_operation(&unsupported);
    assert_eq!(error.message_id(), message_ids::BACKEND_UNSUPPORTED);
    assert_eq!(error.detail(), Some(unsupported.to_string().as_str()));

    let protocol = tessera_backend::BackendError::protocol(
        tessera_backend::BackendOperation::WindowMove,
        "BadWindow",
    );
    let error = AppError::backend_operation(&protocol);
    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert_eq!(error.detail(), Some(protocol.to_string().as_str()));
}

/// The compiled `tessera` binary with no display of any kind and the given `TESSERA_LANG`.
fn headless(arguments: &[&str], locale: &str) -> std::process::Command {
    let mut command =
        std::process::Command::new(tessera_app_test_support::harness::cli::cli_test_binary());
    let home = std::path::Path::new(concat!(env!("CARGO_TARGET_TMPDIR"), "/home"));
    test_env::own_home(&mut command, home);
    command
        .args(arguments)
        .env("TESSERA_LANG", locale)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("XDG_SESSION_TYPE")
        .env_remove("TESSERA_UI");
    command
}

/// Runs `command`, returning `(exit success, stdout, stderr)`.
fn run(mut command: std::process::Command) -> (bool, String, String) {
    let output = command.output().expect("the tessera binary runs");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `--version` and `--help` need neither a display nor a UI provider: they
/// exit 0 and print the version / the localized help, never a raw message id.
#[test]
fn version_and_help_run_without_a_display_in_every_locale() {
    let english_help = Localizer::with_locale("en").text("cli-help");
    for locale in shipped_locales() {
        let (ok, stdout, stderr) = run(headless(&["--version"], locale));
        assert!(ok, "--version failed in {locale}: {stderr}");
        assert_eq!(stdout.trim(), tessera_app::VERSION);

        let help = Localizer::with_locale(locale).text("cli-help");
        let (ok, stdout, stderr) = run(headless(&["--help"], locale));
        assert!(ok, "--help failed in {locale}: {stderr}");
        assert_eq!(stdout.trim_end(), help.trim_end());
        assert!(!stdout.contains("cli-help"), "raw message id in {locale}");
        if locale != "en" {
            assert_ne!(help, english_help, "{locale} help is not translated");
        }
    }
}

/// With no display the GUI entry (bare and `--preferences`) never reports
/// success: it exits non-zero with the localized start-up failure on stderr.
/// The GTK provider lives in its plugin, so the binary is pointed at the built one.
#[cfg(target_os = "linux")]
#[test]
fn gui_entry_without_a_display_fails_with_a_localized_diagnostic() {
    let english = Localizer::with_locale("en").text(message_ids::UI_NO_PROVIDER_AVAILABLE);
    for locale in ["en", "pt-BR"] {
        let headline = Localizer::with_locale(locale).text(message_ids::UI_NO_PROVIDER_AVAILABLE);
        if locale != "en" {
            assert_ne!(headline, english, "{locale} diagnostic is not translated");
        }
        for arguments in [&[][..], &["--preferences"][..]] {
            let mut command = headless(arguments, locale);
            ui_plugin::provide(&mut command, env!("CARGO_TARGET_TMPDIR"));
            let (ok, stdout, stderr) = run(command);
            assert!(!ok, "{arguments:?} reported success in {locale}");
            assert!(stdout.is_empty(), "stdout noise in {locale}: {stdout}");
            assert!(
                stderr.contains(&headline),
                "{arguments:?} in {locale} lacks {headline:?}: {stderr}"
            );
            assert!(
                !stderr.contains(message_ids::UI_NO_PROVIDER_AVAILABLE.as_str()),
                "raw id in {locale}"
            );
            // The gtk provider's typed refusal is worded in the reader's language.
            let no_display =
                Localizer::with_locale(locale).text(message_ids::UI_UNAVAILABLE_NO_DISPLAY);
            assert!(
                stderr.contains(&no_display),
                "{arguments:?} in {locale} lacks {no_display:?}: {stderr}"
            );
            if locale != "en" {
                assert!(
                    !stderr.contains("no display"),
                    "english in {locale}: {stderr}"
                );
            }
            assert!(!stderr.contains("panicked"), "panic in {locale}: {stderr}");
        }
    }
}

/// A config that changes between reads yields one value.
///
/// The start reads the configuration file once. The file then changes. The
/// value the start carries stays the one it read, and only the next start
/// reads the new file.
#[test]
fn config_that_changes_between_reads_yields_one_value() {
    use tessera_app::platform::{configured_ui_style, dirs};

    // The configuration path is resolved from the environment once per
    // process, so the assertions run in a child process with its own home.
    if !test_env::is_rerun() {
        let home = tempfile::tempdir().expect("temporary home");
        let config_home = home.path().join("config");
        let args = [
            "commands_and_focus::startup::config_that_changes_between_reads_yields_one_value",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ];
        let envs = [
            ("HOME", home.path().as_os_str()),
            ("XDG_CONFIG_HOME", config_home.as_os_str()),
        ];
        let status = test_env::rerun_with_env(&args, &envs, &[]);
        assert!(status.success(), "the isolated run failed: {status}");
        return;
    }

    let path = dirs()
        .map(|dirs| dirs.config_file())
        .expect("the configuration path resolves");
    std::fs::create_dir_all(path.parent().expect("the path has a parent"))
        .expect("the configuration directory");
    std::fs::write(&path, "ui-style: gtk\nlanguage: pt-BR\n").expect("the first configuration");

    let (start, _) = tessera_config::load_config(&path).expect("the first configuration");
    assert_eq!(configured_ui_style(&start).as_str(), "gtk");
    assert_eq!(start.language().locale(), Some("pt-BR"));

    // The file changes after the start read it.
    std::fs::write(&path, "ui-style: qt\nlanguage: fr\n").expect("the changed configuration");

    assert_eq!(
        configured_ui_style(&start).as_str(),
        "gtk",
        "the value the start loaded moved with the file"
    );
    assert_eq!(
        start.language().locale(),
        Some("pt-BR"),
        "the language the start loaded moved with the file"
    );

    // Only a fresh start reads the changed file.
    let (next, _) = tessera_config::load_config(&path).expect("the next configuration");
    assert_eq!(configured_ui_style(&next).as_str(), "qt");
    assert_eq!(next.language().locale(), Some("fr"));
}
