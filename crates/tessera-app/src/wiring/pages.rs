// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session lends the pages an extension contributes: the facts they show and the
//! operations their changes run.

use std::path::Path;

use tessera_config::AppConfig;
use tessera_core::profiles::{Explanation, ProfileName};
use tessera_i18n::Localizer;
use tessera_ui::extension::FeatureGate;

use super::App;
use crate::error::AppError;
use tessera_core::saved_session::SessionName;

use crate::extensions::{Feature, PageHost, SyncFacts, WindowSessionFacts};

impl PageHost for App {
    fn gate(&self, feature: Feature) -> FeatureGate {
        self.feature_gate(feature)
    }

    fn localizer(&self) -> &Localizer {
        &self.localizer
    }

    fn config(&self) -> &AppConfig {
        &self.store.config
    }

    fn profile_facts(&self) -> crate::ProfileFacts {
        self.editor_facts()
    }
    fn save_profiles(
        &mut self,
        revision: &str,
        edit: &tessera_config::ProfileEdit,
    ) -> Result<(), AppError> {
        self.edit_profiles(revision, edit)
    }
    fn profile_explanation(&self) -> Option<&Explanation> {
        App::profile_explanation(self)
    }

    fn active_profile(&self) -> Option<&ProfileName> {
        App::active_profile(self)
    }

    fn manual_profile(&self) -> Option<&ProfileName> {
        App::manual_profile(self)
    }

    fn use_profile(&mut self, name: Option<&str>) -> Result<(), AppError> {
        self.choose_profile(name)
    }

    fn require(&self, feature: Feature) -> Result<(), AppError> {
        App::require(self, feature)
    }

    fn sync_facts(&self) -> SyncFacts {
        App::sync_facts(self)
    }

    fn set_sync_folder(&mut self, folder: &Path) -> Result<(), AppError> {
        Ok(App::set_sync_folder(self, folder)?)
    }

    fn disable_sync(&mut self) -> Result<(), AppError> {
        Ok(App::disable_sync(self)?)
    }

    fn sync_now(&mut self) -> Result<(), AppError> {
        Ok(App::sync_now(self)?)
    }

    fn resolve_sync_conflict(&mut self, key: &str, take_remote: bool) -> Result<(), AppError> {
        Ok(App::resolve_sync_conflict(self, key, take_remote)?)
    }

    fn close_restored_notice(&mut self) -> Result<(), AppError> {
        Ok(App::close_restored_notice(self)?)
    }

    fn window_sessions(&self) -> Option<WindowSessionFacts> {
        self.window_session_facts()
    }

    fn cancel_session(&mut self) {
        self.cancel_opening();
    }
    fn bind_session(&mut self, name: &str, keys: &str) -> Result<(), AppError> {
        self.require(Feature::WINDOW_SESSIONS)?;
        self.set_session_keys(name, keys)
    }
    fn save_session(&mut self, name: &str, windows: &[u64], replace: bool) -> Result<(), AppError> {
        let saved_at_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let name = session_name(name)?;
        let ids = windows
            .iter()
            .copied()
            .map(tessera_core::layout::WindowId::new)
            .collect::<Vec<_>>();
        self.save_selection(
            self.sessions_dir()?,
            name,
            replace,
            saved_at_unix,
            Some(&ids),
        )
    }

    fn restore_session(&mut self, name: &str) -> Result<(), AppError> {
        self.restore_session_named(name)
    }

    fn rename_session(&mut self, from: &str, to: &str) -> Result<(), AppError> {
        let (from, to) = (session_name(from)?, session_name(to)?);
        let dir = self.sessions_dir()?.to_path_buf();
        self.rename_window_session(&dir, &from, &to)
    }

    fn delete_session(&mut self, name: &str) -> Result<(), AppError> {
        let name = session_name(name)?;
        let dir = self.sessions_dir()?.to_path_buf();
        self.delete_window_session(&dir, &name, false)
    }
}

impl App {
    /// Restores the session `name`; the saved setting says whether missing applications
    /// are started.
    pub(crate) fn restore_session_named(&mut self, name: &str) -> Result<(), AppError> {
        let name = session_name(name)?;
        let dir = self.sessions_dir()?.to_path_buf();
        let launcher = self.session_launcher();
        self.restore_window_session(&dir, &name, launcher, true)?;
        self.window_sessions.card = true;
        self.schedule_card_close();
        Ok(())
    }
}

/// `name` as a session name, or `error-session-name`.
fn session_name(name: &str) -> Result<SessionName, AppError> {
    SessionName::new(name).map_err(|_| AppError::new(tessera_i18n::ids::ERROR_SESSION_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;

    #[test]
    fn a_bad_session_name_is_refused_with_the_name_error() {
        let (_dir, mut session) = session_with_config("");
        let error = PageHost::delete_session(&mut session, "../x").unwrap_err();
        assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_SESSION_NAME);
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;
    #[test]
    fn profile_save_denied_without_access() {
        let (_dir, mut app) = session_with_config("profiles: []\n");
        let before = std::fs::read(app.store.path()).unwrap();
        let facts = app.profile_facts();
        assert!(
            app.save_profiles(
                &facts.revision,
                &tessera_config::ProfileEdit::Delete { index: 0 }
            )
            .is_err()
        );
        assert_eq!(before, std::fs::read(app.store.path()).unwrap());
    }
}
