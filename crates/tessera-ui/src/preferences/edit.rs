// SPDX-License-Identifier: GPL-3.0-or-later
//! Turns an edit of one native control into the [`PreferencesChange`] the
//! preferences window dispatches for the same row. It holds no toolkit types,
//! so every rule is unit-tested on any host; native providers only read and
//! write their controls and call [`change_for`].

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::{McpMode, NotificationStyle};

mod assignments_text;
mod bounds;
mod control_id;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_more;

pub use super::floating_rule_fields;
use super::sections::describe_shortcuts;
use super::{
    ArrangementChoice, FieldError, NumericField, OVERFLOW_POLICY_OPTIONS, PreferencesChange,
    PreferencesModel, RuleSource, ScopeChoice, SessionTerms, layout_label, length_unit_message_on,
    overflow_policy_option_id, parse_numeric, parse_resize_step, parse_rule_list, parse_shortcut,
    scope_output_label, uniform_margins,
};
use crate::toolkit::component::{ChoiceOption, TextArg, TextRef};
use crate::view_model::pages::layouts::every_layout;
use crate::view_model::{
    SMART_GAPS_CHOICES, THEME_CHOICES, WINDOW_DECORATIONS_CHOICES, mcp_mode_message,
    notification_overlay_rows_shown, notification_style_message_id_on, smart_gaps_message_id,
    theme_message_id, window_decorations_message_id,
};
pub use assignments_text::{assignments_text, titles_text};
use assignments_text::{carry_enabled, parse_assignments, parse_titles};
pub use bounds::{number_bounds, slider_bounds, slider_error_message};
pub use control_id::{ControlId, RowBody, row_body};

/// What the user did to a control, already read from the native widget.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Edit {
    Toggle(bool),
    /// Index into [`choices`].
    Choice(usize),
    Number(u32),
    Text(String),
    /// The user acted on a node that carries no value: a button, a chip, a card, a tab.
    Press,
}

/// The notice channels in the order the radio row lists them: the overlay first.
pub(crate) const NOTIFICATION_STYLES: [NotificationStyle; 2] =
    [NotificationStyle::Hud, NotificationStyle::System];
const MCP_MODES: [McpMode; 2] = [McpMode::ReadOnly, McpMode::Control];
pub(crate) const WORKSPACE_ROW: &str = "workspaces.row.";
/// The assignment rules table, edited as one line of text (see [`assignments_text`]).
pub const ASSIGNMENTS: &str = "workspaces.assignments";
/// The rules list: a table no entry edits (the rule editor does), so it reports no edit.
pub const RULES_LIST: &str = "rules.list";
/// The window titles of the selected floating rule, edited as one line of text.
pub const TITLES: &str = "window-rules.titles";

/// The options of a choice control, in the order [`Edit::Choice`] indexes them.
/// `prefs` is read for the options the session decides (the outputs).
pub fn choices(id: &str, prefs: &PreferencesModel, localizer: &Localizer) -> Vec<String> {
    if let Some(ids) = option_ids(id, prefs) {
        return ids
            .into_iter()
            .map(|id| localizer.text(id.as_str()))
            .collect();
    }
    match ControlId::parse(id) {
        Some(ControlId::Language) => std::iter::once(localizer.text("ui-language-auto"))
            .chain(
                shipped_locales()
                    .into_iter()
                    .map(tessera_i18n::language_name),
            )
            .collect(),
        Some(ControlId::SessionScope) => ["ui-action-scope-all-outputs", "ui-action-scope-output"]
            .map(|id| localizer.text(id))
            .to_vec(),
        // Nothing connected means there is nothing to choose between.
        Some(ControlId::SessionOutput) if prefs.outputs.is_empty() => {
            vec![localizer.text("ui-no-output")]
        }
        Some(ControlId::SessionOutput) => prefs
            .outputs
            .iter()
            .map(|output| scope_output_label(localizer, output))
            .collect(),
        Some(ControlId::TilingLayout) => layout_choices(localizer),
        None if id.starts_with(WORKSPACE_ROW) => layout_choices(localizer),
        _ => Vec::new(),
    }
}

