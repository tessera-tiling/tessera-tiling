// SPDX-License-Identifier: GPL-3.0-or-later
//! The control ids and command action names a PreferencesChange maps to.

use super::*;

/// The catalog id of the control a change belongs to.
///
/// The preferences window keys its pending drafts by this id, so every change
/// variant must map to one: a missing arm would leave a rejected edit
/// indistinguishable from a confirmed one.
pub fn preference_control_id(
    change: &PreferencesChange,
    terms: SessionTerms,
) -> tessera_i18n::Message {
    match change {
        PreferencesChange::WelcomeShown | PreferencesChange::OpenPreferences => {
            tessera_i18n::ids::UI_PREFERENCES_TITLE
        }
        PreferencesChange::OnOutput { change, .. } => preference_control_id(change, terms),
        PreferencesChange::SelectLayout(_) | PreferencesChange::SetLayoutCycle(_) => {
            tessera_i18n::ids::UI_LABEL_INITIAL_LAYOUT
        }
        PreferencesChange::CycleLayout { .. } => tessera_i18n::ids::UI_SECTION_LAYOUT,
        PreferencesChange::SelectScope(_) => tessera_i18n::ids::UI_LABEL_SCOPE,
        PreferencesChange::SetArrangement(_) => tessera_i18n::ids::UI_SECTION_ARRANGEMENT,
        PreferencesChange::SetMargins(_)
        | PreferencesChange::SetWindowMargins(_)
        | PreferencesChange::SetSmartWindowMargins(_) => tessera_i18n::ids::UI_LABEL_WINDOW_MARGINS,
        PreferencesChange::SetPadding(_) | PreferencesChange::SetPaddingSides { .. } => {
            tessera_i18n::ids::UI_LABEL_PADDING
        }
        PreferencesChange::SetHudDuration(_) => tessera_i18n::ids::UI_LABEL_HUD_DURATION,
        PreferencesChange::SetMainPaneCount(_) => tessera_i18n::ids::UI_LABEL_MAIN_PANE_COUNT,
        PreferencesChange::SetMainPaneRatio(_) => tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO,
        PreferencesChange::SetRules(_)
        | PreferencesChange::SetFloatingIsBlacklist(_)
        | PreferencesChange::RemoveFloatingRule { .. }
        | PreferencesChange::SetFloatingRuleTitles { .. }
        | PreferencesChange::RestoreFloatingRule { .. } => {
            tessera_i18n::ids::UI_LABEL_FLOATING_APPLICATIONS
        }
        PreferencesChange::AddRule { .. }
        | PreferencesChange::ReplaceRule { .. }
        | PreferencesChange::ApplyRuleToOpenWindows { .. } => {
            tessera_i18n::ids::UI_RULE_EDITOR_SAVE
        }
        PreferencesChange::SetRuleEnabled { .. } => tessera_i18n::ids::UI_RULE_ENABLED,
        PreferencesChange::SetShortcut { shortcut, .. } => shortcut.message_id(),
        PreferencesChange::SetBindings(_) | PreferencesChange::SetCommandShortcut { .. } => {
            tessera_i18n::ids::UI_TAB_SHORTCUTS
        }
        PreferencesChange::SetModifierGroup { .. } => tessera_i18n::ids::UI_SHORTCUTS_BASES_TITLE,
        PreferencesChange::ActivateLicense(_)
        | PreferencesChange::ConfirmInstallation(_)
        | PreferencesChange::StopLicenseWait => tessera_i18n::ids::UI_PREFERENCES_LICENSE_KEY_LABEL,
        PreferencesChange::RemoveLicense => tessera_i18n::ids::UI_PREFERENCES_LICENSE_REMOVE,
        PreferencesChange::DeactivateSeat => tessera_i18n::ids::UI_PREFERENCES_LICENSE_DEACTIVATE,
        PreferencesChange::Contributed { section, .. } => section.message_id(),
        PreferencesChange::OpenConfigFile => tessera_i18n::ids::UI_CONFIG_OPEN,
        PreferencesChange::RetryConfiguration => tessera_i18n::ids::UI_FEEDBACK_RETRY,
        PreferencesChange::OpenConfigFolder
        | PreferencesChange::OpenLogFolder
        | PreferencesChange::SaveNow
        | PreferencesChange::ReevaluateWindows
        | PreferencesChange::ReloadConfiguration
        | PreferencesChange::RegisterShortcuts => {
            tessera_i18n::ids::UI_PREFERENCES_OPEN_CONFIG_FOLDER
        }
        PreferencesChange::SetMouseFollowsFocus(_) => {
            tessera_i18n::ids::UI_LABEL_MOUSE_FOLLOWS_FOCUS
        }
        PreferencesChange::SetFocusFollowsMouse(_) => {
            tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE
        }
        PreferencesChange::SetMouseSwapsWindows(_) => {
            tessera_i18n::ids::UI_LABEL_MOUSE_SWAPS_WINDOWS
        }
        PreferencesChange::SetMouseResizesWindows(_) => {
            tessera_i18n::ids::UI_LABEL_MOUSE_RESIZES_WINDOWS
        }
        PreferencesChange::SetWindowMinimumWidth(_) => {
            tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_WIDTH
        }
        PreferencesChange::SetWindowMinimumHeight(_) => {
            tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_HEIGHT
        }
        PreferencesChange::SetWindowMaxCount(_) => tessera_i18n::ids::UI_LABEL_WINDOW_MAX_COUNT,
        PreferencesChange::SetNewWindowsToMain(_) => {
            tessera_i18n::ids::UI_LABEL_NEW_WINDOWS_TO_MAIN
        }
        PreferencesChange::SetReturnMonitor(_) => tessera_i18n::ids::UI_LABEL_RETURN_MONITOR,
        PreferencesChange::SetFollowSpaceThrownWindows(_) => {
            tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS
        }
        PreferencesChange::SetWorkspaceAutoBackAndForth(_) => {
            tessera_i18n::ids::UI_LABEL_WORKSPACE_AUTO_BACK_AND_FORTH
        }
        PreferencesChange::SetDisablePaddingOnBuiltinDisplay(_) => {
            tessera_i18n::ids::UI_LABEL_DISABLE_PADDING_ON_BUILTIN_DISPLAY
        }
        PreferencesChange::SetRestoreLayoutsOnLaunch(_) => {
            tessera_i18n::ids::UI_LABEL_RESTORE_LAYOUTS_ON_LAUNCH
        }
        PreferencesChange::SetPerWorkspaceLayouts(_) => {
            tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS
        }
        PreferencesChange::SetWorkspaceLayout { .. }
        | PreferencesChange::SetWorkspaceOutputLayout { .. } => {
            tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS
        }
        PreferencesChange::SetWorkspaceAssignments(_)
        | PreferencesChange::RemoveWorkspaceAssignment { .. }
        | PreferencesChange::MoveWorkspaceAssignment { .. }
        | PreferencesChange::RestoreWorkspaceAssignment { .. } => {
            tessera_i18n::ids::UI_LABEL_WORKSPACE_ASSIGNMENTS
        }
        PreferencesChange::SetHideMenuBarIcon(_) => {
            super::super::navigation::show_icon_ids_on(terms).0
        }
        PreferencesChange::SetIgnoreMenuBar(_) => tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR,
        PreferencesChange::SetWindowResizeStep(_) => {
            tessera_i18n::ids::UI_LABEL_WINDOW_RESIZE_INTERVAL
        }
        PreferencesChange::OpenCustomLayoutsFolder => {
            tessera_i18n::ids::UI_LABEL_OPEN_CUSTOM_LAYOUTS_FOLDER
        }
        PreferencesChange::CheckNewVersion => tessera_i18n::ids::UI_BUTTON_CHECK_NEW_VERSION,
        PreferencesChange::SetNotifyNewVersion(_) => tessera_i18n::ids::UI_LABEL_NOTIFY_NEW_VERSION,
        PreferencesChange::TestNotification => tessera_i18n::ids::UI_LABEL_TEST_NOTIFICATION,
        PreferencesChange::UndoLastAgentAction => {
            tessera_i18n::ids::UI_PREFERENCES_MCP_UNDO_LAST_ACTION
        }
        PreferencesChange::OpenNotificationSettings => {
            tessera_i18n::ids::UI_LABEL_OPEN_NOTIFICATION_SETTINGS
        }
        PreferencesChange::OpenAutostartSettings => {
            tessera_i18n::ids::UI_LABEL_OPEN_AUTOSTART_SETTINGS
        }
        PreferencesChange::ResetLayouts => tessera_i18n::ids::UI_TRAY_RESET_LAYOUTS,
        PreferencesChange::ShowShortcuts => tessera_i18n::ids::UI_COMMAND_SHOW_SHORTCUTS,
        PreferencesChange::Relaunch => tessera_i18n::ids::UI_TRAY_RELAUNCH,
        PreferencesChange::Quit => tessera_i18n::ids::UI_TRAY_QUIT,
        PreferencesChange::SetEnablesLayoutHud(_) => tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD,
        PreferencesChange::SetEnablesLayoutHudOnSpaceChange(_) => {
            tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD_ON_SPACE_CHANGE
        }
        PreferencesChange::SetEnablesWindowCountHud(_) => {
            tessera_i18n::ids::UI_LABEL_ENABLES_WINDOW_COUNT_HUD
        }
        PreferencesChange::SetDebugLayoutInfo(_) => tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO,
        PreferencesChange::SetNotificationStyle(_) => {
            tessera_i18n::ids::UI_LABEL_NOTIFICATION_STYLE
        }
        PreferencesChange::SetUiStyle(_) => tessera_i18n::ids::UI_LABEL_UI_STYLE,
        PreferencesChange::SetOverflowPolicy(_) => tessera_i18n::ids::UI_OVERFLOW_POLICY_LABEL,
        PreferencesChange::SetOverflowHudWarning(_) => {
            tessera_i18n::ids::UI_OVERFLOW_HUD_WARNING_LABEL
        }
        PreferencesChange::SetWindowSessionsLaunch(_) => {
            tessera_i18n::ids::UI_WINDOW_SESSIONS_LAUNCH_MISSING
        }
        PreferencesChange::SetLayoutSuggestions(_) => {
            tessera_i18n::ids::UI_LAYOUTS_SUGGESTIONS_SWITCH
        }
        PreferencesChange::SetCenteredMaxWidth(_) => {
            tessera_i18n::ids::UI_LAYOUTS_CENTERED_MAX_WIDTH
        }
        PreferencesChange::SetAdaptiveColumnMinWidth(_) => {
            tessera_i18n::ids::UI_LAYOUTS_ADAPTIVE_MIN_COLUMN
        }
        PreferencesChange::AnswerSwap { .. } => {
            tessera_i18n::Message::from_bundle("ui-swap-offer-title")
        }
        PreferencesChange::ApplyLayoutSuggestion { .. }
        | PreferencesChange::DismissLayoutSuggestion { .. } => {
            tessera_i18n::ids::UI_LAYOUTS_SUGGESTION
        }
        PreferencesChange::SetLanguage(_) => tessera_i18n::ids::UI_LABEL_LANGUAGE,
        PreferencesChange::SetWindowDecorations(_) => {
            tessera_i18n::ids::UI_LABEL_WINDOW_DECORATIONS
        }
        PreferencesChange::SetSmartGaps(_) => tessera_i18n::ids::UI_LABEL_SMART_GAPS,
        PreferencesChange::SetTheme(_) => tessera_i18n::ids::UI_LABEL_THEME,
        PreferencesChange::SetAccentFollow(_) => tessera_i18n::ids::UI_LABEL_ACCENT_FOLLOW,
        PreferencesChange::SetAccentColor(_) => tessera_i18n::ids::UI_LABEL_ACCENT_COLOR,
        PreferencesChange::SetMcpEnabled(_) => tessera_i18n::ids::UI_PREFERENCES_MCP_ENABLED,
        PreferencesChange::SetMcpPermissions { .. } => {
            tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_TITLE
        }
        PreferencesChange::SetWelcomeStartAtLogin(_) | PreferencesChange::SetAutostart(_) => {
            tessera_i18n::ids::UI_LABEL_AUTOSTART
        }
        PreferencesChange::PressWelcome(_) | PreferencesChange::SetTilingEnabled(_) => {
            tessera_i18n::ids::UI_HEADER_TILING_SWITCH
        }
        PreferencesChange::MoveWindowToArea { .. }
        | PreferencesChange::MoveWindowToMonitor { .. } => tessera_i18n::ids::UI_AREAS_MOVE,
        PreferencesChange::FocusMain | PreferencesChange::SwapFocused => {
            tessera_i18n::ids::UI_SECTION_ACTIONS
        }
    }
}

