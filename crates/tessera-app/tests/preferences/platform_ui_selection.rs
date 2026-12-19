// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::platform::*;
use tessera_app::*;
use tessera_settings::UiStyle;
use tessera_ui::{Platform, UiError, UiFallback, UiForcedBy};

/// Variables of the process environment as a lookup, so no test reads the real one.
fn env(variables: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

/// Only `TESSERA_UI` forces a provider from the environment: no
/// similar variable of GTK, libadwaita or a former option.
#[test]
fn the_ui_override_is_read_from_tessera_ui_only() {
    let decoys = env(&[
        ("TESSERA_UI_STYLE", "gtk"),
        ("UI_STYLE", "gtk"),
        ("GTK_THEME", "Adwaita:dark"),
        ("ADW_DEBUG_COLOR_SCHEME", "prefer-dark"),
        ("TESSERA_LIBADWAITA_PATH", "/nonexistent"),
    ]);
    assert_eq!(ui_override_from(decoys), None);

    assert_eq!(
        ui_override_from(env(&[("TESSERA_UI", "gtk")])).as_deref(),
        Some("gtk")
    );
    assert_eq!(
        ui_override_from(env(&[("TESSERA_UI", " adwaita\n")])).as_deref(),
        Some("adwaita")
    );
    assert_eq!(ui_override_from(env(&[("TESSERA_UI", "  ")])), None);
}

/// The providers open in the language the user chose, before any runtime switch has put
/// one in force: `TESSERA_LANG`, then the `language` preference, then the system's.
#[test]
fn the_providers_open_in_the_language_the_configuration_resolves() {
    let config = |language: &str| {
        let mut config = tessera_config::AppConfig::default();
        let mut preferences = config.preferences().unwrap();
        preferences.language = language.to_owned();
        config.set_preferences(&preferences).unwrap();
        config
    };
    let locale = |config: &tessera_config::AppConfig, links: &tessera_i18n::LocaleEnv| {
        with_configuration(UiEnvironment::read(env(&[])), config, links)
            .facts(Platform::Linux)
            .locale
            .to_owned()
    };
    let silent = tessera_i18n::LocaleEnv::new(None, &[]);
    let tessera_lang = tessera_i18n::LocaleEnv::new(Some("pt-BR"), &[]);

    assert_eq!(locale(&config("auto"), &tessera_lang), "pt-BR");
    assert_eq!(locale(&config("pt-BR"), &silent), "pt-BR");
    assert_eq!(locale(&config("auto"), &silent), "en");
}

#[test]
fn the_configured_ui_style_is_read_from_the_loaded_config() {
    let mut config = tessera_config::AppConfig::default();
    let mut preferences = config.preferences().unwrap();
    preferences.ui_style = UiStyle::new("gtk");
    config.set_preferences(&preferences).unwrap();
    assert_eq!(configured_ui_style(&config), UiStyle::new("gtk"));
}

/// `TESSERA_UI` outranks `ui-style`; `auto` asks for nothing; a configured
/// provider is marked as asked for by the configuration.
#[test]
fn the_environment_outranks_the_configured_ui_style() {
    let configured = UiEnvironment::read(env(&[])).with_configured(UiStyle::new("gtk"));
    assert_eq!(
        configured.request(),
        (Some("gtk"), UiForcedBy::Configuration)
    );

    let both =
        UiEnvironment::read(env(&[("TESSERA_UI", "adwaita")])).with_configured(UiStyle::new("gtk"));
    assert_eq!(both.request(), (Some("adwaita"), UiForcedBy::Environment));

    let auto = UiEnvironment::read(env(&[])).with_configured(UiStyle::AUTO);
    assert_eq!(auto.request().0, None);
}

/// `winui` is the only Windows look and provider: no `win32` look maps to anything.
#[test]
fn the_winui_look_maps_to_the_winui_provider() {
    assert_eq!(look_to_provider("winui"), "winui");
    assert_eq!(look_to_provider("WinUI"), "winui");
    assert_eq!(look_to_provider(" winui "), "winui");
    assert_eq!(look_to_provider("win32"), "win32");
    assert_eq!(look_to_provider("gtk"), "gtk");
    assert_eq!(look_to_provider("adwaita"), "adwaita");
}

/// `TESSERA_UI=winui` and `ui-style: winui` both ask for the WinUI look;
/// `TESSERA_UI` outranks `ui-style` per the contract in `request()`.
#[test]
fn the_winui_look_is_requested_by_environment_and_configuration() {
    let from_env =
        UiEnvironment::read(env(&[("TESSERA_UI", "winui")])).with_configured(UiStyle::AUTO);
    assert_eq!(from_env.request(), (Some("winui"), UiForcedBy::Environment));

    let from_config = UiEnvironment::read(env(&[])).with_configured(UiStyle::new("winui"));
    assert_eq!(
        from_config.request(),
        (Some("winui"), UiForcedBy::Configuration)
    );

    let both =
        UiEnvironment::read(env(&[("TESSERA_UI", "winui")])).with_configured(UiStyle::new("gtk"));
    assert_eq!(both.request(), (Some("winui"), UiForcedBy::Environment));
}

/// The fallback reports the look the user asked for, not the provider id
/// the resolution mapped it to.
#[test]
fn the_fallback_reports_the_requested_look_not_the_mapped_provider() {
    let fallback = UiFallback {
        forced: Some("win32".to_owned()),
        ..UiFallback::default()
    };
    let fallen = marked(Some(fallback), UiForcedBy::Environment, Some("winui")).expect("kept");
    assert_eq!(fallen.forced_label().as_deref(), Some("TESSERA_UI=winui"));
}

/// A provider the configuration asks for and this build lacks falls back,
/// and the report names `ui-style`, not `TESSERA_UI`.
#[test]
fn an_unavailable_configured_provider_is_reported_as_ui_style() {
    let fallback = UiFallback {
        forced: Some("win32".to_owned()),
        ..UiFallback::default()
    };
    let fallen = marked(Some(fallback), UiForcedBy::Configuration, None).expect("kept");
    assert_eq!(fallen.forced_label().as_deref(), Some("ui-style=win32"));
    assert_eq!(marked(None, UiForcedBy::Configuration, None), None);
}

fn missing_plugin() -> UiError {
    UiError::NoAvailableProvider {
        reasons: vec![(
            tessera_ui::UiProviderId::GTK,
            tessera_ui::UiUnavailableReason::PluginMissing {
                path: "/usr/lib/tessera/libtessera_ui_plugin_gtk.so".to_owned(),
            },
        )],
    }
}

/// `tessera --autostart` with no UI provider installed tiles without a window;
/// the passed-over providers stay in the log as a fallback.
#[test]
fn an_autostart_without_an_installed_ui_runs_headless() {
    for error in [UiError::NoProviderCompiled, missing_plugin()] {
        let selection = or_headless(StartupMode::Controller, Err(error)).expect("headless");
        assert_eq!(selection.id, HEADLESS_UI);
    }
    let selection = or_headless(StartupMode::Controller, Err(missing_plugin())).expect("headless");
    assert_eq!(selection.fallback.expect("reasons").reasons.len(), 1);
}

/// The default session on XFCE or GNOME with only the base package: GTK's plugin is
/// missing and Qt's is too, reported as "not the desktop's toolkit". The autostart runs
/// headless; the preferences still fail.
#[test]
fn the_default_pair_of_a_base_only_install_runs_headless() {
    let pair = || UiError::NoAvailableProvider {
        reasons: vec![
            (
                tessera_ui::UiProviderId::GTK,
                tessera_ui::UiUnavailableReason::PluginMissing {
                    path: "/usr/lib/tessera/libtessera_ui_plugin_gtk.so".to_owned(),
                },
            ),
            (
                tessera_ui::UiProviderId::QT,
                tessera_ui::UiUnavailableReason::NotTheDesktopToolkit {
                    desktop: "XFCE".to_owned(),
                },
            ),
        ],
    };
    let selection = or_headless(StartupMode::Controller, Err(pair())).expect("headless");
    assert_eq!(selection.id, HEADLESS_UI);
    assert_eq!(selection.fallback.expect("reasons").reasons.len(), 2);
    assert_eq!(
        or_headless(StartupMode::Preferences, Err(pair())).err(),
        Some(pair())
    );
}

/// The preferences need a window: without a provider they fail as before. An installed
/// provider that cannot open fails the autostart too, so a missing display is not hidden.
#[test]
fn only_an_autostart_with_nothing_installed_runs_headless() {
    let preferences = or_headless(StartupMode::Preferences, Err(missing_plugin()));
    assert_eq!(preferences.err(), Some(missing_plugin()));

    let no_display = UiError::NoAvailableProvider {
        reasons: vec![(
            tessera_ui::UiProviderId::GTK,
            tessera_ui::UiUnavailableReason::NoDisplay,
        )],
    };
    let autostart = or_headless(StartupMode::Controller, Err(no_display.clone()));
    assert_eq!(autostart.err(), Some(no_display));
}

/// The headless loop runs timers and cross-thread wakes on its own thread, and its
/// `quit` ends the run with exit code 0.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_headless_loop_runs_timers_and_wakes_until_quit() {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    let application = tessera_ui::ApplicationHandle::from_runtime(HeadlessRuntime::new());
    let ticks = Rc::new(Cell::new(0));
    let woken = Rc::new(Cell::new(0));
    let (_registration, trigger) = application
        .timers()
        .register_wake(Box::new({
            let woken = Rc::clone(&woken);
            let quitter = application.clone();
            move || {
                woken.set(woken.get() + 1);
                quitter.lifecycle().quit();
                false
            }
        }))
        .expect("headless wakes");
    // The wake fires from the third tick, not from a second clock: a coarse timer
    // resolution (Windows, about 15.6 ms) cannot make the quit overtake the ticks.
    let mut trigger = Some(trigger);
    application.timers().every(
        Duration::from_millis(1),
        Box::new({
            let ticks = Rc::clone(&ticks);
            move || {
                ticks.set(ticks.get() + 1);
                if ticks.get() == 3
                    && let Some(trigger) = trigger.take()
                {
                    std::thread::spawn(move || trigger.trigger());
                }
                ticks.get() < 3
            }
        }),
    );

    assert_eq!(application.lifecycle().run(&["tessera"]), 0);
    assert_eq!(ticks.get(), 3);
    assert_eq!(woken.get(), 1);
}