/// The catalog ids of the labels of a radio control's options, in the order [`choices`] lists
/// them; `None` for a control whose options are not catalog entries.
pub fn option_ids(id: &str, prefs: &PreferencesModel) -> Option<Vec<tessera_i18n::Message>> {
    let general = &prefs.general;
    Some(match ControlId::parse(id)? {
        ControlId::OverflowPolicy => OVERFLOW_POLICY_OPTIONS
            .iter()
            .map(|policy| overflow_policy_option_id(*policy))
            .collect(),
        ControlId::McpMode => MCP_MODES
            .iter()
            .map(|mode| mcp_mode_message(*mode))
            .collect(),
        ControlId::McpToolsScope => vec![
            tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_ALL,
            tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_CHOSEN,
        ],
        ControlId::Look => WINDOW_DECORATIONS_CHOICES
            .iter()
            .map(|decorations| window_decorations_message_id(*decorations))
            .collect(),
        ControlId::SmartGaps => SMART_GAPS_CHOICES
            .iter()
            .map(|mode| smart_gaps_message_id(*mode))
            .collect(),
        ControlId::Theme => THEME_CHOICES
            .iter()
            .map(|theme| theme_message_id(*theme))
            .collect(),
        ControlId::UiStyle => general
            .ui_styles
            .iter()
            .map(|choice| choice.label_id)
            .collect(),
        ControlId::NotificationStyle => NOTIFICATION_STYLES
            .iter()
            .map(|style| {
                notification_style_message_id_on(*style, general.terms, general.notice_style_label)
            })
            .collect(),
        ControlId::RuleBlacklist => vec![
            tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED,
            tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED,
        ],
        _ => return None,
    })
}

/// The options of a plain choice control as nodes, with the one chosen: the same list as
/// [`choices`], in the order [`Edit::Choice`] indexes it. `None` for a control that is not one
/// of these (a radio, a scope, an output, which declare their own options).
pub fn choice_options(
    id: &str,
    prefs: &PreferencesModel,
) -> Option<(Vec<ChoiceOption>, Option<usize>)> {
    let general = &prefs.general;
    let option = |key: &str, text: TextRef| ChoiceOption {
        key: key.to_owned(),
        text,
        accessible_name: None,
    };
    match ControlId::parse(id) {
        Some(ControlId::Language) => {
            let locales = shipped_locales();
            let chosen = general
                .language
                .and_then(|tag| locales.iter().position(|locale| *locale == tag))
                .map_or(0, |at| at + 1);
            let auto = option("auto", TextRef::new(tessera_i18n::ids::UI_LANGUAGE_AUTO));
            let named = locales.iter().map(|locale| {
                option(
                    locale,
                    TextRef::verbatim(tessera_i18n::language_name(locale)),
                )
            });
            Some((std::iter::once(auto).chain(named).collect(), Some(chosen)))
        }
        Some(ControlId::Theme) => Some((
            THEME_CHOICES
                .iter()
                .map(|theme| {
                    let id = theme_message_id(*theme);
                    option(id.as_str(), TextRef::new(id))
                })
                .collect(),
            THEME_CHOICES
                .iter()
                .position(|theme| *theme == general.theme),
        )),
        Some(ControlId::UiStyle) => {
            let label = general.ui_style_label_id();
            let styles = &general.ui_styles;
            Some((
                styles
                    .iter()
                    .map(|choice| option(choice.label_id.as_str(), TextRef::new(choice.label_id)))
                    .collect(),
                styles.iter().position(|choice| choice.label_id == label),
            ))
        }
        Some(ControlId::OverflowPolicy) => Some((
            OVERFLOW_POLICY_OPTIONS
                .iter()
                .map(|policy| {
                    let id = overflow_policy_option_id(*policy);
                    option(id.as_str(), TextRef::new(id))
                })
                .collect(),
            OVERFLOW_POLICY_OPTIONS
                .iter()
                .position(|policy| *policy == general.overflow_policy),
        )),
        Some(ControlId::TilingLayout) => Some(every_layout(prefs.selected_layout)),
        None => id
            .strip_prefix(WORKSPACE_ROW)
            .and_then(|workspace| workspace.parse().ok())
            .and_then(|workspace: u32| {
                prefs
                    .workspace_layout_rows
                    .iter()
                    .find(|row| row.workspace == workspace)
            })
            .map(|row| every_layout(row.layout)),
        _ => None,
    }
}

fn layout_choices(localizer: &Localizer) -> Vec<String> {
    LayoutId::ALL
        .iter()
        .map(|layout| layout_label(*layout, localizer))
        .collect()
}