/// Whether `action` is a command the application dispatches itself.
///
/// Command actions are not registered by the preferences window; the
/// composition root exposes them through `ActionRegistry`, which owns their
/// command mapping.
pub fn is_command_action(action: &str) -> bool {
    matches!(
        action,
        tessera_core::actions::ids::TOGGLE_TILING | tessera_core::actions::ids::TOGGLE_FLOAT
    )
}

/// Named application actions for `model`, in menu order.
///
/// Command actions (see [`is_command_action`]) are excluded: they are routed
/// to `ActionRegistry` rather than to a [`PreferencesChange`].
pub fn action_names(model: &PreferencesModel) -> Vec<String> {
    let mut names: Vec<String> = LAYOUT_ENTRIES
        .iter()
        .map(|entry| entry.action.to_owned())
        .collect();

    names.extend(
        ShortcutAction::ALL
            .iter()
            .map(|action| action.action_id())
            .filter(|action| !is_command_action(action))
            .map(str::to_owned),
    );

    names.push(SCOPE_ALL_OUTPUTS.to_owned());
    names.extend((0..model.outputs.len()).map(scope_action_name));

    names.extend([ARRANGEMENT_SHARED, ARRANGEMENT_INDEPENDENT].map(str::to_owned));
    names.push(PREFERENCES.to_owned());

    names
}

