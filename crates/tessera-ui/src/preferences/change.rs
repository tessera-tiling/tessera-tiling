// SPDX-License-Identifier: GPL-3.0-or-later
//! The edits a preferences window or an application action reports, and the
//! mapping from named application actions to them.

use crate::preferences::{
    ArrangementChoice, LAYOUT_ENTRIES, Margins, PreferencesModel, RuleCondition, RuleEffect,
    RuleFields, RuleSource, ScopeChoice, SessionTerms, ShortcutAction, ShortcutActionExt,
    WorkspaceAssignmentRow,
};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::overflow::OverflowPolicy;
use tessera_settings::RemovedFloatingRule;

mod actions;
mod failure;
pub use actions::*;
pub use failure::*;

/// One user edit reported by the preferences window or an application action.
///
/// Only persisted configuration changes and window-presentation requests travel
/// through this enum. Toggle commands (`toggle-tiling`, `toggle-float`) are not
/// configuration: they are dispatched as application commands through
/// `ActionRegistry`, see [`is_command_action`].
///
/// The enum is `PartialEq` but not `Eq`: [`RemovedFloatingRule`] carries a
/// preserved YAML value, which may hold a float.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PreferencesChange {
    WelcomeShown,
    SetWelcomeStartAtLogin(bool),
    PressWelcome(super::WelcomePress),
    OpenPreferences,
    SelectLayout(LayoutId),
    /// A layout or main pane `change` for the monitor `output`, the one whose values the page
    /// showed ([`PreferencesModel::layout_output`]): the focus may be elsewhere by now.
    OnOutput {
        output: u32,
        change: Box<Self>,
    },
    CycleLayout {
        forward: bool,
    },
    FocusMain,
    SwapFocused,
    SelectScope(ScopeChoice),
    SetArrangement(ArrangementChoice),
    SetMargins(Margins),
    /// The window-margins switch alone: the on/off intent, with the saved
    /// `window-margin-size` left untouched (`0` is a valid size, so the
    /// intent cannot be recovered from a [`Margins`] value).
    SetWindowMargins(bool),
    SetPadding(u32),
    /// Each screen edge on its own, in pixels (`screen-padding-top|right|bottom|left`).
    SetPaddingSides {
        top: u32,
        right: u32,
        bottom: u32,
        left: u32,
    },
    /// How long a notice stays on screen, in milliseconds (`hud-duration-ms`; bounds in the settings schema).
    SetHudDuration(u32),
    SetMainPaneCount(u32),
    SetMainPaneRatio(u32),
    SetRules(RuleFields),
    /// Adds one window rule: the application it names, what it matches, and
    /// what it does to the windows it reaches.
    ///
    /// The rule is added to the list it belongs to; the other rules keep
    /// their fields, and the rule can be removed again from the page.
    AddRule {
        app: String,
        condition: RuleCondition,
        effect: RuleEffect,
        open_in_main: bool,
        sticky: bool,
        open_fullscreen: bool,
        float_placement: Option<tessera_core::rules::FloatPlacement>,
    },
    /// Rewrites one row of the rules page: the application stays, what it
    /// matches and what it does change. `source` and `title_position` name
    /// the row as [`RulesPaneModel::title_position`] counts it.
    ///
    /// A row whose effect keeps it in the same list is rewritten where it
    /// is; a row that moves to the other list leaves its old entry (only
    /// its own title when the entry holds several) and joins the new one at
    /// the end, in one write.
    ReplaceRule {
        source: RuleSource,
        title_position: usize,
        app: String,
        condition: RuleCondition,
        effect: RuleEffect,
        open_in_main: bool,
        sticky: bool,
        open_fullscreen: bool,
        float_placement: Option<tessera_core::rules::FloatPlacement>,
    },
    /// Applies a rule that was just saved to the windows that are already
    /// open. Rules otherwise reach windows that appear after them: a window
    /// the rule sends to a workspace is moved there now, and a window the
    /// rule floats is read again by the next observation.
    ApplyRuleToOpenWindows {
        app: String,
        condition: RuleCondition,
        effect: RuleEffect,
    },
    /// Removes one floating rule by its position in the list.
    ///
    /// The change is explicit and recoverable: the removed rule keeps its
    /// titles and its preserved template so it can be restored later.
    RemoveFloatingRule {
        index: usize,
    },
    /// Replaces the window titles of one floating rule, by its position.
    ///
    /// Only the titles change: the rule keeps its position, its identity and
    /// the saved extra fields of its entry.
    SetFloatingRuleTitles {
        index: usize,
        titles: Vec<String>,
    },
    /// Restores a previously removed floating rule at its original position.
    RestoreFloatingRule {
        removed: RemovedFloatingRule,
    },
    /// Turns one rule on or off by its list and position. A disabled rule
    /// stays in the configuration (`enabled: false`) and is ignored for
    /// new windows; an enabled rule writes no field.
    SetRuleEnabled {
        source: RuleSource,
        enabled: bool,
    },
    SetShortcut {
        shortcut: ShortcutAction,
        accelerator: String,
    },
    /// Sets the accelerator of any command of `tessera_core::actions::action_ids`;
    /// an empty accelerator turns the command off.
    SetCommandShortcut {
        command: String,
        accelerator: String,
    },
    /// Sets the keys of a base combination (`group`; bounds in the settings schema): "control", "option",
    /// "shift", "command". An empty list clears the third and fourth group.
    SetModifierGroup {
        group: u8,
        modifiers: Vec<String>,
    },
    SetMouseFollowsFocus(bool),
    /// Changes the shortcut table with one save and one registration.
    SetBindings(Box<tessera_settings::shortcuts::Bindings>),
    SetFocusFollowsMouse(bool),
    SetMouseSwapsWindows(bool),
    SetMouseResizesWindows(bool),
    SetSmartWindowMargins(bool),
    SetWindowMinimumWidth(u32),
    SetWindowMinimumHeight(u32),
    SetWindowMaxCount(u32),
    SetNewWindowsToMain(bool),
    SetFollowSpaceThrownWindows(bool),
    /// Return open windows with their monitor.
    SetReturnMonitor(bool),
    SetWorkspaceAutoBackAndForth(bool),
    SetDisablePaddingOnBuiltinDisplay(bool),
    SetRestoreLayoutsOnLaunch(bool),
    SetPerWorkspaceLayouts(bool),
    SetWorkspaceLayout {
        workspace: u32,
        layout: LayoutId,
    },
    /// Saves the layout of one area on one monitor; `output` is the connector name.
    SetWorkspaceOutputLayout {
        workspace: u32,
        output: String,
        layout: LayoutId,
    },
    SetWorkspaceAssignments(Vec<WorkspaceAssignmentRow>),
    /// Removes one workspace assignment by its position in the list.
    ///
    /// Only that row goes: the other rows keep their unknown fields, which a
    /// resent list could not promise.
    RemoveWorkspaceAssignment {
        index: usize,
    },
    /// Takes the workspace rule at position `index` to position `to`, both counted
    /// in `workspace-assignments`; the other rows keep their unknown fields.
    MoveWorkspaceAssignment {
        index: usize,
        to: usize,
    },
    /// Puts a removed workspace assignment back at its original position.
    RestoreWorkspaceAssignment {
        index: usize,
        row: WorkspaceAssignmentRow,
    },
    /// Whether the tray icon is hidden (`hide-menu-bar-icon`). The visible setting
    /// presents the inverse state.
    SetHideMenuBarIcon(bool),
    SetIgnoreMenuBar(bool),
    /// Window resize interval, in percent (fractions preserved; bounds in the settings schema).
    SetWindowResizeStep(f64),
    /// Opens the folder that holds the user's custom `.js` layouts.
    OpenCustomLayoutsFolder,
    /// Opens the folder of the configuration file, where the profiles are written.
    OpenConfigFolder,
    OpenConfigFile,
    RetryConfiguration,
    OpenLogFolder,
    SaveNow,
    ReevaluateWindows,
    ReloadConfiguration,
    RegisterShortcuts,
    /// Shows one test notice through the notification channel in use.
    TestNotification,
    /// Puts the arrangement back as it was before the last change an agent made through MCP.
    UndoLastAgentAction,
    /// Opens the system's notification settings, where the user allows or
    /// refuses Tessera's notifications.
    OpenNotificationSettings,
    /// Opens the system surface where the user allows Tessera's autostart entry when
    /// the system is still waiting for it.
    OpenAutostartSettings,
    /// Puts the layouts back as the configuration file defines them and
    /// arranges every output again; the file is not rewritten.
    ResetLayouts,
    /// Requests the same controller relaunch as the tray.
    Relaunch,
    ShowShortcuts,
    /// Requests the same clean exit as the tray's "Quit Tessera".
    Quit,
    SetEnablesLayoutHud(bool),
    SetEnablesLayoutHudOnSpaceChange(bool),
    SetEnablesWindowCountHud(bool),
    SetDebugLayoutInfo(bool),
    SetFloatingIsBlacklist(bool),
    SetLayoutCycle(Vec<LayoutId>),
    SetNotificationStyle(tessera_settings::NotificationStyle),
    SetOverflowPolicy(OverflowPolicy),
    SetOverflowHudWarning(bool),
    /// Whether restoring a window session starts the applications that are not running.
    SetWindowSessionsLaunch(bool),
    /// The `layout-suggestions` preference: whether a layout is offered per output.
    SetLayoutSuggestions(bool),
    /// The share of the output width the Centered layout uses, in percent.
    SetCenteredMaxWidth(u32),
    /// The narrowest column the Adaptive columns layout makes, in millimetres.
    SetAdaptiveColumnMinWidth(u32),
    /// Applies the layout suggested for `output` and remembers the answer.
    ApplyLayoutSuggestion {
        output: String,
    },
    /// Declines the layout suggested for `output` and remembers the answer.
    DismissLayoutSuggestion {
        output: String,
    },
    /// Accept, dismiss or undo one identified swap offer.
    AnswerSwap {
        id: String,
        answer: SwapAnswer,
    },
    /// The look of the interface (`ui-style`). The choice is saved and takes effect at
    /// the next start: one provider serves a whole process.
    SetUiStyle(tessera_settings::UiStyle),
    /// The interface language: a shipped locale, or `None` for `auto`.
    ///
    /// The application saves the choice and switches the running language
    /// before it answers `Ok`; the open window is then rebuilt, so every
    /// label is read again in the new language.
    SetLanguage(
        #[serde(deserialize_with = "crate::preferences::wire::interned::option_text")]
        Option<&'static str>,
    ),
    /// Whether tiled windows keep their title bar and border.
    SetWindowDecorations(tessera_settings::WindowDecorations),
    /// When outer screen gaps collapse automatically.
    SetSmartGaps(tessera_settings::SmartGapsMode),
    /// The light or dark appearance (`theme`); `auto` follows the system.
    SetTheme(tessera_settings::ThemePreference),
    /// Whether Preferences paints the system accent (`accent-follow`).
    SetAccentFollow(bool),
    /// The user accent as `#rrggbb` (`accent-color`); used while follow is off.
    SetAccentColor(String),
    /// Whether the embedded MCP server accepts AI agents (`mcp-enabled`).
    SetMcpEnabled(bool),
    /// Whether Tessera starts when the user logs in. The application asks the
    /// platform's autostart provider, the one the tray uses, and reports the
    /// provider's failure instead of keeping the switch on.
    SetAutostart(bool),
    /// Turns the organization of windows on or off (the header switch). The
    /// application runs the enable or disable command, like the tray item.
    SetTilingEnabled(bool),
    /// Moves one window to another area (workspace), 0-based. The application
    /// runs the core's per-window move; whether the view then follows the
    /// window is the `follow-space-thrown-windows` preference. The page sends
    /// one change per window so a refusal is known per window.
    MoveWindowToArea {
        window: WindowId,
        area: u32,
    },
    /// Sends one window to a monitor (output id): the alternative when the
    /// backend cannot move a window to another area. A backend without the
    /// window move refuses it; it is never a silent success.
    MoveWindowToMonitor {
        window: WindowId,
        output: u32,
    },
    /// Verifies a pasted licence key and stores it when it is valid.
    ActivateLicense(String),
    /// The user agreed to start a new installation.
    ConfirmInstallation(String),
    /// Removes the stored licence.
    RemoveLicense,
    /// Releases this computer's seat on the issuer; the licence stays stored.
    DeactivateSeat,
    /// The window that asked for a licence change closed: no longer wait for the reader to
    /// unlock the credential store.
    StopLicenseWait,
    /// A change of a page an extension contributes, routed to the extension that owns
    /// `section`; the core carries `change` unread. With `own_answer` the page shows the
    /// session's answer itself, so the window adds no band or toast of its own.
    Contributed {
        section: crate::preferences::navigation::SectionId,
        change: serde_json::Value,
        own_answer: bool,
    },
    /// The mode and its allow-list form one policy.
    SetMcpPermissions {
        mode: tessera_settings::McpMode,
        tools: Vec<String>,
    },
    CheckNewVersion,
    SetNotifyNewVersion(bool),
}

