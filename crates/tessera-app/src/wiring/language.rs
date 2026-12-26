// SPDX-License-Identifier: GPL-3.0-or-later
//! Language switching: the startup language, runtime switches, and the
//! listener that keeps the HUD in step with them.

use super::*;
use crate::runtime::hud_controller::{report, show_feedback};

/// Applies a runtime language switch to the state the controller owns outside
/// GTK: the session localizer and the locale every message-rendering closure
/// reads. Returns the normalized locale now in force and the feedback the
/// switch produced.
///
/// The HUD is rebuilt by the caller, because it needs the live application.
///
/// A switch the configuration does not already answer (`app.set-language`)
/// is the user's choice: it is saved as `language` first, through the same
/// [`PreferencesChange::SetLanguage`] the Preferences window sends, so a later reload keeps it.
/// A switch that follows
/// the configuration (a saved choice, a reload, `TESSERA_LANG`) writes
/// nothing.
pub fn apply_language_switch(
    session: &Rc<RefCell<App>>,
    active_locale: &std::cell::Cell<&'static str>,
    tag: &str,
    links: &tessera_i18n::LocaleEnv,
) -> (&'static str, Vec<HudNotice>) {
    let chosen = Localizer::with_locale(tag).locale();
    let mut feedback = Vec::new();
    if chosen != crate::configured_locale(session.borrow().config(), links) {
        let saved =
            session
                .borrow_mut()
                .handle(Input::Preferences(PreferencesChange::SetLanguage(Some(
                    chosen,
                ))));
        if let Err(error) = saved.result {
            report(session.borrow().localizer(), &error);
        }
        feedback.extend(saved.feedback);
    }
    let handled = session.borrow_mut().handle(Input::Language(tag.to_owned()));
    if let Err(error) = handled.result {
        report(session.borrow().localizer(), &error);
    }
    let locale = session.borrow().localizer().locale();
    active_locale.set(locale);
    feedback.extend(handled.feedback);
    (locale, feedback)
}

/// Rebuilds the running tray's menu in `locale`, if the session has a tray.
pub fn relocalize_tray(
    tray: &RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>,
    locale: &str,
) {
    let localizer = Arc::new(Localizer::with_locale(locale));
    if let Some(handle) = tray.borrow().as_ref()
        && let Err(error) = handle.set_localizer(Arc::clone(&localizer))
    {
        super::tray::report_tray_failure(&error, &localizer);
    }
}

/// Puts `locale` in force in this binary and in every UI plugin it loaded,
/// returning the resolved [`Localizer`].
///
/// A plugin is its own copy of `tessera-ui`, with its own language listeners, so the
/// binary's switch alone never reaches it: every runtime switch ends here.
pub(super) fn switch_language(locale: &str) -> Localizer {
    let localizer = crate::switch_language(locale);
    #[cfg(all(target_os = "linux", feature = "ui-plugins"))]
    crate::platform::ui_plugin::broadcast_language(localizer.locale());
    localizer
}

/// Applies a language chosen in the preferences window: saves it, and unless
/// it is refused switches the language of the running interface to the one
/// the configuration selects (`TESSERA_LANG`, then `language`,
/// then the system languages).
///
/// The save goes through [`App::handle`] as an [`Input::Preferences`], the
/// session's single entry point; the returned answer carries its result and
/// feedback. The switch happens after the session borrow is released: the
/// language listeners installed at startup borrow the session again to follow
/// the new language, so switching while it is borrowed would panic. A choice whose
/// save failed is in force too, and its save is tried again.
pub fn apply_language(
    session: &Rc<RefCell<App>>,
    choice: Option<&'static str>,
    links: &tessera_i18n::LocaleEnv,
) -> Handled {
    let (handled, locale) = {
        let mut session = session.borrow_mut();
        let handled = session.handle(Input::Preferences(PreferencesChange::SetLanguage(choice)));
        let kept = |error: &AppError| error.is_config_save();
        let locale = handled
            .result
            .as_ref()
            .map_or_else(kept, |_| true)
            .then(|| crate::configured_locale(session.config(), links));
        (handled, locale)
    };
    if let Some(locale) = locale {
        let _ = switch_language(locale);
    }
    handled
}

