// SPDX-License-Identifier: GPL-3.0-or-later
//! What the controller hands the UI: reload, the preferences callback and the command actions.

use super::*;

/// Re-reads the configuration (`SIGHUP`) and puts the language it now selects
/// in force, as [`apply_configured_language`] does at startup.
///
/// After a successful [`Input::Reload`], [`crate::configured_locale`] answers
/// again against the new file. When the answer is not the language in force,
/// the session switches through [`Input::Language`] and the controller through
/// `switch_language`, whose listeners follow it: the HUD, the running tray
/// menu and an open preferences window. That switch happens after the session
/// borrow is released, because those listeners borrow the session again. A
/// refused reload keeps the running configuration and its language.
pub fn reload_configuration(
    session: &Rc<RefCell<App>>,
    hud: Option<&Rc<RefCell<Option<Hud>>>>,
    links: &tessera_i18n::LocaleEnv,
) -> Handled {
    let (mut handled, switched) = {
        let mut session = session.borrow_mut();
        let handled = session.handle(Input::Reload);
        let locale = handled
            .result
            .is_ok()
            .then(|| crate::configured_locale(session.config(), links))
            .filter(|locale| *locale != session.localizer().locale());
        let switched = locale.map(|locale| {
            let feedback = session.handle(Input::Language(locale.to_owned())).feedback;
            (locale, feedback)
        });
        (handled, switched)
    };
    if handled.result.is_ok()
        && let Some(hud_cell) = hud
    {
        super::language::apply_hud_timeout(session, hud_cell);
    }
    if let Some((locale, feedback)) = switched {
        handled.feedback.extend(feedback);
        let _ = super::language::switch_language(locale);
    }
    handled
}

/// Whether `name` is accepted by GIO as an action name: non-empty ASCII
/// alphanumerics and dashes.
fn is_valid_action_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

/// Registers every command as an `app.<id>` GAction, skipping names
/// the preferences UI already owns, so D-Bus (`org.gtk.Actions`) and
/// `gapplication action` reach the same reducer as the keyboard.
pub(super) fn expose_command_actions(
    application: &ApplicationHandle,
    session: &Rc<RefCell<App>>,
    app_notifier: &Rc<RefCell<Notifier>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
) {
    // Discovered custom layouts are dynamic, so their ids come from the session
    // at registration time. Keys GIO rejects as action names stay reachable
    // only through `App::execute_action`.
    let custom_ids = session
        .borrow()
        .available_custom_layouts()
        .into_iter()
        .map(|key| format!("{CUSTOM_LAYOUT_ACTION_PREFIX}{key}"))
        .filter(|id| is_valid_action_name(id));
    for id in tessera_core::actions::action_ids()
        .into_iter()
        .chain(
            tessera_core::actions::RUNTIME_ACTION_IDS
                .iter()
                .map(|id| (*id).to_owned()),
        )
        .chain(custom_ids)
    {
        if application.actions().has_action(&id) {
            continue;
        }

        let session = Rc::clone(session);
        let app_notifier = Rc::clone(app_notifier);
        let active_locale = Rc::clone(active_locale);
        let action_id = id.clone();
        application.actions().add_action(
            &id,
            Rc::new(move || {
                let localizer = Localizer::with_locale(active_locale.get());
                let Handled { result, feedback } = session
                    .borrow_mut()
                    .handle(Input::Action(action_id.clone()));
                if let Err(error) = result {
                    report(&localizer, &error);
                }
                show_feedback(&app_notifier.borrow(), &localizer, feedback);
            }),
        );
    }
}

/// How a refused change reaches the preferences window.
///
/// A configuration file that could not be written is [`ChangeFailure::NotSaved`]:
/// the reader's value is valid and stays in the field for a retry, the window
/// shows a short sentence, and the system error is kept in the session for the
/// diagnostic report. A refusal that waits on a permission the user has not
/// granted is [`ChangeFailure::NeedsPermission`] with one sentence naming the
/// permission: the diagnostic wording stays for `--debug-info`. Every other refusal is a [`ChangeFailure::Rejected`]
/// with the localized reason. A refused shortcut shows only that reason (who
/// holds the combination, what is wrong with it): the row it appears under
/// already says which change it was, and the generic prefix would push the
/// useful words out of a narrow row.
fn change_failure(
    session: &Rc<RefCell<App>>,
    localizer: &Localizer,
    error: &AppError,
    shortcut: bool,
) -> ChangeFailure {
    if let Some(notice) = error.permission_notice(localizer) {
        return ChangeFailure::NeedsPermission(notice);
    }
    if !error.is_config_save() {
        let reason = if shortcut && error.message_id() == message_ids::PREFERENCES_CHANGE {
            error.render_cause(localizer)
        } else {
            None
        };
        return ChangeFailure::Rejected(reason.unwrap_or_else(|| error.render(localizer)));
    }
    // `CONFIG_SAVE` carries the system error as its detail; the other write
    // failures carry the reason in their id, so the report needs the rendered
    // sentence (reason and detail, when there is one), not an empty detail.
    let detail = if error.message_id() == message_ids::CONFIG_SAVE {
        error.detail().unwrap_or_default().to_owned()
    } else {
        error.render(localizer)
    };
    session.borrow_mut().last_write_failure = Some(detail.clone());

    ChangeFailure::NotSaved {
        message: localizer.text(message_ids::CHANGE_NOT_SAVED),
        detail,
    }
}

