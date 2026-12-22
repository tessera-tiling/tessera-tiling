// SPDX-License-Identifier: GPL-3.0-or-later
//! Start at login is on after the first run and stays as the user leaves it.

use std::path::Path;

use tessera_i18n::Localizer;
use tessera_ui::autostart::{AutostartProvider, AutostartState};

/// Next to the configuration file: it records that the default was decided.
const DECIDED_MARKER: &str = "autostart-default";

/// The state of `provider`, after turning start at login on once.
///
/// Only a run with neither the marker nor a configuration file is a first run; an
/// earlier install keeps the choice it has. The marker is written before the
/// provider is asked, so a default without a durable record never comes back after
/// the user turned it off.
pub(super) fn with_first_run_default(
    provider: &dyn AutostartProvider,
    config_file: &Path,
    locale: &'static str,
) -> AutostartState {
    let state = provider.state();
    let marker = config_file.with_file_name(DECIDED_MARKER);
    if marker.exists() {
        return state;
    }
    let first_run = !config_file.exists();
    // On a real first run the configuration folder does not exist yet.
    let recorded = marker
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&marker, b""));
    if let Err(error) = recorded {
        tracing::warn!(%error, path = %marker.display(), "autostart default not recorded");
        return state;
    }
    if first_run
        && let Err(error) =
            std::fs::write(config_file.with_file_name(super::super::panel::MARKER), b"")
    {
        tracing::warn!(%error,"first arrangement notice unavailable");
    }
    if !first_run || state != AutostartState::Disabled {
        tracing::debug!(?state, first_run, "start at login left as it is");
        return state;
    }
    match provider.try_enable() {
        Ok(enabled) => {
            tracing::debug!(?enabled, "start at login turned on at the first run");
            enabled
        }
        Err(error) => {
            let text = Localizer::with_locale(locale).text(crate::message_ids::AUTOSTART_FAILED);
            tracing::warn!(%error, "{text}");
            state
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tessera_ui::autostart::AutostartError;

    struct Provider {
        state: Mutex<AutostartState>,
        enabled: AtomicU32,
        refuses: bool,
    }

    impl Provider {
        fn new(state: AutostartState) -> Self {
            Self {
                state: Mutex::new(state),
                enabled: AtomicU32::new(0),
                refuses: false,
            }
        }

        fn enabled(&self) -> u32 {
            self.enabled.load(Ordering::SeqCst)
        }
    }

    impl AutostartProvider for Provider {
        fn state(&self) -> AutostartState {
            self.state.lock().unwrap().clone()
        }
        fn try_enable(&self) -> Result<AutostartState, AutostartError> {
            self.enabled.fetch_add(1, Ordering::SeqCst);
            if self.refuses {
                return Err(AutostartError::IoFailure("refused".into()));
            }
            *self.state.lock().unwrap() = AutostartState::Enabled;
            Ok(AutostartState::Enabled)
        }
        fn try_disable(&self) -> Result<AutostartState, AutostartError> {
            *self.state.lock().unwrap() = AutostartState::Disabled;
            Ok(AutostartState::Disabled)
        }
    }

    fn config_in(dir: &tempfile::TempDir) -> std::path::PathBuf {
        dir.path().join("tessera.yml")
    }

    #[test]
    fn first_arrangement_only_fresh_installs_get_a_pending_notice() {
        for existing in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let config = dir.path().join("tessera.yml");
            let marker = dir.path().join(super::super::super::panel::MARKER);
            if existing {
                std::fs::write(&config, []).unwrap();
            }
            let provider = Provider::new(AutostartState::Disabled);
            let _ = with_first_run_default(&provider, &config, "en");
            assert_eq!(marker.exists(), !existing);
            if !existing {
                std::fs::remove_file(&marker).unwrap();
            }
            let _ = with_first_run_default(&provider, &config, "en");
            assert!(!marker.exists());
        }
    }
    #[test]
    fn the_first_run_turns_start_at_login_on() {
        let dir = tempfile::tempdir().unwrap();
        let provider = Provider::new(AutostartState::Disabled);
        let state = with_first_run_default(&provider, &config_in(&dir), "en");
        assert_eq!(state, AutostartState::Enabled);
        assert_eq!(provider.state(), AutostartState::Enabled);
        assert!(dir.path().join(DECIDED_MARKER).exists());
    }

    #[test]
    fn a_saved_off_is_not_turned_on_again_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let provider = Provider::new(AutostartState::Disabled);
        with_first_run_default(&provider, &config_in(&dir), "en");
        provider.try_disable().unwrap();
        let state = with_first_run_default(&provider, &config_in(&dir), "en");
        assert_eq!(state, AutostartState::Disabled);
        assert_eq!(provider.enabled(), 1, "enabled once, on the first run");
    }

    #[test]
    fn an_install_with_a_configuration_keeps_the_choice_it_has() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(config_in(&dir), "layouts: []\n").unwrap();
        let provider = Provider::new(AutostartState::Disabled);
        let state = with_first_run_default(&provider, &config_in(&dir), "en");
        assert_eq!(state, AutostartState::Disabled);
        assert_eq!(provider.enabled(), 0);
        assert!(dir.path().join(DECIDED_MARKER).exists());
    }

    #[test]
    fn a_first_run_with_no_configuration_folder_yet_turns_it_on() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("not-created-yet").join("tessera.yml");
        let provider = Provider::new(AutostartState::Disabled);
        let state = with_first_run_default(&provider, &config, "en");
        assert_eq!(state, AutostartState::Enabled);
        assert!(config.with_file_name(DECIDED_MARKER).exists());
    }

    #[test]
    fn an_unrecorded_default_is_not_applied() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("a-file");
        std::fs::write(&blocker, b"").unwrap();
        let config = blocker.join("tessera.yml");
        let provider = Provider::new(AutostartState::Disabled);
        let state = with_first_run_default(&provider, &config, "en");
        assert_eq!(state, AutostartState::Disabled);
        assert_eq!(provider.enabled(), 0);
    }

    #[test]
    fn a_provider_that_refuses_leaves_the_state_it_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut provider = Provider::new(AutostartState::Disabled);
        provider.refuses = true;
        let state = with_first_run_default(&provider, &config_in(&dir), "en");
        assert_eq!(state, AutostartState::Disabled);
    }

    #[test]
    fn an_unavailable_provider_is_not_asked() {
        let dir = tempfile::tempdir().unwrap();
        let unavailable = AutostartState::Unavailable {
            reason: AutostartError::Unsupported("test"),
        };
        let provider = Provider::new(unavailable.clone());
        let state = with_first_run_default(&provider, &config_in(&dir), "en");
        assert_eq!(state, unavailable);
        assert_eq!(provider.enabled(), 0);
    }
}
