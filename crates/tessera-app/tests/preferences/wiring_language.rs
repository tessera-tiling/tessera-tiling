// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use tessera_app::AppError;
use tessera_app::configured_locale;
use tessera_app::wiring::{
    App, Input, apply_hud_timeout, apply_language_switch, configured_hud_timeout,
    preferences_model, reload_configuration, relocalize_tray,
};
use tessera_app_test_support::SpyHudSurface;
use tessera_app_test_support::harness::session::isolated_session;
use tessera_config::AppConfig;
use tessera_i18n::Localizer;
use tessera_settings::{HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN};
use tessera_ui::{Hud, PreferencesChange};

/// Applies one preferences change through the session's entry point.
fn apply_change(session: &mut App, change: PreferencesChange) -> Result<(), AppError> {
    session
        .handle(Input::Preferences(change))
        .result
        .map(|_| ())
}

use tessera_ui::tray::TrayError;
/// A tray that records the locale of every localizer it is handed.
///
/// Pattern: none (test double, a spy) — it stands for the ksni tray,
/// which needs a session bus.
struct RecordingTray(Arc<std::sync::Mutex<Vec<&'static str>>>);

impl tessera_ui::tray::TrayHandle for RecordingTray {
    fn update(
        &self,
        _icon: tessera_ui::tray::TrayIcon,
        _tree: &tessera_ui::toolkit::component::Tree,
        _drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<(), TrayError> {
        Ok(())
    }

    fn set_localizer(&self, localizer: Arc<Localizer>) -> Result<(), TrayError> {
        self.0
            .lock()
            .expect("recorded locales")
            .push(localizer.locale());
        Ok(())
    }

    fn shutdown(self: Box<Self>) -> Result<(), TrayError> {
        Ok(())
    }
}

/// The tray started in one language follows a runtime switch; a session
/// without a tray (hidden icon, no watcher) ignores it.
#[test]
fn a_language_switch_relocalizes_the_running_tray() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let tray: RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>> =
        RefCell::new(Some(Box::new(RecordingTray(Arc::clone(&seen)))));

    relocalize_tray(&tray, "pt-BR");
    relocalize_tray(&tray, "en");
    assert_eq!(*seen.lock().expect("recorded locales"), ["pt-BR", "en"]);

    relocalize_tray(&RefCell::new(None), "pt-BR");
}

/// A runtime switch (`app.set-language`)
/// writes `language`, so a later reload never undoes it and the file and
/// the session agree.
#[test]
fn a_runtime_language_switch_is_saved_and_survives_a_reload() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera/tessera.yml");
    let session = Rc::new(RefCell::new(isolated_session(path.clone())));
    let active_locale = std::cell::Cell::new("en");

    apply_language_switch(
        &session,
        &active_locale,
        "pt-BR",
        &tessera_i18n::LocaleEnv::default(),
    );

    let (on_disk, _) = tessera_config::load_config(&path).expect("the switch wrote the file");
    assert_eq!(on_disk.language().locale(), Some("pt-BR"));
    reload_configuration(&session, None, &tessera_i18n::LocaleEnv::default())
        .result
        .expect("reload");
    assert_eq!(session.borrow().localizer().locale(), "pt-BR");
}

#[test]
fn language_switch_recreates_the_session_localizer_and_the_next_snapshot() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let session = Rc::new(RefCell::new(isolated_session(
        dir.path().join("tessera/tessera.yml"),
    )));
    let active_locale = std::cell::Cell::new("en");
    assert_eq!(session.borrow().localizer().locale(), "en");
    let english_layouts = preferences_model(&session.borrow()).layouts.entries.clone();

    let (applied, _) = apply_language_switch(
        &session,
        &active_locale,
        "pt-BR",
        &tessera_i18n::LocaleEnv::default(),
    );

    assert_eq!(applied, "pt-BR");
    assert_eq!(active_locale.get(), "pt-BR");
    assert_eq!(session.borrow().localizer().locale(), "pt-BR");
    let portuguese_layouts = preferences_model(&session.borrow()).layouts.entries.clone();
    assert_eq!(english_layouts.len(), portuguese_layouts.len());
    assert_ne!(
        english_layouts, portuguese_layouts,
        "the preferences snapshot is rebuilt from the new localizer"
    );

    // An unshipped tag degrades to English like every other entry point.
    assert_eq!(
        apply_language_switch(
            &session,
            &active_locale,
            "xx",
            &tessera_i18n::LocaleEnv::default()
        )
        .0,
        "en"
    );
    assert_eq!(active_locale.get(), "en");
    assert_eq!(
        preferences_model(&session.borrow()).layouts.entries.clone(),
        english_layouts
    );
}