/// Drops the kept system error of a failed save once a change really wrote the
/// configuration since `saves_before`. A change that writes nothing (the
/// session-only rows) answers `Ok` without saying anything about the file, so
/// it leaves the failure for the diagnostic report.
fn forget_write_failure_if_saved(session: &Rc<RefCell<App>>, saves_before: u64) {
    let mut session = session.borrow_mut();
    if session.store.successful_saves() != saves_before {
        session.last_write_failure = None;
    }
}

/// The callback the controller hands the preferences window: it applies one
/// change and answers the failure the window shows on a refusal.
///
/// A language choice goes to [`apply_language`], which saves it and then
/// switches the running language outside the session borrow; sent alone
/// through the session it would be saved and the interface would keep the old
/// language. Every other change is an [`Input::Preferences`] for
/// [`App::handle`], the session's single entry point. Either way the
/// messages the session queued reach `notifier`, whatever the answer, and a
/// refusal is reported.
/// Errors render in `active_locale`, the language in force.
pub fn preferences_on_change(
    session: Rc<RefCell<App>>,
    notifier: Rc<RefCell<Notifier>>,
    active_locale: Rc<std::cell::Cell<&'static str>>,
    links: tessera_i18n::LocaleEnv,
) -> impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static {
    move |change: PreferencesChange| {
        let localizer = Localizer::with_locale(active_locale.get());
        // A language choice saves first and then switches the running
        // language, outside the session borrow taken below.
        if let PreferencesChange::SetLanguage(choice) = change {
            let saves_before = session.borrow().store.successful_saves();
            let Handled { result, feedback } = apply_language(&session, choice, &links);
            // The switch changed the language in force: its feedback speaks it.
            let switched = Localizer::with_locale(active_locale.get());
            show_feedback(&notifier.borrow(), &switched, feedback);
            return match result {
                Ok(_) => {
                    forget_write_failure_if_saved(&session, saves_before);
                    Ok(())
                }
                Err(error) => {
                    report(&localizer, &error);
                    Err(change_failure(&session, &localizer, &error, false))
                }
            };
        }
        let mut active_session = session.borrow_mut();
        let saves_before = active_session.store.successful_saves();
        let shortcut = matches!(
            change,
            PreferencesChange::SetShortcut { .. }
                | PreferencesChange::SetCommandShortcut { .. }
                | PreferencesChange::SetModifierGroup { .. }
        );
        let style = match &change {
            PreferencesChange::SetNotificationStyle(style) => Some(*style),
            _ => None,
        };
        let accent_changed = matches!(
            change,
            PreferencesChange::SetAccentFollow(_) | PreferencesChange::SetAccentColor(_)
        );
        let theme = match &change {
            PreferencesChange::SetTheme(theme) => Some(*theme),
            _ => None,
        };
        let Handled { result, feedback } = active_session.handle(Input::Preferences(change));
        drop(active_session);

        match result {
            Ok(Reply::Announce(announcement)) => announce(
                &notifier.borrow(),
                &localizer,
                &session.borrow(),
                announcement,
            ),
            // A new notification style already shows the queued messages.
            Ok(_) => {
                if let Some(style) = style {
                    notifier.borrow_mut().set_style(style);
                }
            }
            Err(error) => {
                report(&localizer, &error);
                show_feedback(&notifier.borrow(), &localizer, feedback);
                return Err(change_failure(&session, &localizer, &error, shortcut));
            }
        }
        // A saved theme is the scheme in force now: plugins and in-process listeners follow it.
        if let Some(theme) = theme {
            publish_scheme(tessera_ui::color_scheme::SchemeChoice::from(theme));
        }
        // A saved accent is the accent in force now: providers and plugins repaint with it.
        if accent_changed {
            crate::platform::publish_accent(crate::platform::configured_accent(
                &session.borrow().store.config,
            ));
        }
        forget_write_failure_if_saved(&session, saves_before);
        show_feedback(&notifier.borrow(), &localizer, feedback);
        Ok(())
    }
}

/// Puts the colour scheme in force in this binary's in-process listeners and in every UI plugin it loaded.
fn publish_scheme(choice: tessera_ui::color_scheme::SchemeChoice) {
    tessera_ui::plugin::notify_scheme(choice);
    #[cfg(all(target_os = "linux", feature = "ui-plugins"))]
    crate::platform::ui_plugin::broadcast_scheme(choice);
}

/// The startup log about the UI provider: the provider in use (`info`), and,
/// when it is not the first choice, the hand-over with its reasons (`warn`).
/// Localized: the startup speaks the user's language.
pub fn ui_provider_messages(
    localizer: &Localizer,
    id: UiProviderId,
    fallback: Option<&UiFallback>,
) -> (String, Option<String>) {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("provider", id.as_str());
    let in_use = localizer.text_with(message_ids::UI_PROVIDER, &args);
    let fallen = fallback.map(|fallback| {
        let reasons = crate::error::ui_reasons_text(localizer, &fallback.reasons);
        // The request as the user wrote it: `TESSERA_UI=x` or `ui-style=x`.
        args.set(
            "forced",
            fallback.forced_label().unwrap_or_else(|| "none".to_owned()),
        );
        args.set(
            "reasons",
            if reasons.is_empty() {
                "none".to_owned()
            } else {
                reasons
            },
        );
        localizer.text_with(message_ids::UI_PROVIDER_FALLBACK, &args)
    });
    (in_use, fallen)
}