/// Explicit answers to a swap offer or its receipt.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SwapAnswer {
    Apply,
    Dismiss,
    Undo,
}
impl PreferencesChange {
    /// The notice for a failed write: an edit of a list of rules goes back, because it names a rule
    /// by its position and the retry would do it twice. Of the permissions of the agents only the
    /// part that takes rights away stays, so the notice says nothing about it. Every other change
    /// stays in force.
    pub fn not_saved_toast_id(&self) -> tessera_i18n::Message {
        match self {
            Self::AddRule { .. }
            | Self::ReplaceRule { .. }
            | Self::RemoveFloatingRule { .. }
            | Self::SetFloatingRuleTitles { .. }
            | Self::RestoreFloatingRule { .. }
            | Self::SetRuleEnabled { .. }
            | Self::RemoveWorkspaceAssignment { .. }
            | Self::MoveWorkspaceAssignment { .. }
            | Self::RestoreWorkspaceAssignment { .. } => {
                tessera_i18n::ids::UI_FEEDBACK_RULE_NOT_SAVED_TOAST
            }
            Self::SetMcpPermissions { .. } => tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED,
            _ => tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_TOAST,
        }
    }

    /// Whether the page answers the change with a toast of its own (the removal of a rule, with
    /// its Undo, floating or workspace): the window then does not float "Saved." over it.
    pub fn has_own_toast(&self) -> bool {
        matches!(
            self,
            Self::RemoveFloatingRule { .. } | Self::RemoveWorkspaceAssignment { .. }
        )
    }