/// Whether an accepted edit of the row `anchor` changes which rows its page has or what they
/// say: the notification channel (the overlay options), the MCP switch (the scope of the
/// tools) and the MCP mode (the status banner and the tool count name it). A provider that
/// keeps the rows it built builds the page again.
pub fn rebuilds_page(anchor: Option<&str>) -> bool {
    matches!(
        anchor.and_then(ControlId::parse),
        Some(ControlId::NotificationStyle | ControlId::McpEnabled | ControlId::McpMode)
    )
}

/// The catalog id of the note under the margin size while the margins are off.
pub const MARGIN_STORED_ID: tessera_i18n::Message = tessera_i18n::ids::UI_HINT_WINDOW_MARGIN_STORED;

/// The note under the margin size: the catalog id with the size it keeps and the unit the
/// session names. `None` while the margins are on, which applies the size.
#[must_use]
pub fn margin_stored_note(editable: bool, size: u32, terms: SessionTerms) -> Option<TextRef> {
    if editable {
        return None;
    }
    Some(
        TextRef::new(MARGIN_STORED_ID)
            .arg("px", TextArg::Count(i64::from(size)))
            .arg(
                "unit",
                TextArg::Text(TextRef::new(length_unit_message_on(terms))),
            ),
    )
}

/// "Kept at N px": what the margin size keeps while the margins are off, in the unit of the
/// lengths the session `terms` name.
#[must_use]
pub fn margin_stored_text(localizer: &Localizer, size: u32, terms: SessionTerms) -> String {
    margin_stored_note(false, size, terms).map_or_else(String::new, |note| note.resolve(localizer))
}

/// Whether the row of `id` is on the Application page: the notice options apply to the
/// overlay channel only, so they are gone with it. The one rule the page and the search
/// index ask.
#[must_use]
pub fn overlay_row_shown(id: &str, model: &PreferencesModel) -> bool {
    let overlay = matches!(
        ControlId::parse(id),
        Some(
            ControlId::HudDuration
                | ControlId::LayoutHud
                | ControlId::LayoutHudSpace
                | ControlId::WindowCountHud
        )
    );
    !overlay || notification_overlay_rows_shown(model.general.notification_style)
}

/// Whether the screen edges start on one distance per side: the saved values differ, so the
/// page opens on the fields that hold them ([`sides_row_shown`] reads the state).
#[must_use]
pub fn sides_start_on(model: &PreferencesModel) -> bool {
    super::uniform_padding(model.general.screen_padding).is_none()
}

/// Whether the row of `id` is on the Spacing page while the margins edit one distance per
/// side (`sides`) or one distance for the four: the one distance and the four fields swap.
/// The one rule the page and the search index ask.
#[must_use]
pub fn sides_row_shown(id: &str, sides: bool) -> bool {
    match ControlId::parse(id) {
        Some(
            ControlId::PaddingTop
            | ControlId::PaddingRight
            | ControlId::PaddingBottom
            | ControlId::PaddingLeft,
        ) => sides,
        Some(ControlId::TilingPadding) => !sides,
        _ => true,
    }
}

/// The change that sets the follow switch `control` (the view follows a moved window to
/// another area) to `on`; `None` for any other control.
pub fn follow_change(control: ControlId, on: bool) -> Option<PreferencesChange> {
    match control {
        ControlId::FollowThrown => Some(PreferencesChange::SetFollowSpaceThrownWindows(on)),
        ControlId::ReturnMonitor => Some(PreferencesChange::SetReturnMonitor(on)),
        ControlId::WorkspaceAutoBackAndForth => {
            Some(PreferencesChange::SetWorkspaceAutoBackAndForth(on))
        }
        _ => None,
    }
}

