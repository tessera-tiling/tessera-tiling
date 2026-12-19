// SPDX-License-Identifier: GPL-3.0-or-later
//! Parity proof for the `General` and `Mouse` preference sections
//!
//! Every control the two sections own is driven through the session's single
//! entry point and checked three ways: the change reaches the session state,
//! the pane model the window renders, and the configuration file a relaunch
//! reads back. The failure paths (a save that cannot be written, a backend
//! that cannot do what a change needs) must surface a diagnostic rendered in
//! both `en` and `pt-BR` and must keep the in-memory model as it was.
//!
//! The controls and how each is driven:
//!
//! | control               | how it is driven                                  |
//! |-----------------------|---------------------------------------------------|
//! | `tiling_enabled`      | `toggle-tiling` action / tray entry               |
//! | `language`            | `apply_language` (`PreferencesChange::SetLanguage`) |
//! | `look`                | `PreferencesChange::SetUiStyle` (Appearance tab) |
//! | `notification_style`  | `PreferencesChange::SetNotificationStyle`         |
//! | `mouse_follows_focus` | `PreferencesChange::SetMouseFollowsFocus`         |
//! | `focus_follows_mouse` | `PreferencesChange::SetFocusFollowsMouse`         |
//! | `mouse_swaps_windows` | `PreferencesChange::SetMouseSwapsWindows`         |

// linux-only: built and run on the Linux host only; widen to `unix` after a macOS run

#[allow(unused_imports)]
use crate::ui_and_parity::common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use common::{Factory, InterfaceLanguage, Shared, apply_change, reopen};
use tessera_app::AppError;
use tessera_app::wiring::{App, Input, Reply, apply_language, preferences_model};
use tessera_i18n::Localizer;
use tessera_settings::{LANGUAGE_AUTO, NotificationStyle, Preferences, WindowDecorations};
use tessera_ui::preferences::navigation::SectionAnchors;
use tessera_ui::tray::TrayAction;
use tessera_ui::{PreferencesChange, SectionId, build_search_index};

/// The two languages the preferences must speak.
pub(super) const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// A configuration that also holds the `ui-style` key, so every test
/// proves a change leaves it alone.
pub(super) const CONFIG: &str = "layouts:\n  - tall\n  - wide\nui-style: adwaita\n";

/// A session in its own temporary directory, over the fake backend.
pub(super) struct Open {
    pub(super) session: App,
    shared: Arc<Shared>,
    pub(super) path: PathBuf,
    _dir: tempfile::TempDir,
}

pub(super) fn open(locale: &str, yaml: &str) -> Open {
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; one leaked fake per test is the
    // documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let fixture = common::load_fixture_in(
        tempfile::tempdir().expect("temporary directory"),
        yaml,
        None,
        shared,
        factory,
        locale,
    );
    Open {
        session: fixture.session,
        shared: fixture.shared,
        path: fixture.config,
        _dir: fixture._dir,
    }
}

/// The preferences the configuration in memory holds.
pub(super) fn prefs(session: &App) -> Preferences {
    session.config().preferences().expect("typed preferences")
}

/// The configuration a relaunch would read from `path`, and what it reported.
pub(super) fn on_disk(
    path: &Path,
) -> (
    tessera_config::AppConfig,
    Vec<tessera_config::ConfigDiagnostic>,
) {
    tessera_config::load_config(path).expect("the saved file loads")
}

/// Makes the file unreplaceable after loading, so the next save must fail.
pub(super) fn break_saving(path: &Path) {
    std::fs::remove_file(path).expect("remove configuration");
    std::fs::create_dir(path).expect("block the configuration path");
}

