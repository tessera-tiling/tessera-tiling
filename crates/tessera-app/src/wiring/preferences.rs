// SPDX-License-Identifier: GPL-3.0-or-later
//! Preferences changes: the dispatch table and the session rollback.
//!
//! The session stays the source of truth: every change is applied through the
//! same reducer the keyboard path uses. A change that cannot be persisted is
//! reported. The session keeps it and tries the save again; only an edit of a list
//! of rules goes back.

use super::*;

mod appearance;
mod autostart;
mod behavior;
mod floating;
mod layout;
mod margins;
pub(super) mod model;
mod overrides;
mod shortcuts;
mod support;
pub(super) use layout::set_workspace_output_layout;

/// Applies one preferences change to the session.
///
/// Commands go through [`tessera_core::apply_command`]. Preferences that the
/// configuration can represent are persisted; preferences it cannot represent
/// yet are refused with a localized error instead of being dropped silently.
///
/// The one place that answers with a save that failed while the change stays in force.
pub(super) fn apply_change(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    session.store.unsaved = None;
    let answer = apply_or_roll_back(session, change);
    match (answer, session.store.unsaved.take()) {
        (Ok(_), Some(unsaved)) => Err(unsaved),
        (Err(error), Some(unsaved)) => {
            // The answer is another failure, so the notice tells this one.
            if !error.is_config_save() {
                session.report_write_failure(&unsaved);
            }
            Err(error)
        }
        (answer, None) => answer,
    }
}

/// Applies the change, and puts the session back when it is refused.
fn apply_or_roll_back(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    // Its own rollback (file and registration), not the snapshot below.
    if area_of(&change) == Area::Shortcuts {
        return shortcuts::apply(session, change);
    }
    let permissions = if let PreferencesChange::SetMcpPermissions { mode, tools } = &change {
        Some((*mode, tools.clone()))
    } else {
        None
    };
    let confirmed_config = session.store.config.clone();
    let confirmed_state = session.state.clone();
    let confirmed_effects = session.effects.clone();
    let saves_before = session.store.successful_saves();
    let effects_before = session.attempted_effects.get();
    match apply_change_inner(session, change) {
        Ok(announcement) => Ok(announcement),
        Err(error) => {
            let kept = session.store.unsaved.is_some();
            if kept && error.is_config_save() {
                return Err(error);
            }
            let saved = session.store.successful_saves() != saves_before;
            let effects_attempted = session.attempted_effects.get() != effects_before;
            if saved || kept {
                return Err(AppError::with_cause(
                    message_ids::PREFERENCES_PARTIAL,
                    error,
                ));
            }
            if effects_attempted {
                session.store.config = confirmed_config;
                return Err(AppError::with_cause(
                    message_ids::PREFERENCES_PARTIAL,
                    error,
                ));
            }
            session.store.config = confirmed_config;
            if let Some((mode, tools)) = permissions {
                behavior::retain_revocations(session, mode, &tools);
            }
            session.state = confirmed_state;
            session.effects = confirmed_effects;
            Err(error)
        }
    }
}

/// The part of the preferences window a change belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Area {
    Layout,
    Margins,
    Rules,
    Shortcuts,
    Behavior,
    Appearance,
    Autostart,
    Support,
    Contributed,
}