#[cfg(target_os = "macos")]
#[test]
fn the_ui_registry_holds_the_appkit_provider() {
    let ids: Vec<&str> = ui_registry()
        .ids()
        .into_iter()
        .map(tessera_ui::UiProviderId::as_str)
        .collect();
    assert_eq!(ids, ["appkit", "iced"]);
}

/// The session facts come from the environment, with an empty value read
/// as unset, and the display from Wayland when X11 names none.
#[test]
fn the_ui_session_facts_come_from_the_environment() {
    let values = UiEnvironment::read(env(&[
        ("XDG_CURRENT_DESKTOP", "XFCE"),
        ("XDG_SESSION_TYPE", ""),
        ("WAYLAND_DISPLAY", "wayland-0"),
        ("QT_QPA_PLATFORM", "offscreen"),
        ("TESSERA_UI", " qt "),
    ]));
    let facts = values.facts(tessera_ui::Platform::Linux);
    assert_eq!(facts.qt_platform, Some("offscreen"));
    assert_eq!(facts.desktop, Some("XFCE"));
    assert_eq!(facts.forced, Some("qt"));
    assert_eq!(facts.session_type, None);
    assert_eq!(facts.display, Some("wayland-0"));

    let values = UiEnvironment::read(env(&[("DISPLAY", ":97"), ("WAYLAND_DISPLAY", "w")]));
    assert_eq!(
        values.facts(tessera_ui::Platform::Linux).display,
        Some(":97")
    );
}
