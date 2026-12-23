// SPDX-License-Identifier: GPL-3.0-or-later
//! Appearance changes from the preferences window: language, decorations, notifications and
//! the HUD.

use super::*;

/// Applies a change to how Tessera looks, announces and speaks.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        // Only the choice is saved here; `apply_language` switches the
        // running language once the save is known to have worked.
        PreferencesChange::SetLanguage(choice) => {
            session.store.update_prefs(|p| {
                p.language = choice
                    .map_or_else(|| tessera_settings::LANGUAGE_AUTO.to_owned(), str::to_owned);
            })?;
            Ok(None)
        }
        // The policy follows at once: the flush hides or restores what the
        // new choice asks for.
        PreferencesChange::SetWindowDecorations(choice) => {
            session
                .store
                .update_prefs(|p| p.window_decorations = choice)?;
            session.flush_effects()?;
            Ok(None)
        }
        PreferencesChange::SetSmartGaps(mode) => {
            session.store.update_prefs(|p| p.smart_gaps = mode)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetHideMenuBarIcon(val) => {
            session.store.update_prefs(|p| p.hide_menu_bar_icon = val)?;
            Ok(None)
        }
        PreferencesChange::SetNotificationStyle(style) => {
            session
                .store
                .update_prefs(|p| p.notification_style = style)?;
            Ok(None)
        }
        // The look is read when the process starts: the choice is only saved.
        PreferencesChange::SetUiStyle(style) => {
            session.store.update_prefs(|p| p.ui_style = style)?;
            Ok(None)
        }
        // Only the choice is saved here. The preferences callback publishes the
        // resolved scheme once the save succeeds.
        PreferencesChange::SetTheme(theme) => {
            session.store.update_prefs(|p| p.theme = theme)?;
            Ok(None)
        }
        PreferencesChange::SetAccentFollow(follow) => {
            session.store.update_prefs(|p| p.accent_follow = follow)?;
            Ok(None)
        }
        PreferencesChange::SetAccentColor(color) => {
            session.store.update_prefs(|p| p.accent_color = color)?;
            Ok(None)
        }
        PreferencesChange::SetEnablesLayoutHud(val) => {
            session.store.update_prefs(|p| p.enables_layout_hud = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetEnablesLayoutHudOnSpaceChange(val) => {
            session
                .store
                .update_prefs(|p| p.enables_layout_hud_on_space_change = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetEnablesWindowCountHud(val) => {
            session
                .store
                .update_prefs(|p| p.enables_window_count_hud = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetDebugLayoutInfo(val) => {
            session.store.update_prefs(|p| p.debug_layout_info = val)?;
            Ok(None)
        }
        PreferencesChange::SetHudDuration(ms) => {
            if !(tessera_settings::HUD_DURATION_MS_MIN..=tessera_settings::HUD_DURATION_MS_MAX)
                .contains(&ms)
            {
                return Err(unsupported(tessera_settings::HUD_DURATION_KEY));
            }
            session.store.update_prefs(|p| p.hud_duration_ms = ms)?;
            Ok(None)
        }
        PreferencesChange::SetNotifyNewVersion(on) => {
            let old = session.config().preferences().unwrap_or_default();
            session.store.update_prefs(|p| p.notify_new_version = on)?;
            session.consent_changed(old.notify_new_version, on, old.notification_style);
            Ok(None)
        }
        PreferencesChange::CheckNewVersion => {
            session.check_versions(true);
            Ok(None)
        }
        // Not a preference: the announcement is the whole effect, shown through
        // the notification channel the reader chose, whatever the overlay switches say.
        PreferencesChange::TestNotification => Ok(Some(Announcement::TestNotice)),
        PreferencesChange::OpenNotificationSettings => {
            (session.host.services.open_notification_settings)().map_err(|error| {
                AppError::with_detail(crate::message_ids::COMMAND, error.to_string())
            })?;
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::session_helpers::isolated_session;

    #[test]
    fn set_smart_gaps_retiles_immediately() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "tiling-enabled: true\n").unwrap();
        let mut session = isolated_session(path);
        let output = OutputId::new(1);
        let work_area = tessera_core::geometry::Rect::new(0, 0, 1920, 1080).unwrap();
        session.state.outputs.push(tessera_core::observed::Output {
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            id: output,
            key: tessera_core::OutputKey::new("DP-1"),
            name: "DP-1".into(),
            connector: None,
            frame: Some(work_area),
            reported_work_area: Some(work_area),
            work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
            scale: Some(tessera_core::geometry::RationalScale::default()),
            rotation: None,
            primary: true,
            builtin: false,
        });
        let w1 = WindowId::new(1);
        tessera_core::apply_command(
            &mut session.state,
            tessera_core::Command::AddWindow(Box::new(tessera_core::observed::Window::new(
                w1,
                output,
                tessera_core::WorkspaceId::new(0),
            ))),
        )
        .unwrap();
        session.store.config.screen_padding_top = 20;
        session.store.config.screen_padding_right = 20;
        session.store.config.screen_padding_bottom = 20;
        session.store.config.screen_padding_left = 20;

        apply_change(
            &mut session,
            PreferencesChange::SetSmartGaps(tessera_settings::SmartGapsMode::SingleOrZoomed),
        )
        .unwrap();

        let plan = session.frames.frame_plan(&session.state);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].frame, work_area);
    }
}