pub(super) const SCOPE_ALL_OUTPUTS: &str = "scope-all-outputs";

pub(super) const SCOPE_OUTPUT_PREFIX: &str = "scope-output-";

pub(super) const ARRANGEMENT_SHARED: &str = "arrangement-shared";

pub(super) const ARRANGEMENT_INDEPENDENT: &str = "arrangement-independent";

pub(super) const PREFERENCES: &str = "preferences";

/// Action id that selects the output at `index`.
pub(super) fn scope_action_name(index: usize) -> String {
    format!("{SCOPE_OUTPUT_PREFIX}{index}")
}

/// Maps a named action or its `scope-output-N` variable form to the change it
/// requests.
pub fn action_request(action: &str, model: &PreferencesModel) -> Option<PreferencesChange> {
    if let Some(entry) = LAYOUT_ENTRIES.iter().find(|entry| entry.action == action) {
        return Some(PreferencesChange::SelectLayout(entry.id));
    }

    if let Some(index) = action.strip_prefix(SCOPE_OUTPUT_PREFIX) {
        let index: usize = index.parse().ok()?;
        // `+0` and `00` parse as 0 but are not the id the list offers.
        if scope_action_name(index) != action {
            return None;
        }
        let output = model.outputs.get(index)?;

        return Some(PreferencesChange::SelectScope(ScopeChoice::Output(
            output.clone(),
        )));
    }

    Some(match action {
        tessera_core::actions::ids::CYCLE_LAYOUT => {
            PreferencesChange::CycleLayout { forward: true }
        }
        tessera_core::actions::ids::CYCLE_LAYOUT_BACKWARD => {
            PreferencesChange::CycleLayout { forward: false }
        }
        tessera_core::actions::ids::FOCUS_MAIN => PreferencesChange::FocusMain,
        tessera_core::actions::ids::SWAP_CW => PreferencesChange::SwapFocused,
        SCOPE_ALL_OUTPUTS => PreferencesChange::SelectScope(ScopeChoice::AllOutputs),
        ARRANGEMENT_SHARED => PreferencesChange::SetArrangement(ArrangementChoice::Shared),
        ARRANGEMENT_INDEPENDENT => {
            PreferencesChange::SetArrangement(ArrangementChoice::IndependentPerOutput)
        }
        PREFERENCES => PreferencesChange::OpenPreferences,
        _ => return None,
    })
}