/// Names the area that applies `change`. Exhaustive on purpose: a new
/// `PreferencesChange` does not compile until an area claims it.
fn area_of(change: &PreferencesChange) -> Area {
    use PreferencesChange as C;
    match change {
        C::SelectLayout(_)
        | C::OnOutput { .. }
        | C::CycleLayout { .. }
        | C::SelectScope(_)
        | C::SetArrangement(_)
        | C::SetWorkspaceLayout { .. }
        | C::SetWorkspaceOutputLayout { .. }
        | C::SetWindowResizeStep(_)
        | C::SetLayoutCycle(_)
        | C::SetMainPaneCount(_)
        | C::SetMainPaneRatio(_)
        | C::SetRestoreLayoutsOnLaunch(_)
        | C::SetPerWorkspaceLayouts(_)
        | C::ResetLayouts
        | C::SetLayoutSuggestions(_)
        | C::SetCenteredMaxWidth(_)
        | C::SetAdaptiveColumnMinWidth(_)
        | C::ApplyLayoutSuggestion { .. }
        | C::DismissLayoutSuggestion { .. }
        | C::AnswerSwap { .. }
        | C::OpenCustomLayoutsFolder => Area::Layout,
        C::SetMargins(_)
        | C::SetWindowMargins(_)
        | C::SetPadding(_)
        | C::SetPaddingSides { .. }
        | C::SetSmartWindowMargins(_)
        | C::SetWindowMinimumWidth(_)
        | C::SetWindowMinimumHeight(_)
        | C::SetDisablePaddingOnBuiltinDisplay(_)
        | C::SetIgnoreMenuBar(_) => Area::Margins,
        C::SetRules(_)
        | C::AddRule { .. }
        | C::ReplaceRule { .. }
        | C::ApplyRuleToOpenWindows { .. }
        | C::RemoveFloatingRule { .. }
        | C::SetFloatingRuleTitles { .. }
        | C::RestoreFloatingRule { .. }
        | C::SetRuleEnabled { .. }
        | C::SetFloatingIsBlacklist(_)
        | C::SetWorkspaceAssignments(_)
        | C::RemoveWorkspaceAssignment { .. }
        | C::MoveWorkspaceAssignment { .. }
        | C::RestoreWorkspaceAssignment { .. } => Area::Rules,
        C::SetBindings(_)
        | C::SetShortcut { .. }
        | C::SetCommandShortcut { .. }
        | C::SetModifierGroup { .. } => Area::Shortcuts,
        C::OpenPreferences
        | C::FocusMain
        | C::SwapFocused
        | C::SetTilingEnabled(_)
        | C::ShowShortcuts
        | C::Relaunch
        | C::Quit
        | C::UndoLastAgentAction
        | C::SetMouseFollowsFocus(_)
        | C::SetFocusFollowsMouse(_)
        | C::SetMouseSwapsWindows(_)
        | C::SetMouseResizesWindows(_)
        | C::SetWindowMaxCount(_)
        | C::SetNewWindowsToMain(_)
        | C::SetFollowSpaceThrownWindows(_)
        | C::SetReturnMonitor(_)
        | C::SetWorkspaceAutoBackAndForth(_)
        | C::MoveWindowToArea { .. }
        | C::MoveWindowToMonitor { .. }
        | C::SetOverflowPolicy(_)
        | C::SetOverflowHudWarning(_)
        | C::SetWindowSessionsLaunch(_)
        | C::SetMcpEnabled(_)
        | C::SetMcpPermissions { .. } => Area::Behavior,
        C::SetLanguage(_)
        | C::SetWindowDecorations(_)
        | C::SetSmartGaps(_)
        | C::SetHideMenuBarIcon(_)
        | C::SetNotificationStyle(_)
        | C::SetUiStyle(_)
        | C::SetTheme(_)
        | C::SetAccentFollow(_)
        | C::SetAccentColor(_)
        | C::SetEnablesLayoutHud(_)
        | C::SetEnablesLayoutHudOnSpaceChange(_)
        | C::SetEnablesWindowCountHud(_)
        | C::SetDebugLayoutInfo(_)
        | C::SetHudDuration(_)
        | C::SetNotifyNewVersion(_)
        | C::CheckNewVersion
        | C::TestNotification
        | C::OpenNotificationSettings => Area::Appearance,
        C::WelcomeShown
        | C::SetWelcomeStartAtLogin(_)
        | C::PressWelcome(_)
        | C::SetAutostart(_)
        | C::OpenAutostartSettings => Area::Autostart,
        C::ActivateLicense(_)
        | C::ConfirmInstallation(_)
        | C::RemoveLicense
        | C::DeactivateSeat
        | C::StopLicenseWait
        | C::OpenConfigFolder
        | C::OpenConfigFile
        | C::RetryConfiguration
        | C::OpenLogFolder
        | C::SaveNow
        | C::ReevaluateWindows
        | C::ReloadConfiguration
        | C::RegisterShortcuts => Area::Support,
        C::Contributed { .. } => Area::Contributed,
    }
}

fn apply_change_inner(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match area_of(&change) {
        Area::Layout => layout::apply(session, change),
        Area::Margins => margins::apply(session, change),
        Area::Rules => floating::apply(session, change),
        Area::Shortcuts => shortcuts::apply(session, change),
        Area::Behavior => behavior::apply(session, change),
        Area::Appearance => appearance::apply(session, change),
        Area::Autostart => autostart::apply(session, change),
        Area::Support => support::apply(session, change),
        Area::Contributed => match change {
            PreferencesChange::Contributed {
                section, change, ..
            } => {
                let pages = std::rc::Rc::clone(&session.extensions.pages);
                pages.apply(session, section, change).map(|()| None)
            }
            _ => Err(misrouted()),
        },
    }
}

/// A change handed to an area that does not own it: refused, never applied.
fn misrouted() -> AppError {
    unsupported("preferences-change")
}

const LOG_PREFERENCES_CREATE_DIR_FAILED: &str = "log-warning-preferences-create-dir-failed";
const LOG_PREFERENCES_OPEN_FOLDER_FAILED: &str = "log-warning-preferences-open-folder-failed";

/// Opens `directory` in the desktop's default file manager.
///
/// The directory is created first: a reader who has not written a custom
/// layout yet still lands in the folder where the first one belongs.
fn open_directory(session: &App, directory: &std::path::Path) -> Result<(), AppError> {
    let localizer = &session.localizer;
    let detail = directory.display().to_string();
    let logged = crate::paths::path_for_log(directory);
    std::fs::create_dir_all(directory).map_err(|error| {
        tracing::warn!(error = %error, path = %logged, "{}", localizer.text(LOG_PREFERENCES_CREATE_DIR_FAILED));
        AppError::with_detail(message_ids::COMMAND, detail.clone())
    })?;
    session
        .host
        .services
        .opener
        .open(tessera_ui::OpenRequest {
            target: tessera_ui::OpenTarget::Folder(directory.to_path_buf()),
        })
        .map_err(|error| {
            tracing::warn!(error = %error, path = %logged, "{}", localizer.text(LOG_PREFERENCES_OPEN_FOLDER_FAILED));
            AppError::with_detail(message_ids::COMMAND, detail)
        })
}

/// Refuses a preference that has no destination yet.
pub(super) fn unsupported(field: &str) -> AppError {
    AppError::with_detail(message_ids::PREFERENCES_CHANGE, field)
}

/// Applies `command` through the reducer and reports its effects.
fn dispatch(session: &mut App, command: Command) -> Result<(), AppError> {
    session.apply(command)?;
    session.flush_effects()?;
    Ok(())
}