/// The change `edit` of control `id` requests, or the rejection of the
/// input. `None` when `id` is not editable or `edit` is not the
/// input kind of that control (the read-only table rows land here).
pub fn change_for(
    id: &str,
    edit: Edit,
    prefs: &PreferencesModel,
    localizer: &Localizer,
) -> Option<Result<PreferencesChange, FieldError>> {
    use ControlId as K;
    use PreferencesChange as C;
    let floating = &prefs.floating;
    let small_window = (
        floating.float_small_windows,
        floating.small_window_threshold,
    );
    Some(match (ControlId::parse(id), edit) {
        (Some(K::Language), Edit::Choice(index)) => {
            let tag = match index.checked_sub(1) {
                None => None,
                Some(n) => Some(shipped_locales().get(n).copied()?),
            };
            Ok(C::SetLanguage(tag))
        }
        (Some(K::SessionScope), Edit::Choice(index)) => match index {
            0 => Ok(C::SelectScope(ScopeChoice::AllOutputs)),
            // "One output" keeps the output already chosen; without a discovered
            // output it is not a selectable state.
            1 => match (&prefs.scope, prefs.outputs.first()) {
                (ScopeChoice::Output(name), _) | (_, Some(name)) => {
                    Ok(C::SelectScope(ScopeChoice::Output(name.clone())))
                }
                (_, None) => Err(FieldError::new(tessera_i18n::ids::UI_NO_OUTPUT)),
            },
            _ => return None,
        },
        (Some(K::SessionOutput), Edit::Choice(index)) => Ok(C::SelectScope(ScopeChoice::Output(
            prefs.outputs.get(index)?.clone(),
        ))),
        (Some(K::Arrangement), Edit::Toggle(independent)) => {
            Ok(C::SetArrangement(if independent {
                ArrangementChoice::IndependentPerOutput
            } else {
                ArrangementChoice::Shared
            }))
        }
        (Some(K::MinWidth), Edit::Number(width)) => Ok(C::SetWindowMinimumWidth(width)),
        (Some(K::MinHeight), Edit::Number(height)) => Ok(C::SetWindowMinimumHeight(height)),
        (Some(K::MaxCount), Edit::Number(count)) => Ok(C::SetWindowMaxCount(count)),
        (Some(K::OverflowPolicy), Edit::Choice(index)) => {
            Ok(C::SetOverflowPolicy(*OVERFLOW_POLICY_OPTIONS.get(index)?))
        }
        (Some(K::McpMode), Edit::Choice(index)) => Ok(C::SetMcpMode(*MCP_MODES.get(index)?)),
        (Some(K::McpToolsScope), Edit::Choice(0)) => Ok(C::SetMcpAllowedTools(Vec::new())),
        // "Only mine" from "every tool" starts from what the mode offers; it keeps a list
        // already chosen. A list with no tool never exists.
        (Some(K::McpToolsScope), Edit::Choice(1)) => {
            let general = &prefs.general;
            let list: Vec<String> = match &general.mcp_allowed_tools {
                crate::preferences::McpToolSelection::All => general
                    .mcp_tools_offered()
                    .into_iter()
                    .map(|tool| tool.name.clone())
                    .collect(),
                crate::preferences::McpToolSelection::Selected(list) => list.clone(),
            };
            if list.is_empty() {
                Err(FieldError::new(
                    tessera_i18n::ids::ERROR_UI_PREFERENCES_MCP_TOOLS_EMPTY,
                ))
            } else {
                Ok(C::SetMcpAllowedTools(list))
            }
        }
        (Some(K::RestoreLayouts), Edit::Toggle(on)) => Ok(C::SetRestoreLayoutsOnLaunch(on)),
        (Some(K::FocusFollowsMouse), Edit::Toggle(on)) => Ok(C::SetFocusFollowsMouse(on)),
        (Some(K::PointerWarp), Edit::Toggle(on)) => Ok(C::SetMouseFollowsFocus(on)),
        (Some(K::TilingLayout), Edit::Choice(index)) => {
            Ok(C::SelectLayout(*LayoutId::ALL.get(index)?))
        }
        (Some(K::TilingGap), Edit::Number(size)) => Ok(C::SetMargins(uniform_margins(
            prefs.general.window_margins,
            size,
        ))),
        (Some(K::MainPaneRatio), Edit::Number(percent)) => Ok(C::SetMainPaneRatio(percent)),
        (Some(K::MainPaneCount), Edit::Number(count)) => Ok(C::SetMainPaneCount(count)),
        (Some(K::OuterMargins), Edit::Toggle(on)) => Ok(C::SetWindowMargins(on)),
        (
            Some(side @ (K::PaddingTop | K::PaddingRight | K::PaddingBottom | K::PaddingLeft)),
            Edit::Number(value),
        ) => {
            let mut sides = prefs.general.screen_padding;
            match side {
                K::PaddingTop => sides.top = value,
                K::PaddingRight => sides.right = value,
                K::PaddingBottom => sides.bottom = value,
                _ => sides.left = value,
            }
            Ok(C::SetPaddingSides {
                top: sides.top,
                right: sides.right,
                bottom: sides.bottom,
                left: sides.left,
            })
        }
        (Some(K::HudDuration), Edit::Number(ms)) => Ok(C::SetHudDuration(ms)),
        (Some(K::LayoutSuggestions), Edit::Toggle(on)) => Ok(C::SetLayoutSuggestions(on)),
        (Some(K::CenteredMaxWidth), Edit::Number(percent)) => Ok(C::SetCenteredMaxWidth(percent)),
        (Some(K::AdaptiveMinColumn), Edit::Number(mm)) => Ok(C::SetAdaptiveColumnMinWidth(mm)),
        (Some(K::TilingPadding), Edit::Text(text)) => {
            parse_numeric(NumericField::Padding, &text).map(C::SetPadding)
        }
        (Some(K::TilingPadding), Edit::Number(distance)) => Ok(C::SetPadding(distance)),
        (Some(K::Look), Edit::Choice(index)) => Ok(C::SetWindowDecorations(
            *WINDOW_DECORATIONS_CHOICES.get(index)?,
        )),
        (Some(K::SmartGaps), Edit::Choice(index)) => {
            Ok(C::SetSmartGaps(*SMART_GAPS_CHOICES.get(index)?))
        }
        (Some(K::Theme), Edit::Choice(index)) => Ok(C::SetTheme(*THEME_CHOICES.get(index)?)),
        (Some(K::AccentFollow), Edit::Toggle(on)) => Ok(C::SetAccentFollow(on)),
        (Some(K::AccentColor), Edit::Text(text)) => Ok(C::SetAccentColor(crate::accent::to_hex(
            crate::accent::parse_hex_rgb(&text)?,
        ))),
        (Some(K::UiStyle), Edit::Choice(index)) => Ok(C::SetUiStyle(
            prefs.general.ui_styles.get(index)?.style.clone(),
        )),
        (Some(K::NotifyNewVersion), Edit::Toggle(on)) => Ok(C::SetNotifyNewVersion(on)),
        (Some(K::NotificationStyle), Edit::Choice(index)) => {
            Ok(C::SetNotificationStyle(*NOTIFICATION_STYLES.get(index)?))
        }
        (Some(K::LayoutHud), Edit::Toggle(on)) => Ok(C::SetEnablesLayoutHud(on)),
        (Some(K::WindowCountHud), Edit::Toggle(on)) => Ok(C::SetEnablesWindowCountHud(on)),
        (Some(K::DebugShowInfo), Edit::Toggle(on)) => Ok(C::SetDebugLayoutInfo(on)),
        (Some(K::SmartMargins), Edit::Toggle(on)) => Ok(C::SetSmartWindowMargins(on)),
        (Some(K::NewWindowsToMain), Edit::Toggle(on)) => Ok(C::SetNewWindowsToMain(on)),
        (Some(K::DisablePadding), Edit::Toggle(on)) => Ok(C::SetDisablePaddingOnBuiltinDisplay(on)),
        // The catalog label describes the visible setting; the stored key is its inverse.
        (Some(K::ShowTrayIcon), Edit::Toggle(on)) => Ok(C::SetHideMenuBarIcon(!on)),
        (Some(K::Autostart), Edit::Toggle(on)) => Ok(C::SetAutostart(on)),
        (Some(K::IgnoreMenuBar), Edit::Toggle(on)) => Ok(C::SetIgnoreMenuBar(on)),
        (Some(K::LayoutHudSpace), Edit::Toggle(on)) => Ok(C::SetEnablesLayoutHudOnSpaceChange(on)),
        (Some(K::OverflowHudWarning), Edit::Toggle(on)) => Ok(C::SetOverflowHudWarning(on)),
        (Some(K::Tiling), Edit::Toggle(on)) => Ok(C::SetTilingEnabled(on)),
        (Some(K::McpEnabled), Edit::Toggle(on)) => Ok(C::SetMcpEnabled(on)),
        (Some(K::MouseSwapsWindows), Edit::Toggle(on)) => Ok(C::SetMouseSwapsWindows(on)),
        (Some(K::MouseResizesWindows), Edit::Toggle(on)) => Ok(C::SetMouseResizesWindows(on)),
        (Some(K::ResizeInterval), Edit::Number(percent)) => {
            Ok(C::SetWindowResizeStep(f64::from(percent)))
        }
        (Some(K::ResizeInterval), Edit::Text(text)) => parse_resize_step(&text)
            .map(C::SetWindowResizeStep)
            .ok_or(FieldError::new(
                tessera_i18n::ids::ERROR_UI_WINDOW_RESIZE_INTERVAL,
            )),
        (Some(K::PerWorkspaceLayouts), Edit::Toggle(on)) => Ok(C::SetPerWorkspaceLayouts(on)),
        (
            Some(follow @ (K::ReturnMonitor | K::FollowThrown | K::WorkspaceAutoBackAndForth)),
            Edit::Toggle(on),
        ) => Ok(follow_change(follow, on)?),
        (None, Edit::Choice(index)) if id.starts_with(WORKSPACE_ROW) => {
            let workspace = id[WORKSPACE_ROW.len()..].parse().ok()?;
            Ok(C::SetWorkspaceLayout {
                workspace,
                layout: *LayoutId::ALL.get(index)?,
            })
        }
        (None, Edit::Toggle(on)) if RuleSource::from_enabled_control_id(id).is_some() => {
            // A change that does not alter the rule reports nothing.
            return prefs
                .clone()
                .set_rule_enabled(RuleSource::from_enabled_control_id(id)?, on)
                .map(Ok);
        }
        (Some(K::RuleApplications), Edit::Text(text)) => parse_rule_list(&text).map(|list| {
            let mut fields = floating_rule_fields(floating, small_window);
            fields.float_rules = list.join(", ");
            C::SetRules(fields)
        }),
        (None, Edit::Text(text)) if id == ASSIGNMENTS => {
            parse_assignments(&text).map(|mut rows| {
                carry_enabled(&prefs.workspace_assignment_rows, &mut rows);
                C::SetWorkspaceAssignments(rows)
            })
        }
        (None, Edit::Text(text)) if id == TITLES => {
            // Without a selected rule there is nothing to attach the titles to.
            let index = floating.selected_app_index?;
            floating
                .clone()
                .set_rule_titles(index, parse_titles(&text))
                .ok_or(FieldError::new(
                    tessera_i18n::ids::ERROR_UI_WINDOW_RULE_INVALID,
                ))
        }
        // The blacklist mode leaves unlisted windows tiled and floats exceptions.
        (Some(K::RuleBlacklist), Edit::Choice(index)) if index < 2 => {
            Ok(C::SetFloatingIsBlacklist(index == 0))
        }
        (Some(K::RuleSmallWindows), Edit::Toggle(on)) => Ok(C::SetRules(floating_rule_fields(
            floating,
            (on, small_window.1),
        ))),
        (Some(K::RuleSmallThreshold), Edit::Text(text)) => {
            parse_numeric(NumericField::SmallWindowThreshold, &text)
                .map(|size| C::SetRules(floating_rule_fields(floating, (small_window.0, size))))
        }
        (None, Edit::Text(text)) if id.starts_with("shortcuts.") => {
            let action = describe_shortcuts(localizer)
                .into_iter()
                .find(|row| row.key == id)?
                .action;
            // An empty field disables the command (`ui-shortcuts-hint`).
            let accelerator = if text.trim().is_empty() {
                Ok(String::new())
            } else {
                parse_shortcut(&text, prefs.shortcuts.primary)
            };
            accelerator.map(|accelerator| C::SetShortcut {
                shortcut: action,
                accelerator,
            })
        }
        _ => return None,
    })
}

/// The button id and the change of an action control (`ControlKind::Action`),
/// or `None` for a control that is not one.
pub fn action_of(id: &str) -> Option<(tessera_i18n::Message, PreferencesChange)> {
    match ControlId::parse(id)? {
        ControlId::CheckNewVersion => Some((
            tessera_i18n::ids::UI_BUTTON_CHECK_NEW_VERSION,
            PreferencesChange::CheckNewVersion,
        )),
        ControlId::TestNotification => Some((
            tessera_i18n::ids::UI_BUTTON_TEST_NOTIFICATION,
            PreferencesChange::TestNotification,
        )),
        ControlId::OpenNotificationSettings => Some((
            tessera_i18n::ids::UI_BUTTON_OPEN_NOTIFICATION_SETTINGS,
            PreferencesChange::OpenNotificationSettings,
        )),
        ControlId::OpenAutostartSettings => Some((
            tessera_i18n::ids::UI_BUTTON_OPEN_AUTOSTART_SETTINGS,
            PreferencesChange::OpenAutostartSettings,
        )),
        ControlId::UiStyleRelaunch => Some((
            tessera_i18n::ids::UI_BUTTON_RELAUNCH_NOW,
            PreferencesChange::Relaunch,
        )),
        _ => None,
    }
}