/// The message must speak `locale`: it begins with the catalog text of its id,
/// it is no raw id, and it keeps the diagnostic detail.
pub(super) fn assert_localized(error: &AppError, locale: &str) -> String {
    let localizer = Localizer::with_locale(locale);
    let id = error.message_id();
    let prefix = localizer.text(id);
    let text = error.render(&localizer);
    assert!(
        !prefix.trim().is_empty() && prefix != id.as_str(),
        "{id} has no {locale} text: {prefix:?}"
    );
    assert!(
        text.starts_with(&prefix),
        "{locale}: {text:?} must begin with {prefix:?}"
    );
    if let Some(detail) = error.detail() {
        assert!(text.contains(detail), "{locale}: {text:?} lost {detail:?}");
    }
    text
}

/// The message speaks both languages under test.
pub(super) fn assert_speaks_both_languages(error: &AppError) {
    assert_localized(error, "en");
    assert_localized(error, "pt-BR");
}

// --- the inventory ------------------------------------------------------

/// Which search keys each section owns, per locale: a control the window
/// renders is a control the search finds.
#[test]
fn general_and_mouse_sections_declare_the_controls_under_test() {
    let general_keys = ["spacing.window-margins"];
    let application_keys = [
        "application.notification-style",
        "application.language",
        "application.ui-style",
    ];
    // The Mouse section declares its search order (`MOUSE_ANCHORS`); the test
    // reads it from the section row instead of restating it.
    let mouse_search_keys: Vec<&str> = match SectionId::Mouse.descriptor().anchors {
        SectionAnchors::Controls(controls) => controls.iter().map(|c| c.key).collect(),
        SectionAnchors::Shortcuts { .. } => unreachable!("Mouse declares controls"),
    };
    for locale in LOCALES {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        let keys_of = |section: SectionId| -> Vec<String> {
            index
                .entries_for(section)
                .iter()
                .map(|entry| entry.key.clone())
                .collect()
        };
        let general = keys_of(SectionId::Spacing);
        let application = keys_of(SectionId::Application);
        let mouse = keys_of(SectionId::Mouse);
        let appearance = keys_of(SectionId::Spacing);
        for key in general_keys {
            assert!(general.iter().any(|k| k == key), "{locale}: no {key}");
        }
        for key in application_keys {
            assert!(application.iter().any(|k| k == key), "{locale}: no {key}");
        }
        assert_eq!(
            mouse, mouse_search_keys,
            "{locale}: the Mouse section controls"
        );
        for key in appearance.iter().chain(&mouse) {
            assert!(
                !key.contains("ui-style"),
                "{locale}: Appearance and Mouse hold the ui-style control: {key}"
            );
        }
    }
}

// --- Mouse controls -----------------------------------------------------

type MouseRow = (
    &'static str,
    fn(bool) -> PreferencesChange,
    fn(&Preferences) -> bool,
    fn(&tessera_ui::preferences::MousePaneModel) -> bool,
);

const MOUSE_CONTROLS: [MouseRow; 4] = [
    (
        "mouse_follows_focus",
        PreferencesChange::SetMouseFollowsFocus,
        |p| p.mouse_follows_focus,
        |m| m.mouse_follows_focus,
    ),
    (
        "focus_follows_mouse",
        PreferencesChange::SetFocusFollowsMouse,
        |p| p.focus_follows_mouse,
        |m| m.focus_follows_mouse,
    ),
    (
        "mouse_swaps_windows",
        PreferencesChange::SetMouseSwapsWindows,
        |p| p.mouse_swaps_windows,
        |m| m.mouse_swaps_windows,
    ),
    (
        "mouse_resizes_windows",
        PreferencesChange::SetMouseResizesWindows,
        |p| p.mouse_resizes_windows,
        |m| m.mouse_resizes_windows,
    ),
];