    /// Whether a save of the change announces "Saved.": it writes a preference and the page
    /// does not say so with a toast of its own (a window move writes nothing).
    #[must_use]
    pub fn announces_saved(&self) -> bool {
        self.writes_preference() && !self.has_own_toast()
    }

    /// Whether the change is the press of a button that asks for one action of the session. It
    /// belongs to no control that could show a value as not saved.
    pub const fn holds_no_value(&self) -> bool {
        matches!(
            self,
            Self::CheckNewVersion
                | Self::OpenConfigFile
                | Self::RetryConfiguration
                | Self::SaveNow
                | Self::ReevaluateWindows
                | Self::ReloadConfiguration
                | Self::RegisterShortcuts
                | Self::OpenLogFolder
                | Self::ResetLayouts
                | Self::AnswerSwap { .. }
                | Self::StopLicenseWait
        )
    }

    /// Whether the change writes a preference, so "Saved." would be true of it.
    ///
    /// The match has no wildcard: a new variant must say which side it is on.
    pub fn writes_preference(&self) -> bool {
        match self {
            Self::WelcomeShown | Self::SetWelcomeStartAtLogin(_) | Self::PressWelcome(_) | Self::OpenCustomLayoutsFolder
            | Self::OpenConfigFolder | Self::OpenConfigFile | Self::RetryConfiguration
            | Self::OpenLogFolder | Self::SaveNow | Self::ReevaluateWindows | Self::ReloadConfiguration | Self::RegisterShortcuts
            | Self::TestNotification
            | Self::UndoLastAgentAction
            | Self::AnswerSwap { .. }
            | Self::CheckNewVersion
            | Self::OpenNotificationSettings
            | Self::OpenAutostartSettings
            | Self::ResetLayouts
            | Self::ShowShortcuts | Self::Relaunch
            | Self::Quit
            | Self::ActivateLicense(_) | Self::ConfirmInstallation(_)
            | Self::RemoveLicense
            | Self::DeactivateSeat
            | Self::StopLicenseWait
            // A contributed page changes what its extension keeps, not a setting.
            | Self::Contributed { .. }
            // A move acts on a window and has its own toast (with Undo): no setting is written.
            | Self::MoveWindowToArea { .. }
            | Self::MoveWindowToMonitor { .. } => false,
            Self::OnOutput { change, .. } => change.writes_preference(),
            Self::OpenPreferences
            | Self::SelectLayout(_)
            | Self::CycleLayout { .. }
            | Self::FocusMain
            | Self::SwapFocused
            | Self::SelectScope(_)
            | Self::SetArrangement(_)
            | Self::SetMargins(_)
            | Self::SetWindowMargins(_)
            | Self::SetPadding(_)
            | Self::SetPaddingSides { .. }
            | Self::SetHudDuration(_)
            | Self::SetMainPaneCount(_)
            | Self::SetMainPaneRatio(_)
            | Self::SetRules(_)
            | Self::AddRule { .. }
            | Self::ReplaceRule { .. }
            | Self::ApplyRuleToOpenWindows { .. }
            | Self::RemoveFloatingRule { .. }
            | Self::SetFloatingRuleTitles { .. }
            | Self::RestoreFloatingRule { .. }
            | Self::SetRuleEnabled { .. }
            | Self::SetShortcut { .. }
            | Self::SetCommandShortcut { .. }
            | Self::SetBindings(_) | Self::SetModifierGroup { .. }
            | Self::SetMouseFollowsFocus(_)
            | Self::SetFocusFollowsMouse(_)
            | Self::SetMouseSwapsWindows(_)
            | Self::SetMouseResizesWindows(_)
            | Self::SetSmartWindowMargins(_)
            | Self::SetWindowMinimumWidth(_)
            | Self::SetWindowMinimumHeight(_)
            | Self::SetWindowMaxCount(_)
            | Self::SetNewWindowsToMain(_)
            | Self::SetFollowSpaceThrownWindows(_)
            | Self::SetReturnMonitor(_)
            | Self::SetWorkspaceAutoBackAndForth(_)
            | Self::SetDisablePaddingOnBuiltinDisplay(_)
            | Self::SetRestoreLayoutsOnLaunch(_)
            | Self::SetPerWorkspaceLayouts(_)
            | Self::SetWorkspaceLayout { .. }
            | Self::SetWorkspaceOutputLayout { .. }
            | Self::SetWorkspaceAssignments(_)
            | Self::RemoveWorkspaceAssignment { .. }
            | Self::MoveWorkspaceAssignment { .. }
            | Self::RestoreWorkspaceAssignment { .. }
            | Self::SetHideMenuBarIcon(_)
            | Self::SetIgnoreMenuBar(_)
            | Self::SetWindowResizeStep(_)
            | Self::SetEnablesLayoutHud(_)
            | Self::SetEnablesLayoutHudOnSpaceChange(_)
            | Self::SetEnablesWindowCountHud(_)
            | Self::SetDebugLayoutInfo(_)
            | Self::SetFloatingIsBlacklist(_)
            | Self::SetLayoutCycle(_)
            | Self::SetNotificationStyle(_)
            | Self::SetNotifyNewVersion(_)
            | Self::SetOverflowPolicy(_)
            | Self::SetOverflowHudWarning(_)
            | Self::SetWindowSessionsLaunch(_)
            | Self::SetLayoutSuggestions(_)
            | Self::SetCenteredMaxWidth(_)
            | Self::SetAdaptiveColumnMinWidth(_)
            | Self::ApplyLayoutSuggestion { .. }
            | Self::DismissLayoutSuggestion { .. }
            | Self::SetUiStyle(_)
            | Self::SetLanguage(_)
            | Self::SetWindowDecorations(_)
            | Self::SetSmartGaps(_)
            | Self::SetTheme(_)
            | Self::SetAccentFollow(_)
            | Self::SetAccentColor(_)
            | Self::SetMcpEnabled(_)
            | Self::SetMcpPermissions{..}
            | Self::SetAutostart(_)
            | Self::SetTilingEnabled(_) => true,
        }
    }

