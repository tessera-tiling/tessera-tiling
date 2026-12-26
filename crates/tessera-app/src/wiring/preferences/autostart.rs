// SPDX-License-Identifier: GPL-3.0-or-later
//! Start-at-login changes from the preferences window.

use super::*;

/// Applies a start-at-login change.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::WelcomeShown => {
            session.welcome_visible = session.welcome().is_some();
            Ok(None)
        }
        PreferencesChange::SetWelcomeStartAtLogin(value) => {
            if session.welcome().is_some() {
                session.welcome_login = value;
            }
            Ok(None)
        }
        PreferencesChange::PressWelcome(press) => {
            use tessera_ui::preferences::WelcomePress;
            let Some(welcome) = session.welcome() else {
                session.welcome_visible = false;
                return Ok(None);
            };
            let arrange = press == WelcomePress::Arrange;
            if arrange && !welcome.can_arrange {
                return Ok(None);
            }
            if session.revisiting && !arrange {
                session.revisiting = false;
                session.welcome_visible = false;
                return Ok(None);
            }
            let before = session.feedback.len();
            if press != WelcomePress::Closed {
                session.accept_login_choice();
            }
            session.welcome_visible = false;
            dispatch(
                session,
                if arrange {
                    Command::EnableTiling
                } else {
                    Command::DisableTiling
                },
            )?;
            // The answer to the first question told a failed save.
            session.store.unsaved = None;
            if !arrange {
                session.welcome_failures.clear();
                let mut notice = session.welcome_notice(false);
                for failure in session.feedback.drain(before..) {
                    let level = notice.level.max(failure.level);
                    notice = notice.with_line(&failure.text).with_level(level);
                }
                session.push_feedback(notice);
            }
            Ok(None)
        }
        PreferencesChange::SetAutostart(val) => {
            let provider = session.autostart_provider()?;
            set_autostart(session, val, provider)
        }
        PreferencesChange::OpenAutostartSettings => {
            session.autostart_provider()?.open_settings()?;
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

/// Asks `provider` for the start-at-login state `enabled` and caches what it
/// verified. A provider that cannot change it fails the change: the switch
/// goes back instead of showing a state the system does not have.
fn set_autostart(
    session: &mut App,
    enabled: bool,
    provider: Box<dyn tessera_ui::autostart::AutostartProvider>,
) -> Result<Option<Announcement>, AppError> {
    use tessera_ui::autostart::{AutostartError, AutostartState};
    let failed = |error: AutostartError| {
        AppError::with_detail(message_ids::AUTOSTART_FAILED, error.detail())
    };
    let state = if enabled {
        provider.try_enable()
    } else {
        provider.try_disable()
    }
    .map_err(failed)?;
    match state {
        AutostartState::Enabled => session.set_autostart_enabled(true),
        AutostartState::Disabled => session.set_autostart_enabled(false),
        AutostartState::Unavailable { reason } => return Err(failed(reason)),
    }
    Ok(None)
}

impl App {
    pub fn wait_for_welcome_at_login(&mut self) {
        self.login_pending =
            self.store.fault.is_none() && self.first_question && !self.accessibility_withheld();
    }

    /// Consume one request before dispatching it, so reentrant ticks cannot show it twice.
    pub fn take_welcome_action(&mut self) -> Option<&'static str> {
        self.take_welcome_at_login()
            .then_some(tessera_ui::PREFERENCES_ACTION)
    }

    pub fn take_welcome_at_login(&mut self) -> bool {
        if std::mem::take(&mut self.welcome_requested) {
            return self.welcome().is_some();
        }
        if !self.login_pending || !self.welcome().is_some_and(|w| w.can_arrange) {
            return false;
        }
        self.login_pending = false;
        !self.welcome_visible
    }

    pub fn welcome(&self) -> Option<tessera_ui::preferences::Welcome> {
        if self.store.fault.is_some() {
            return None;
        }
        (self.first_question || self.revisiting).then(|| tessera_ui::preferences::Welcome {
            start_at_login: (!matches!(
                self.host.autostart,
                tessera_ui::autostart::AutostartState::Unavailable { .. }
            ))
            .then_some(self.welcome_login),
            can_arrange: self.missing_tiling_operations().is_empty()
                && !self.state.validity.resync_required(),
            needs_permission: self.accessibility_withheld(),
        })
    }

    /// A decision about the organization, whichever way it came, answers the first question.
    pub(in crate::wiring) fn answer_first_question(&mut self, enabled: bool) {
        if enabled && self.welcome_visible {
            self.accept_login_choice();
        }
        self.welcome_visible = false;
        self.first_question = false;
        self.revisiting = false;
        self.store.config.tiling_enabled = enabled;
        let saved = self.save();
        if saved.is_ok() {
            crate::wiring::startup::first_start::answered(self.store.path());
        } else if let Err(error) = &saved {
            if let Err(reason) =
                crate::wiring::startup::first_start::remember(self.store.path(), enabled)
            {
                tracing::warn!(%reason, "cannot record first tiling decision");
            }
            if enabled {
                self.welcome_failures.push(error.render(&self.localizer));
            }
        }
        self.report_failed_save(saved);
    }

    fn accept_login_choice(&mut self) {
        if let Some(value) = self.welcome().and_then(|w| w.start_at_login)
            && self.autostart_enabled() != value
            && let Err(error) = apply(self, PreferencesChange::SetAutostart(value))
        {
            let reason = error.render(&self.localizer);
            self.welcome_failures.push(reason);
            self.push_feedback(error.notice(&self.localizer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;
    use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};

    struct Fake(Result<AutostartState, &'static str>);

    impl AutostartProvider for Fake {
        fn state(&self) -> AutostartState {
            AutostartState::Disabled
        }
        fn try_enable(&self) -> Result<AutostartState, AutostartError> {
            self.0
                .clone()
                .map_err(|r| AutostartError::IoFailure(r.to_owned()))
        }
        fn try_disable(&self) -> Result<AutostartState, AutostartError> {
            self.try_enable()
        }
    }

    #[test]
    fn the_session_caches_the_state_the_provider_verified() {
        let (_dir, mut session) = session_with_config("");
        set_autostart(
            &mut session,
            true,
            Box::new(Fake(Ok(AutostartState::Enabled))),
        )
        .unwrap();
        assert!(session.autostart_enabled());
        set_autostart(
            &mut session,
            false,
            Box::new(Fake(Ok(AutostartState::Disabled))),
        )
        .unwrap();
        assert!(!session.autostart_enabled());
    }

    /// One provider whose state the tray toggle and the preferences switch both
    /// read and write.
    #[derive(Clone)]
    struct SharedProvider(std::sync::Arc<std::sync::atomic::AtomicBool>);

    impl SharedProvider {
        fn on(&self) -> bool {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }

        fn state_of(enabled: bool) -> AutostartState {
            if enabled {
                AutostartState::Enabled
            } else {
                AutostartState::Disabled
            }
        }
    }

    impl AutostartProvider for SharedProvider {
        fn state(&self) -> AutostartState {
            Self::state_of(self.on())
        }
        fn try_enable(&self) -> Result<AutostartState, AutostartError> {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(self.state())
        }
        fn try_disable(&self) -> Result<AutostartState, AutostartError> {
            self.0.store(false, std::sync::atomic::Ordering::SeqCst);
            Ok(self.state())
        }
    }

    #[test]
    fn the_autostart_switch_changes_the_platform_provider_and_the_cached_state() {
        let (_dir, mut session) = session_with_config("");
        let provider = SharedProvider(std::sync::Arc::default());

        set_autostart(&mut session, true, Box::new(provider.clone())).unwrap();
        assert!(session.autostart_enabled());
        assert!(provider.on(), "the switch changed the provider's state");

        set_autostart(&mut session, false, Box::new(provider.clone())).unwrap();
        assert!(!provider.on() && !session.autostart_enabled());
    }

    #[test]
    fn a_session_without_the_live_environment_leaves_the_computer_as_it_is() {
        let (_dir, mut session) = session_with_config("");
        let error = apply(&mut session, PreferencesChange::SetAutostart(true)).unwrap_err();
        assert_eq!(error.detail(), Some(std::env::consts::OS));
        assert!(!session.autostart_enabled());
        for change in [
            PreferencesChange::OpenConfigFolder,
            PreferencesChange::OpenCustomLayoutsFolder,
            PreferencesChange::OpenNotificationSettings,
        ] {
            assert!(
                super::super::apply_change_inner(&mut session, change.clone()).is_err(),
                "{change:?}"
            );
        }
    }

    #[test]
    fn a_failed_autostart_change_is_reported() {
        let (_dir, mut session) = session_with_config("");
        session.set_autostart_enabled(false);
        let error = set_autostart(&mut session, true, Box::new(Fake(Err("denied")))).unwrap_err();
        assert_eq!(
            error.message_id(),
            tessera_i18n::ids::ERROR_APP_AUTOSTART_FAILED
        );
        assert_eq!(error.detail(), Some("denied"));
        assert!(!session.autostart_enabled());
    }

    #[test]
    fn an_unavailable_autostart_is_reported_and_not_cached() {
        let (_dir, mut session) = session_with_config("");
        session.set_autostart_enabled(false);
        let unavailable = AutostartState::Unavailable {
            reason: AutostartError::Unsupported("test"),
        };
        let error = set_autostart(&mut session, true, Box::new(Fake(Ok(unavailable)))).unwrap_err();
        assert_eq!(
            error.message_id(),
            tessera_i18n::ids::ERROR_APP_AUTOSTART_FAILED
        );
        assert!(!session.autostart_enabled());
    }

    #[test]
    fn the_autostart_failure_id_exists_in_every_locale() {
        let english = tessera_i18n::Localizer::with_locale("en").text("error-app-autostart-failed");
        for locale in tessera_i18n::shipped_locales() {
            let text =
                tessera_i18n::Localizer::with_locale(locale).text("error-app-autostart-failed");
            assert_ne!(text, "error-app-autostart-failed", "{locale} is missing it");
            if locale != "en" {
                assert_ne!(text, english, "{locale} copies English");
            }
        }
    }
}