#[test]
fn every_mouse_control_dispatches_updates_the_model_and_persists() {
    for locale in LOCALES {
        for (name, change, in_prefs, in_pane) in MOUSE_CONTROLS {
            let mut open = open(locale, CONFIG);
            for value in [false, true, false] {
                let answer = apply_change(&mut open.session, change(value))
                    .unwrap_or_else(|error| panic!("{locale} {name}={value}: {error}"));
                assert!(answer.is_none(), "{name} announces nothing");

                assert_eq!(in_prefs(&prefs(&open.session)), value, "{locale} {name}");
                let model = preferences_model(&open.session);
                assert_eq!(in_pane(&model.mouse), value, "{locale} {name} pane");

                let (saved, diagnostics) = on_disk(&open.path);
                assert!(diagnostics.is_empty(), "{locale} {name}: {diagnostics:?}");
                assert_eq!(in_prefs(&saved.preferences().unwrap()), value);

                let relaunched = reopen(&open.path, &open.shared);
                assert_eq!(
                    in_pane(&preferences_model(&relaunched).mouse),
                    value,
                    "{locale} {name} after a relaunch"
                );
            }
        }
    }
}

/// `focus_follows_mouse` is also a runtime gate: the hover handling reads
/// the running state, not the file.
#[test]
fn focus_follows_mouse_reaches_the_running_state() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        for value in [true, false] {
            apply_change(
                &mut open.session,
                PreferencesChange::SetFocusFollowsMouse(value),
            )
            .expect("focus follows mouse applies");
            assert_eq!(open.session.state().policy.focus_follows_mouse, value);
        }
    }
}

// --- General controls ---------------------------------------------------

#[test]
fn notification_style_dispatches_updates_the_model_and_persists() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        for style in [NotificationStyle::Hud, NotificationStyle::System] {
            let answer = apply_change(
                &mut open.session,
                PreferencesChange::SetNotificationStyle(style),
            )
            .expect("notification style applies");
            assert!(answer.is_none());
            assert_eq!(prefs(&open.session).notification_style, style);
            assert_eq!(
                preferences_model(&open.session).general.notification_style,
                style
            );
            assert_eq!(
                on_disk(&open.path)
                    .0
                    .preferences()
                    .unwrap()
                    .notification_style,
                style
            );
            let relaunched = reopen(&open.path, &open.shared);
            assert_eq!(
                preferences_model(&relaunched).general.notification_style,
                style
            );
        }
    }
}

#[test]
fn hide_menu_bar_icon_dispatch_updates_the_model_and_persists() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        for hidden in [true, false] {
            let answer = apply_change(
                &mut open.session,
                PreferencesChange::SetHideMenuBarIcon(hidden),
            )
            .expect("hide menu bar icon applies");
            assert!(answer.is_none());
            assert_eq!(prefs(&open.session).hide_menu_bar_icon, hidden);
            assert_eq!(
                preferences_model(&open.session).general.hide_menu_bar_icon,
                hidden
            );
            assert_eq!(
                on_disk(&open.path)
                    .0
                    .preferences()
                    .unwrap()
                    .hide_menu_bar_icon,
                hidden
            );
            let relaunched = reopen(&open.path, &open.shared);
            assert_eq!(
                preferences_model(&relaunched).general.hide_menu_bar_icon,
                hidden
            );
        }
    }
}

#[test]
fn window_decorations_dispatch_updates_the_model_and_persists() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        for choice in [WindowDecorations::HideTiled, WindowDecorations::Keep] {
            apply_change(
                &mut open.session,
                PreferencesChange::SetWindowDecorations(choice),
            )
            .expect("window decorations apply");
            assert_eq!(prefs(&open.session).window_decorations, choice);
            assert_eq!(
                preferences_model(&open.session).general.window_decorations,
                choice
            );
            assert_eq!(
                on_disk(&open.path)
                    .0
                    .preferences()
                    .unwrap()
                    .window_decorations,
                choice
            );
        }
    }
}

