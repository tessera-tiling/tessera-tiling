// SPDX-License-Identifier: GPL-3.0-or-later
//! What the controller hands the UI: reload, the preferences callback and the command actions.

use super::*;

/// Re-reads the configuration (`SIGHUP`) and puts the language it now selects in force
/// ([`follow_configured_language`](super::language::follow_configured_language)). A refused
/// reload keeps the running configuration and its language.
pub fn reload_configuration(
    session: &Rc<RefCell<App>>,
    links: &tessera_i18n::LocaleEnv,
) -> Handled {
    let mut handled = session.borrow_mut().handle(Input::Reload);
    // Asked for once the file is in force, also when a later step of the reload fails.
    let follows = session.borrow_mut().take_language_request();
    if follows {
        let feedback = super::language::follow_configured_language(session, links);
        handled.feedback.extend(feedback);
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
    let detail = session.borrow_mut().report_write_failure(error);
    ChangeFailure::NotSaved {
        message: localizer.text(message_ids::CHANGE_NOT_SAVED),
        detail,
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
    hud: Rc<RefCell<Option<Hud>>>,
    notifier: Rc<RefCell<Notifier>>,
    active_locale: Rc<std::cell::Cell<&'static str>>,
    links: tessera_i18n::LocaleEnv,
) -> impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static {
    move |change: PreferencesChange| {
        let localizer = Localizer::with_locale(active_locale.get());
        // A language choice is saved first and then switches the running
        // language, outside the session borrow taken below.
        if let PreferencesChange::SetLanguage(choice) = change {
            let Handled { result, feedback } = apply_language(&session, choice, &links);
            // The switch changed the language in force: its feedback speaks it.
            let switched = Localizer::with_locale(active_locale.get());
            show_feedback(&notifier.borrow(), &switched, feedback);
            return match result {
                Ok(_) => Ok(()),
                Err(error) => {
                    if !error.is_config_save() {
                        report(&localizer, &error);
                    }
                    let failure = change_failure(&session, &switched, &error, false);
                    show_feedback(
                        &notifier.borrow(),
                        &switched,
                        std::mem::take(&mut session.borrow_mut().feedback),
                    );
                    Err(failure)
                }
            };
        }
        let mut active_session = session.borrow_mut();
        let shortcut = matches!(
            change,
            PreferencesChange::SetBindings(_)
                | PreferencesChange::SetShortcut { .. }
                | PreferencesChange::SetCommandShortcut { .. }
                | PreferencesChange::SetModifierGroup { .. }
        );
        let Handled { result, feedback } = active_session.handle_window_change(change);
        drop(active_session);

        match result {
            Ok(Reply::Announce(announcement)) => announce(
                &notifier.borrow(),
                &localizer,
                &session.borrow(),
                announcement,
            ),
            Ok(_) => {}
            Err(error) => {
                if !error.is_config_save() {
                    report(&localizer, &error);
                }
                // The window displays the rejection. Give it the monitor-specific
                // sentence instead of also sending that sentence to the notifier.
                let mut messages = feedback;
                let failure = if let Some(notice) = error.room_notice(&localizer) {
                    match error.output_without_room() {
                        Some(output) => ChangeFailure::NoRoom {
                            message: notice.text,
                            output: output.to_owned(),
                        },
                        None => ChangeFailure::Rejected(notice.text),
                    }
                } else {
                    change_failure(&session, &localizer, &error, shortcut)
                };
                messages.append(&mut session.borrow_mut().feedback);
                // A change whose save failed is in force too.
                apply_live_settings(&session, &hud, &notifier);
                show_feedback(&notifier.borrow(), &localizer, messages);
                return Err(failure);
            }
        }
        // A new notification style already shows the queued messages.
        apply_live_settings(&session, &hud, &notifier);
        show_feedback(&notifier.borrow(), &localizer, feedback);
        Ok(())
    }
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

#[cfg(test)]
mod refusal_tests {
    use super::*;
    use tessera_core::layout::{LayoutId, WindowId};
    use tessera_core::{Command, LearnedMinimum, OutputId, Window, WorkspaceId};
    use tessera_ui::hud::HudNotice;
    use tessera_ui::{NotificationError, NotificationStrategy};

    #[derive(Default)]
    struct Shown(RefCell<Vec<String>>);

    impl NotificationStrategy for Shown {
        fn try_deliver(&self, _: &str, content: &HudNotice) -> Result<(), NotificationError> {
            self.0.borrow_mut().push(content.text.clone());
            Ok(())
        }
    }

    #[test]
    fn a_refusal_in_presentation_mode_keeps_the_waiting_notice() {
        let (_dir, mut app) = crate::wiring::session_helpers::session_with_config("");
        let output = OutputId::new(0);
        app.state.set_work_area(
            output,
            tessera_core::geometry::Rect::new(0, 0, 1000, 800).unwrap(),
        );
        for id in 1..=3 {
            let id = WindowId::new(id);
            let window = Window::new(id, output, WorkspaceId::new(0));
            tessera_core::apply_command(&mut app.state, Command::AddWindow(Box::new(window)))
                .unwrap();
            app.state.record_learned_minimum(
                id,
                LearnedMinimum {
                    width: 400,
                    height: 0,
                },
            );
        }
        app.push_feedback(tessera_ui::hud::HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Earlier message",
        ));
        app.state.presentation_mode = true;
        let shown = Rc::new(Shown::default());
        let notifier = Notifier::with_strategies(
            tessera_settings::NotificationStyle::Hud,
            shown.clone(),
            shown.clone(),
        );
        let change = preferences_on_change(
            Rc::new(RefCell::new(app)),
            Rc::default(),
            Rc::new(RefCell::new(notifier)),
            Rc::new(std::cell::Cell::new("en")),
            tessera_i18n::LocaleEnv::new(Some("en"), &[]),
        );
        let ChangeFailure::NoRoom {
            message: reason, ..
        } = change(PreferencesChange::OnOutput {
            output: output.raw(),
            change: Box::new(PreferencesChange::SelectLayout(LayoutId::Column)),
        })
        .unwrap_err()
        else {
            panic!("expected a refusal")
        };
        assert!(reason.contains("do not fit"), "{reason}");
        assert_eq!(shown.0.take(), ["Earlier message"]);
    }
}