    /// The change a layout chosen on the card of `area` sends: for the monitor `monitor` (a
    /// monitor card), the layout of that monitor; else the layout of the area.
    pub fn card_layout(
        model: &PreferencesModel,
        area: u32,
        monitor: Option<&str>,
        layout: LayoutId,
    ) -> Self {
        match monitor {
            Some(output) => Self::SetWorkspaceOutputLayout {
                workspace: model.active_workspace,
                output: output.to_owned(),
                layout,
            },
            None => Self::SetWorkspaceLayout {
                workspace: area,
                layout,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The layout pop-up of a monitor card sets the layout of that monitor; of an area card,
    /// the layout of that area.
    #[test]
    fn a_card_layout_choice_sets_the_monitor_or_the_area_layout() {
        let model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        let layout = LayoutId::ALL[1];
        let change = PreferencesChange::card_layout(&model, 2, Some("DP-1"), layout);
        assert_eq!(
            change,
            PreferencesChange::SetWorkspaceOutputLayout {
                workspace: model.active_workspace,
                output: "DP-1".to_owned(),
                layout,
            }
        );
        let change = PreferencesChange::card_layout(&model, 1, None, layout);
        assert_eq!(
            change,
            PreferencesChange::SetWorkspaceLayout {
                workspace: 1,
                layout
            }
        );
    }

    /// A command that opens, resets, relaunches, quits or moves a window writes no preference;
    /// an edit of a setting does.
    #[test]
    fn every_preferences_change_declares_whether_it_writes() {
        let commands = [
            PreferencesChange::TestNotification,
            PreferencesChange::CheckNewVersion,
            PreferencesChange::UndoLastAgentAction,
            PreferencesChange::OpenCustomLayoutsFolder,
            PreferencesChange::OpenConfigFolder,
            PreferencesChange::OpenConfigFile,
            PreferencesChange::RetryConfiguration,
            PreferencesChange::OpenLogFolder,
            PreferencesChange::SaveNow,
            PreferencesChange::ReevaluateWindows,
            PreferencesChange::ReloadConfiguration,
            PreferencesChange::RegisterShortcuts,
            PreferencesChange::OpenNotificationSettings,
            PreferencesChange::OpenAutostartSettings,
            PreferencesChange::ResetLayouts,
            PreferencesChange::Relaunch,
            PreferencesChange::Quit,
            PreferencesChange::MoveWindowToArea {
                window: WindowId::new(1),
                area: 0,
            },
            PreferencesChange::MoveWindowToMonitor {
                window: WindowId::new(1),
                output: 0,
            },
        ];
        assert!(commands.iter().all(|change| !change.writes_preference()));

        let edits = [
            PreferencesChange::SetMainPaneCount(2),
            PreferencesChange::SetTilingEnabled(true),
            PreferencesChange::SetLanguage(None),
        ];
        assert!(edits.iter().all(PreferencesChange::writes_preference));
    }
}