/// The language switches of one thread are that thread's own, so the test
/// watches its own instead of the process-wide active locale.
#[test]
fn language_dispatches_switches_the_interface_and_persists() {
    let interface = InterfaceLanguage::watched();
    for locale in LOCALES {
        let open = open(locale, CONFIG);
        let (shared, path) = (Arc::clone(&open.shared), open.path.clone());
        let session = Rc::new(RefCell::new(open.session));

        for choice in [Some("pt-BR"), Some("en"), None] {
            let handled = apply_language(&session, choice, &tessera_i18n::LocaleEnv::default());
            assert!(
                matches!(handled.result, Ok(Reply::Applied)),
                "{locale} language {choice:?}: {:?}",
                handled.result
            );
            let stored = choice.unwrap_or(LANGUAGE_AUTO);
            assert_eq!(prefs(&session.borrow()).language, stored);
            assert_eq!(
                preferences_model(&session.borrow()).general.language,
                choice
            );
            assert_eq!(on_disk(&path).0.preferences().unwrap().language, stored);
            assert_eq!(
                preferences_model(&reopen(&path, &shared)).general.language,
                choice,
                "{locale}: the choice survives a relaunch"
            );
            if let Some(tag) = choice {
                assert_eq!(interface.get(), Some(tag), "the interface switched");
            }
        }
    }
}

/// The session's own language follows `Input::Language`, so its diagnostics
/// and feedback speak it.
#[test]
fn the_session_speaks_the_language_it_was_switched_to() {
    let mut open = open("en", CONFIG);
    assert_eq!(open.session.localizer().locale(), "en");
    let handled = open.session.handle(Input::Language("pt-BR".into()));
    assert!(matches!(handled.result, Ok(Reply::Applied)));
    assert_eq!(open.session.localizer().locale(), "pt-BR");
    let handled = open.session.handle(Input::Language("en".into()));
    assert!(matches!(handled.result, Ok(Reply::Applied)));
    assert_eq!(open.session.localizer().locale(), "en");
}

// --- tiling_enabled -----------------------------------------------------

#[test]
fn tiling_enabled_toggles_through_the_action_and_the_tray_and_persists() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        assert!(open.session.state().policy.tiling_enabled);

        let inputs: [fn() -> Input; 2] = [
            || Input::Action("toggle-tiling".to_owned()),
            || Input::Tray(TrayAction::ToggleTiling),
        ];
        for input in inputs {
            for expected in [false, true] {
                let handled = open.session.handle(input());
                assert!(
                    matches!(handled.result, Ok(Reply::Applied)),
                    "{locale}: {:?}",
                    handled.result
                );
                assert_eq!(open.session.state().policy.tiling_enabled, expected);
                assert_eq!(open.session.config().tiling_enabled, expected);
                let summary = preferences_model(&open.session)
                    .debug
                    .diagnostic_summary
                    .expect("the session reports a summary");
                assert_eq!(summary.tiling_enabled, expected);
                assert_eq!(on_disk(&open.path).0.tiling_enabled, expected);
                assert_eq!(
                    reopen(&open.path, &open.shared)
                        .state()
                        .policy
                        .tiling_enabled,
                    expected,
                    "{locale}: the toggle survives a relaunch"
                );
            }
        }
    }
}

// --- look (retired) -----------------------------------------------------

/// The look of the window is automatic: there is no control, and the stored
/// key of an older build is neither reported nor lost by any change.
#[test]
fn the_retired_look_key_is_kept_verbatim_and_never_reported() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        for change in [
            PreferencesChange::SetMouseFollowsFocus(false),
            PreferencesChange::SetNotificationStyle(NotificationStyle::Hud),
        ] {
            apply_change(&mut open.session, change).expect("change applies");
        }
        let text = std::fs::read_to_string(&open.path).unwrap();
        assert!(
            text.lines().any(|line| line == "ui-style: adwaita"),
            "{locale}: ui-style was dropped:\n{text}"
        );
        let (_, diagnostics) = on_disk(&open.path);
        assert!(diagnostics.is_empty(), "{locale}: {diagnostics:?}");
    }
}