/// The duration both HUD creation sites read comes from the running
/// configuration, and a reload applies it to the live HUD.
#[test]
fn the_hud_duration_follows_the_configuration_across_a_reload() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera/tessera.yml");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "hud-duration-ms: 900\n").unwrap();

    let session = Rc::new(RefCell::new(isolated_session(path.clone())));
    assert_eq!(
        configured_hud_timeout(&session),
        std::time::Duration::from_millis(900)
    );

    let applied = Rc::new(Cell::new(configured_hud_timeout(&session)));
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(
        SpyHudSurface(Rc::clone(&applied)),
    )))));

    // Change the file before the reload to prove it re-reads and updates the live HUD.
    std::fs::write(&path, "hud-duration-ms: 1800\n").unwrap();

    reload_configuration(&session, Some(&hud), &tessera_i18n::LocaleEnv::default())
        .result
        .expect("reload");

    assert_eq!(
        configured_hud_timeout(&session),
        std::time::Duration::from_millis(1800)
    );
    assert_eq!(applied.get(), std::time::Duration::from_millis(1800));
}

/// The notice time edited in the preferences window is saved, refused outside the
/// settings bounds, and reaches the live HUD through the same path as a reload.
#[test]
fn a_hud_duration_edit_is_saved_bounded_and_applied_to_the_live_hud() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let session = Rc::new(RefCell::new(isolated_session(
        dir.path().join("tessera/tessera.yml"),
    )));
    let applied = Rc::new(Cell::new(Duration::ZERO));
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(
        SpyHudSurface(Rc::clone(&applied)),
    )))));

    let refused = apply_change(
        &mut session.borrow_mut(),
        PreferencesChange::SetHudDuration(HUD_DURATION_MS_MIN - 1),
    );
    assert!(
        refused.is_err(),
        "a value below the configured floor is refused"
    );
    assert_eq!(
        configured_hud_timeout(&session),
        Duration::from_millis(1200),
        "a refused edit keeps the saved time"
    );

    apply_change(
        &mut session.borrow_mut(),
        PreferencesChange::SetHudDuration(HUD_DURATION_MS_MAX),
    )
    .expect("the configured maximum is accepted");
    apply_hud_timeout(&session, &hud);
    assert_eq!(
        configured_hud_timeout(&session),
        Duration::from_millis(u64::from(HUD_DURATION_MS_MAX))
    );
    assert_eq!(
        applied.get(),
        Duration::from_millis(u64::from(HUD_DURATION_MS_MAX))
    );
}

/// Each screen edge is written to its own key.
#[test]
fn the_padding_sides_edit_saves_each_side_on_its_own() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let mut session = isolated_session(dir.path().join("tessera/tessera.yml"));

    apply_change(
        &mut session,
        PreferencesChange::SetPaddingSides {
            top: 4,
            right: 5,
            bottom: 6,
            left: 7,
        },
    )
    .expect("sides");

    let padding = session.config().screen_padding();
    assert_eq!(
        (padding.top, padding.right, padding.bottom, padding.left),
        (4, 5, 6, 7)
    );
}

/// Once the configuration is read, the controller speaks the
/// `language` preference unless `TESSERA_LANG` says otherwise; `auto` and
/// an unknown value leave the POSIX variables in charge.
#[test]
fn the_startup_language_reads_the_preference_below_tessera_lang() {
    let configured = |language: &str| {
        let mut config = AppConfig::default();
        let mut preferences = config.preferences().unwrap();
        preferences.language = language.to_owned();
        config.set_preferences(&preferences).unwrap();
        config
    };
    let env = |variables: &[(&str, &str)]| {
        tessera_i18n::LocaleEnv::from_vars(|name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    };

    let portuguese = configured("pt-BR");
    assert_eq!(
        configured_locale(&portuguese, &env(&[("LANG", "en_US.UTF-8")])),
        "pt-BR"
    );
    assert_eq!(
        configured_locale(
            &portuguese,
            &env(&[("TESSERA_LANG", "en"), ("LANG", "pt_BR.UTF-8")])
        ),
        "en"
    );
    for language in ["auto", "xx"] {
        assert_eq!(
            configured_locale(&configured(language), &env(&[("LC_ALL", "pt_BR.UTF-8")])),
            "pt-BR",
            "language: {language}"
        );
    }
}
