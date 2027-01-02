// SPDX-License-Identifier: GPL-3.0-or-later
//! Support changes from the preferences window: a pasted key, the release of the seat, the
//! removal of the stored key and the folder of the configuration file.

use super::*;

/// Applies a support change.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::ConfirmInstallation(text) => {
            session.change_license(crate::extensions::LicenseChange::ConfirmInstallation(&text))?;
            Ok(None)
        }
        PreferencesChange::ActivateLicense(text) => {
            session.activate_license(&text)?;
            Ok(None)
        }
        PreferencesChange::RemoveLicense => {
            session.remove_license()?;
            Ok(None)
        }
        PreferencesChange::StopLicenseWait => {
            session.change_license(crate::extensions::LicenseChange::StopWaiting)?;
            Ok(None)
        }
        PreferencesChange::DeactivateSeat => {
            session.deactivate_seat()?;
            Ok(None)
        }
        PreferencesChange::OpenConfigFile => {
            session
                .host
                .services
                .opener
                .open(tessera_ui::OpenRequest {
                    target: tessera_ui::OpenTarget::File(session.store.path().into()),
                })
                .map_err(|e| AppError::with_detail(message_ids::COMMAND, e.to_string()))?;
            Ok(None)
        }
        PreferencesChange::RetryConfiguration => {
            session.reload_config().map_err(|_| {
                let line = session.store.fault.as_ref().and_then(|fault| fault.line);
                match line {
                    Some(line) => AppError::with_args(
                        tessera_i18n::ids::UI_CONFIG_RETRY_LINE,
                        vec![("line", crate::error::ErrorArg::Text(line.to_string()))],
                    ),
                    None => AppError::new(tessera_i18n::ids::UI_CONFIG_RETRY),
                }
            })?;
            Ok(None)
        }
        PreferencesChange::OpenLogFolder => {
            let file = crate::platform::dirs()?
                .log_file("tessera")
                .ok_or_else(|| unsupported("log-folder"))?;
            open_directory(
                session,
                file.parent().ok_or_else(|| unsupported("log-folder"))?,
            )?;
            Ok(None)
        }
        PreferencesChange::SaveNow => {
            session.store.refuse_while_broken()?;
            session.save().inspect_err(|error| {
                session.report_write_failure(error);
            })?;
            Ok(None)
        }
        PreferencesChange::ReevaluateWindows => {
            session.execute_action("reevaluate-windows")?;
            session.problems.first_failure = None;
            Ok(None)
        }
        PreferencesChange::RegisterShortcuts => {
            session.register_shortcuts()?;
            Ok(None)
        }
        PreferencesChange::ReloadConfiguration => {
            if session.store.disk_changed()? {
                for diagnostic in session.reload_config()? {
                    crate::runtime::hud_controller::report_diagnostic(
                        &session.localizer,
                        &diagnostic,
                    );
                }
                session.record_preferences_change(tessera_ui::SessionChange::Values);
            }
            Ok(None)
        }
        PreferencesChange::OpenConfigFolder => {
            let directory = session
                .store
                .path()
                .parent()
                .ok_or_else(|| unsupported("config-folder"))?
                .to_path_buf();
            open_directory(session, &directory)?;
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::preferences::{apply_change, model::preferences_model};
    use crate::wiring::session_helpers::session_with_config;
    use crate::wiring::tray::tray_model;

    #[test]
    fn a_pasted_key_without_a_licence_file_is_refused_and_changes_nothing() {
        let (_dir, mut session) = session_with_config("");
        let before = session.license_access().clone();
        let error = apply_change(
            &mut session,
            PreferencesChange::ActivateLicense("not a key".into()),
        )
        .unwrap_err();
        assert_eq!(
            error.message_id(),
            tessera_i18n::ids::ERROR_COMMAND_UNAVAILABLE
        );
        assert_eq!(session.license_access(), &before);
        assert_eq!(
            preferences_model(&session).features,
            session.extensions.license.granted(session.license_access())
        );
    }

    #[test]
    fn removing_without_a_licence_file_is_refused_and_changes_nothing() {
        let (_dir, mut session) = session_with_config("");
        let before = session.license_access().clone();
        apply_change(&mut session, PreferencesChange::RemoveLicense).unwrap_err();
        assert_eq!(session.license_access(), &before);
    }

    #[test]
    fn the_tray_lists_custom_layouts_as_the_session_may_use_them() {
        let (_dir, session) = session_with_config("");
        assert!(tray_model(&session).custom_layouts.is_empty());
    }
}
