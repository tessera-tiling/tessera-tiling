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
    SetFocusFollowsMouse(bool),
    SetMouseSwapsWindows(bool),
    SetMouseResizesWindows(bool),
    SetSmartWindowMargins(bool),
    SetWindowMinimumWidth(u32),
    SetWindowMinimumHeight(u32),
    SetWindowMaxCount(u32),
    SetNewWindowsToMain(bool),
    SetFollowSpaceThrownWindows(bool),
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
    /// What an MCP agent may do (`mcp-mode`).
    SetMcpMode(tessera_settings::McpMode),
    /// Which tools an MCP agent sees (`mcp-allowed-tools`); empty means every tool the
    /// mode allows.
    SetMcpAllowedTools(Vec<String>),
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
    /// Removes the stored licence.
    RemoveLicense,
    /// Releases this computer's seat on the issuer; the licence stays stored.
    DeactivateSeat,
    /// A change of a page an extension contributes, routed to the extension that owns
    /// `section`; the core carries `change` unread. With `own_answer` the page shows the
    /// session's answer itself, so the window adds no band or toast of its own.
    Contributed {
        section: crate::preferences::navigation::SectionId,
        change: serde_json::Value,
        own_answer: bool,
    },
}

impl PreferencesChange {
    /// This change, asked while the session held `before`, as it is asked now that it holds `now`.
    /// A change can carry more settings than the one the user set: each one the session changed
    /// since takes the place of the one carried. `None` when nothing is left to ask, or when the
    /// setting can no longer be asked for without undoing another one.
    pub(crate) fn asked_over(
        &self,
        before: &super::PreferencesModel,
        now: &super::PreferencesModel,
    ) -> Option<Self> {
        let (before, now) = (&before.general, &now.general);
        let (was, is) = (before.screen_padding, now.screen_padding);
        match self {
            Self::SetPaddingSides {
                top,
                right,
                bottom,
                left,
            } => {
                let side = |asked: u32, was, is| if was == is { asked } else { is };
                let sides = Margins {
                    top: side(*top, was.top, is.top),
                    right: side(*right, was.right, is.right),
                    bottom: side(*bottom, was.bottom, is.bottom),
                    left: side(*left, was.left, is.left),
                };
                (sides != is).then_some(Self::SetPaddingSides {
                    top: sides.top,
                    right: sides.right,
                    bottom: sides.bottom,
                    left: sides.left,
                })
            }
            Self::SetPadding(_) if was != is => None,
            // A size also turns the margins on.
            Self::SetMargins(_) if before.window_margins && !now.window_margins => None,
            _ => Some(self.clone()),
        }
    }

    /// The notice for a failed write: rule switches revert rather than applying in memory.
    pub fn not_saved_toast_id(&self) -> tessera_i18n::Message {
        match self {
            Self::SetRuleEnabled { .. } => tessera_i18n::ids::UI_FEEDBACK_RULE_NOT_SAVED_TOAST,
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

    /// Whether the change writes a preference, so "Saved." would be true of it.
    ///
    /// The match has no wildcard: a new variant must say which side it is on.
    pub fn writes_preference(&self) -> bool {
        match self {
            Self::OpenCustomLayoutsFolder
            | Self::OpenConfigFolder
            | Self::TestNotification
            | Self::UndoLastAgentAction
            | Self::OpenNotificationSettings
            | Self::OpenAutostartSettings
            | Self::ResetLayouts
            | Self::Relaunch
            | Self::Quit
            | Self::ActivateLicense(_)
            | Self::RemoveLicense
            | Self::DeactivateSeat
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
            | Self::SetModifierGroup { .. }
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
            | Self::SetMcpMode(_)
            | Self::SetMcpAllowedTools(_)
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
            PreferencesChange::UndoLastAgentAction,
            PreferencesChange::OpenCustomLayoutsFolder,
            PreferencesChange::OpenConfigFolder,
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