/// Puts the language the configuration selects in force when it is not the one the session
/// speaks, and returns the feedback of the switch.
///
/// The session switches through [`Input::Language`] and the controller through
/// `switch_language`, whose listeners follow it: the HUD, the running tray menu and an open
/// preferences window. The listeners run after the session borrow is released, because they
/// borrow the session again.
pub(crate) fn follow_configured_language(
    session: &Rc<RefCell<App>>,
    links: &tessera_i18n::LocaleEnv,
) -> Vec<HudNotice> {
    let locale = crate::configured_locale(session.borrow().config(), links);
    if locale == session.borrow().localizer().locale() {
        return Vec::new();
    }
    let handled = session
        .borrow_mut()
        .handle(Input::Language(locale.to_owned()));
    let _ = switch_language(locale);
    handled.feedback
}

/// Puts the language of the controller in force once its configuration is
/// read, and returns the resolved [`Localizer`] with the session's answer.
///
/// [`crate::configured_locale`] answers; the session localizer (through
/// [`App::handle`] and [`Input::Language`], the session's single entry
/// point) and the controller's listeners are then pinned to that answer, so
/// the preferences window and the HUD speak what the controller speaks. The
/// feedback in the answer is the caller's to show.
///
/// Pattern: one function so the three steps cannot drift apart.
pub fn apply_configured_language(
    session: &mut App,
    links: &tessera_i18n::LocaleEnv,
) -> (Localizer, Handled) {
    let locale = crate::configured_locale(session.config(), links);
    let handled = session.handle(Input::Language(locale.to_owned()));
    let localizer = switch_language(session.localizer().locale());
    (localizer, handled)
}

/// Recreates the session localizer and the HUD when the language changes.
///
/// `app.set-language`: tessera-ui records the locale and rebuilds an open
/// preferences window; this listener recreates the session localizer and the
/// HUD, which tessera-ui cannot reach. It runs before the window is rebuilt,
/// so the new snapshot already speaks the new language.
pub(super) fn install_language_listener(
    session: &Rc<RefCell<App>>,
    hud: &Rc<RefCell<Option<Hud>>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    application: &ApplicationHandle,
    app_notifier: &Rc<RefCell<Notifier>>,
) {
    crate::connect_language_changed({
        let session = Rc::clone(session);
        let hud = Rc::clone(hud);
        let active_locale = Rc::clone(active_locale);
        let application = application.clone();
        let app_notifier = Rc::clone(app_notifier);

        move |new_localizer| {
            let (_, feedback) = apply_language_switch(
                &session,
                &active_locale,
                new_localizer.locale(),
                &crate::platform::locale_env(),
            );
            // The HUD took its title from the old language when it was built.
            if let Some(old) = hud.borrow_mut().take() {
                old.destroy();
            }
            // The configured duration may have changed since the old HUD was
            // built, so the rebuilt one reads the running configuration.
            let timeout = configured_hud_timeout(&session);
            *hud.borrow_mut() = Some(Hud::for_application(
                &application,
                timeout,
                std::sync::Arc::new(Localizer::with_locale(
                    session.borrow().localizer().locale(),
                )),
                session.borrow().drawn(),
            ));
            show_feedback(
                &app_notifier.borrow(),
                session.borrow().localizer(),
                feedback,
            );
        }
    });
}

/// The HUD display duration the running configuration asks for.
///
/// Both HUD creation sites read it through here, so the startup HUD and the
/// one a language switch rebuilds never disagree about the setting.
pub fn configured_hud_timeout(session: &Rc<RefCell<App>>) -> std::time::Duration {
    session.borrow().config().hud_duration()
}
