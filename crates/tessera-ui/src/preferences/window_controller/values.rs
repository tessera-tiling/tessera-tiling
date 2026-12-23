// SPDX-License-Identifier: GPL-3.0-or-later
//! A setting identifies the part of a snapshot a change owns. Keep the read
//! and the write together so a new control cannot silently escape history.
use super::ControlId as K;
use crate::preferences::{
    self as p, PreferencesChange as C, PreferencesModel as Model, RuleSource,
};
use tessera_settings::shortcuts::Bindings;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Setting {
    Control(K),
    Output(u32, K),
    Cycle,
    Launch,
    Area(u32, Option<String>),
    Floating(tessera_settings::FloatingBundle),
    Assignment(p::WorkspaceAssignmentRow),
    Keys(Option<String>),
}

macro_rules! controls {
 ($m:ident; $($id:ident => $change:ident($read:expr)),+ $(,)?) => {
        pub(super) fn control_value(key: K, $m: &Model) -> Option<C> {
            if $m.overridden.iter().any(|id| id == key.id()) {
                return None;
            }
            Some(match key {
                K::TilingGap => C::SetMargins(p::uniform_margins(true, $m.general.window_margin_size)),
                $(K::$id => C::$change($read),)+
                K::TilingPadding => {
                    let p::Margins {
                        top,
                        right,
                        bottom,
                        left,
                    } = $m.general.screen_padding;
                    C::SetPaddingSides {
                        top,
                        right,
                        bottom,
                        left,
                    }
                }
                K::PaddingTop
                | K::PaddingLeft
                | K::PaddingBottom
                | K::PaddingRight
                | K::RuleSmallWindows
                | K::UiStyleRelaunch
                | K::TestNotification
                | K::CheckNewVersion
                | K::OpenNotificationSettings
                | K::OpenAutostartSettings => return None,
                K::Autostart => C::SetAutostart($m.application.autostart.is_enabled()),
            })
        }
        pub(super) fn settings_of(change: &C, m: &Model) -> Vec<Setting> {
            use Setting::*;
            match change {
                C::SetAutostart(_) => vec![Control(K::Autostart)],
                C::SetMargins(_) => vec![Control(K::TilingGap), Control(K::OuterMargins)],
                C::SetPadding(_) | C::SetPaddingSides { .. } => vec![Control(K::TilingPadding)],
                C::OnOutput { output, change } => settings_of(change, m)
                    .into_iter()
                    .map(|s| match s {
                        Control(id) => Output(*output, id),
                        s => s,
                    })
                    .collect(),
                C::SetRuleEnabled { source, .. } => match *source {
                    RuleSource::Floating { index } => {
                        m.floating.applications.get(index).cloned().map(|mut x| {
                            x.enabled = false;
                            Floating(x)
                        })
                    }
                    RuleSource::Assignment { index } => m
                        .workspace_assignment_rows
                        .get(index)
                        .cloned()
                        .map(|mut x| {
                            x.enabled = false;
                            Assignment(x)
                        }),
                }
                .into_iter()
                .collect(),
                C::SetWorkspaceLayout { workspace, .. } => {
                    let mut keys = vec![Area(*workspace, None)];
                    if m.arrangement == p::ArrangementChoice::IndependentPerOutput {
                        keys.extend(
                            m.workspace_output_layouts
                                .iter()
                                .filter(|(w, _, _)| w == workspace)
                                .map(|(_, o, _)| Area(*workspace, Some(o.clone()))),
                        );
                    }
                    keys
                }
                C::SetWorkspaceOutputLayout {
                    workspace, output, ..
                } => vec![
                    Area(*workspace, Some(output.clone())),
                    Control(K::Arrangement),
                ],
                C::SetLayoutCycle(_) => vec![Cycle],
                C::SetWindowSessionsLaunch(_) => vec![Launch],
                C::SetShortcut { shortcut, .. } => vec![Keys(Some(shortcut.action_id().to_owned()))],
                C::SetCommandShortcut { command, .. } => vec![Keys(Some(command.clone()))],
                C::SetModifierGroup { group, .. } => vec![Keys(Some(format!("mod{group}")))],
                C::SetBindings(_) => vec![Keys(None)],
                C::CycleLayout { .. } => vec![Control(K::TilingLayout)],
                $(C::$change(_) => vec![Control(K::$id)],)+
                C::OpenPreferences
                | C::SelectScope(_)
                | C::FocusMain
                | C::SwapFocused
                | C::AddRule { .. }
                | C::ReplaceRule { .. }
                | C::ApplyRuleToOpenWindows { .. }
                | C::RemoveFloatingRule { .. }
                | C::SetFloatingRuleTitles { .. }
                | C::RestoreFloatingRule { .. }
                | C::SetWorkspaceAssignments(_)
                | C::RemoveWorkspaceAssignment { .. }
                | C::MoveWorkspaceAssignment { .. }
                | C::RestoreWorkspaceAssignment { .. }
                | C::OpenCustomLayoutsFolder
                | C::OpenConfigFolder
                | C::OpenConfigFile
                | C::RetryConfiguration
                | C::OpenLogFolder
                | C::SaveNow
                | C::ReevaluateWindows
                | C::ReloadConfiguration
                | C::RegisterShortcuts
                | C::TestNotification
                | C::CheckNewVersion
                | C::UndoLastAgentAction
                | C::ShowShortcuts
                | C::OpenNotificationSettings
                | C::OpenAutostartSettings
                | C::ResetLayouts
                | C::Relaunch
                | C::Quit
                | C::ApplyLayoutSuggestion { .. }
                | C::DismissLayoutSuggestion { .. }
                | C::MoveWindowToArea { .. }
                | C::MoveWindowToMonitor { .. }
                | C::ActivateLicense(_)
                | C::RemoveLicense
                | C::DeactivateSeat
                | C::WelcomeShown
                | C::SetWelcomeStartAtLogin(_)
                | C::PressWelcome(_)
                | C::Contributed { .. } => vec![],
            }
        }
 };
}

controls! {m;
 Language => SetLanguage(m.general.language),
 Arrangement => SetArrangement(m.arrangement),
 MinWidth => SetWindowMinimumWidth(m.general.window_minimum_width),
 MinHeight => SetWindowMinimumHeight(m.general.window_minimum_height),
 MaxCount => SetWindowMaxCount(m.general.window_max_count),
 OverflowPolicy => SetOverflowPolicy(m.general.overflow_policy),
 McpMode => SetMcpMode(m.general.mcp_mode),
 McpToolsScope => SetMcpAllowedTools(match &m.general.mcp_allowed_tools { p::McpToolSelection::All=>vec![],p::McpToolSelection::Selected(v)=>v.clone() }),
 RestoreLayouts => SetRestoreLayoutsOnLaunch(m.general.restore_layouts_on_launch),
 FocusFollowsMouse => SetFocusFollowsMouse(m.mouse.focus_follows_mouse),
 PointerWarp => SetMouseFollowsFocus(m.mouse.mouse_follows_focus),
 TilingLayout => SelectLayout(m.selected_layout),
 MainPaneRatio => SetMainPaneRatio(m.main_pane_ratio_percent),
 MainPaneCount => SetMainPaneCount(m.main_pane_count),
 OuterMargins => SetWindowMargins(m.general.window_margins),
 HudDuration => SetHudDuration(m.general.hud.duration_ms),
 Look => SetWindowDecorations(m.general.window_decorations),
 UiStyle => SetUiStyle(m.general.ui_style.clone()),
 NotifyNewVersion => SetNotifyNewVersion(m.general.updates.enabled),
 NotificationStyle => SetNotificationStyle(m.general.notification_style),
 LayoutHud => SetEnablesLayoutHud(m.general.hud.enables_layout_hud),
 WindowCountHud => SetEnablesWindowCountHud(m.general.hud.enables_window_count_hud),
 DebugShowInfo => SetDebugLayoutInfo(m.debug.debug_layout_info),
 SmartMargins => SetSmartWindowMargins(m.general.smart_window_margins),
 NewWindowsToMain => SetNewWindowsToMain(m.general.new_windows_to_main),
 DisablePadding => SetDisablePaddingOnBuiltinDisplay(m.general.disable_padding_on_builtin_display),
 SmartGaps => SetSmartGaps(m.general.smart_gaps),
 Theme => SetTheme(m.general.theme),
 AccentFollow => SetAccentFollow(m.general.accent_follow),
 AccentColor => SetAccentColor(m.general.accent_color.clone()),
 ShowTrayIcon => SetHideMenuBarIcon(m.general.hide_menu_bar_icon),
 IgnoreMenuBar => SetIgnoreMenuBar(m.general.ignore_menu_bar),
 LayoutHudSpace => SetEnablesLayoutHudOnSpaceChange(m.general.hud.enables_layout_hud_on_space_change),
 OverflowHudWarning => SetOverflowHudWarning(m.general.overflow_hud_warning),
 LayoutSuggestions => SetLayoutSuggestions(m.general.layout_suggestions),
 CenteredMaxWidth => SetCenteredMaxWidth(m.general.centered_max_width_percent),
 AdaptiveMinColumn => SetAdaptiveColumnMinWidth(m.general.adaptive_column_min_width_mm),
 Tiling => SetTilingEnabled(m.tiling_enabled),
 McpEnabled => SetMcpEnabled(m.general.mcp_enabled),
 MouseSwapsWindows => SetMouseSwapsWindows(m.mouse.mouse_swaps_windows),
 MouseResizesWindows => SetMouseResizesWindows(m.mouse.mouse_resizes_windows),
 ResizeInterval => SetWindowResizeStep(m.layouts.window_resize_step),
 PerWorkspaceLayouts => SetPerWorkspaceLayouts(m.per_workspace_layouts),
 FollowThrown => SetFollowSpaceThrownWindows(m.general.follow_space_thrown_windows),
 ReturnMonitor => SetReturnMonitor(m.general.return_windows_with_monitor),
 WorkspaceAutoBackAndForth => SetWorkspaceAutoBackAndForth(m.general.workspace_auto_back_and_forth),
 RuleBlacklist => SetFloatingIsBlacklist(m.floating.is_blacklist),
 RuleSmallThreshold => SetRules(p::floating_rule_fields(&m.floating,(m.floating.float_small_windows,m.floating.small_window_threshold))),
}

impl Setting {
    /// Whether the value belongs to the area in use, so another area has another one.
    pub(super) fn is_of_the_area_in_use(&self) -> bool {
        matches!(
            self,
            Self::Control(K::TilingLayout | K::MainPaneRatio | K::MainPaneCount) | Self::Output(..)
        )
    }
    pub(super) fn value_of(&self, m: &Model) -> Option<C> {
        let governed = match self {
            Self::Cycle | Self::Area(..) | Self::Output(..) => Some(K::TilingLayout.id()),
            Self::Floating(row) => Some(row.bundle_id.as_str()),
            Self::Assignment(row) => Some(row.id.as_str()),
            _ => None,
        };
        if governed.is_some_and(|key| m.overridden.iter().any(|id| id == key)) {
            return None;
        }
        Some(match self {
            Self::Control(k) => return control_value(*k, m),
            Self::Output(output, k) => {
                if m.layout_output.or(m.focused_output) != Some(*output) {
                    return None;
                }
                C::OnOutput {
                    output: *output,
                    change: Box::new(control_value(*k, m)?),
                }
            }
            Self::Cycle => C::SetLayoutCycle(m.layouts.active_cycle.clone()),
            Self::Launch => C::SetWindowSessionsLaunch(m.general.window_sessions_launch),
            Self::Keys(_) => C::SetBindings(Box::new(m.bindings.clone()?)),
            Self::Area(w, output) => {
                let layout = m
                    .workspace_layout_rows
                    .iter()
                    .find(|r| r.workspace == *w)?
                    .layout;
                if let Some(o) = output {
                    C::SetWorkspaceOutputLayout {
                        workspace: *w,
                        output: o.clone(),
                        layout: m
                            .workspace_output_layouts
                            .iter()
                            .find(|(i, name, _)| i == w && name == o)
                            .map_or(layout, |r| r.2),
                    }
                } else {
                    C::SetWorkspaceLayout {
                        workspace: *w,
                        layout,
                    }
                }
            }
            Self::Floating(key) => {
                let (index, row) = unique(&m.floating.applications, |x| {
                    let mut x = x.clone();
                    x.enabled = false;
                    &x == key
                })?;
                C::SetRuleEnabled {
                    source: RuleSource::Floating { index },
                    enabled: row.enabled,
                }
            }
            Self::Assignment(key) => {
                let (index, row) = unique(&m.workspace_assignment_rows, |x| {
                    let mut x = x.clone();
                    x.enabled = false;
                    &x == key
                })?;
                C::SetRuleEnabled {
                    source: RuleSource::Assignment { index },
                    enabled: row.enabled,
                }
            }
        })
    }
}

fn unique<T>(rows: &[T], same: impl Fn(&T) -> bool) -> Option<(usize, &T)> {
    let mut found = rows.iter().enumerate().filter(|(_, row)| same(row));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Does the session hold the value asked for? Some controls carry more than
/// their own setting, and a suggestion names the output instead of the layout.
pub(in crate::preferences) fn in_force(change: &C, before: &Model, now: &Model) -> bool {
    match change {
        C::SetPadding(size) => now.general.screen_padding == p::uniform_margins(true, *size),
        C::SetMargins(margins) => {
            now.general.window_margins == (margins.top > 0)
                && *margins == p::uniform_margins(true, now.general.window_margin_size)
        }
        C::ApplyLayoutSuggestion { output } => before.layout_suggestions.iter().any(|row| {
            &row.output == output
                && now
                    .workspace_output_layouts
                    .iter()
                    .any(|(workspace, name, layout)| {
                        *workspace == before.active_workspace
                            && name == &row.name
                            && Some(*layout) == row.layout
                    })
        }),
        // Rule edits can roll back. A matching row at the old index does not
        // establish that this edit survived.
        C::SetRuleEnabled { .. } => false,
        _ => settings_of(change, now)
            .iter()
            .any(|key| key.value_of(now).as_ref() == Some(change)),
    }
}

/// Whether two changes set the same thing, so the later one replaces the earlier one.
pub(in crate::preferences) fn same_target(one: &C, other: &C) -> bool {
    match (one, other) {
        (
            C::OnOutput { output, change },
            C::OnOutput {
                output: elsewhere,
                change: inner,
            },
        ) => output == elsewhere && same_target(change, inner),
        (C::SetRuleEnabled { source, .. }, C::SetRuleEnabled { source: other, .. }) => {
            source == other
        }
        (
            C::SetShortcut { shortcut, .. },
            C::SetShortcut {
                shortcut: other, ..
            },
        ) => shortcut == other,
        (C::SetCommandShortcut { command, .. }, C::SetCommandShortcut { command: other, .. }) => {
            command == other
        }
        (C::SetModifierGroup { group, .. }, C::SetModifierGroup { group: other, .. }) => {
            group == other
        }
        (
            C::SetWorkspaceLayout { workspace, .. },
            C::SetWorkspaceLayout {
                workspace: other, ..
            },
        ) => workspace == other,
        (
            C::SetWorkspaceOutputLayout {
                workspace, output, ..
            },
            C::SetWorkspaceOutputLayout {
                workspace: area,
                output: monitor,
                ..
            },
        ) => (workspace, output) == (area, monitor),
        (C::Contributed { .. }, C::Contributed { .. }) => one == other,
        // Each of the two sets the four sides.
        (
            C::SetPadding(_) | C::SetPaddingSides { .. },
            C::SetPadding(_) | C::SetPaddingSides { .. },
        ) => true,
        _ => std::mem::discriminant(one) == std::mem::discriminant(other),
    }
}

/// Whether what `change` sets is the same in `before` and in `now`. A change that names a rule by
/// its place fits only while the list is the same.
fn same_setting(change: &C, before: &Model, now: &Model) -> bool {
    let shortcut = |command: &str| {
        let held = |m: &Model| m.shortcuts.command_accelerators.get(command).cloned();
        held(before) == held(now)
    };
    match change {
        C::SetRules(_) => {
            let small = |m: &Model| {
                let floating = &m.floating;
                (
                    floating.float_small_windows,
                    floating.small_window_threshold,
                )
            };
            small(before) == small(now)
        }
        C::SetShortcut {
            shortcut: action, ..
        } => shortcut(action.action_id()),
        C::SetCommandShortcut { command, .. } => shortcut(command),
        C::SetModifierGroup { group, .. } => {
            let held = |m: &Model| {
                let groups = &m.shortcuts.modifier_groups;
                p::capture::group_index(*group).and_then(|index| groups.get(index).cloned())
            };
            held(before) == held(now)
        }
        C::RemoveFloatingRule { .. }
        | C::SetFloatingRuleTitles { .. }
        | C::RestoreFloatingRule { .. }
        | C::ReplaceRule { .. }
        | C::SetWorkspaceAssignments(_)
        | C::RemoveWorkspaceAssignment { .. }
        | C::MoveWorkspaceAssignment { .. }
        | C::RestoreWorkspaceAssignment { .. } => {
            before.floating.applications == now.floating.applications
                && before.workspace_assignment_rows == now.workspace_assignment_rows
        }
        // The size is the setting; asking for it turns the margins on again.
        C::SetMargins(_) => {
            let size = Setting::Control(K::TilingGap);
            size.value_of(before) == size.value_of(now)
                && (now.general.window_margins || !before.general.window_margins)
        }
        _ => settings_of(change, before)
            .iter()
            .all(|setting| setting.value_of(before) == setting.value_of(now)),
    }
}

/// `change`, asked while the session held `before`, as it is asked now that it holds `now`; `None`
/// once its setting is another one. A change can carry more than the setting the user gave: the
/// side of a padding travels with the other sides, and the small-window rule with the list of
/// rules. Each value the session changed since takes the place of the one carried.
pub(in crate::preferences) fn asked_over(change: C, before: &Model, now: &Model) -> Option<C> {
    match change {
        C::SetPaddingSides {
            top,
            right,
            bottom,
            left,
        } => {
            let (was, is) = (before.general.screen_padding, now.general.screen_padding);
            let side = |asked: u32, was: u32, is: u32| if was == is { asked } else { is };
            let sides = p::Margins {
                top: side(top, was.top, is.top),
                right: side(right, was.right, is.right),
                bottom: side(bottom, was.bottom, is.bottom),
                left: side(left, was.left, is.left),
            };
            (sides != is).then_some(C::SetPaddingSides {
                top: sides.top,
                right: sides.right,
                bottom: sides.bottom,
                left: sides.left,
            })
        }
        change if !same_setting(&change, before, now) => None,
        C::SetRules(fields) => Some(C::SetRules(p::RuleFields {
            small_window_threshold: fields.small_window_threshold,
            ..p::floating_rule_fields(&now.floating, (false, 0))
        })),
        change => Some(change),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Delta {
    pub key: Setting,
    pub before: C,
    pub after: C,
}

impl Delta {
    pub(super) fn inverse(&self, m: &Model) -> Option<C> {
        let current = self.key.value_of(m)?;
        match (&self.before, &self.after, current) {
            (C::SetBindings(old), C::SetBindings(sent), C::SetBindings(mut now)) => {
                let original = now.clone();
                revert_bindings(old, sent, &mut now);
                (now != original).then_some(C::SetBindings(now))
            }
            (
                C::SetRuleEnabled { enabled, .. },
                C::SetRuleEnabled {
                    enabled: expected, ..
                },
                C::SetRuleEnabled {
                    source,
                    enabled: now,
                },
            ) if now == *expected => Some(C::SetRuleEnabled {
                source,
                enabled: *enabled,
            }),
            (C::SetRules(old), C::SetRules(sent), C::SetRules(mut now))
                if now.small_window_threshold == sent.small_window_threshold =>
            {
                now.small_window_threshold = old.small_window_threshold;
                Some(C::SetRules(now))
            }
            (_, expected, now) if *expected == now => Some(self.before.clone()),
            _ => None,
        }
    }
}

fn revert_bindings(old: &Bindings, sent: &Bindings, now: &mut Bindings) {
    for name in old.commands.keys().chain(sent.commands.keys()) {
        if old.commands.get(name) != sent.commands.get(name)
            && now.commands.get(name) == sent.commands.get(name)
        {
            if let Some(value) = old.commands.get(name) {
                now.commands.insert(name.clone(), value.clone());
            } else {
                now.commands.remove(name);
            }
        }
    }
    if now.mod1 == sent.mod1 {
        now.mod1.clone_from(&old.mod1);
    }
    if now.mod2 == sent.mod2 {
        now.mod2.clone_from(&old.mod2);
    }
    if now.mod3 == sent.mod3 {
        now.mod3.clone_from(&old.mod3);
    }
    if now.mod4 == sent.mod4 {
        now.mod4.clone_from(&old.mod4);
    }
}

impl Model {
    /// Whether the editable part of the snapshot has an inverse for this difference.
    #[must_use]
    pub fn has_setting_inverse(&self, old: &Self) -> bool {
        K::ALL
            .iter()
            .copied()
            .map(Setting::Control)
            .chain([Setting::Cycle, Setting::Launch, Setting::Keys(None)])
            .any(|key| {
                let Some(before) = key.value_of(old) else {
                    return false;
                };
                let Some(after) = key.value_of(self) else {
                    return false;
                };
                before != after
                    && !settings_of(&before, self).is_empty()
                    && Delta { key, before, after }.inverse(self).is_some()
            })
    }
}

#[test]
fn set_bindings_only_reverts_the_edited_shortcut() {
    use tessera_settings::shortcuts::CommandBinding;
    let old = Bindings::default();
    let mut sent = old.clone();
    let names: Vec<_> = old.commands.keys().take(2).cloned().collect();
    sent.commands
        .insert(names[0].clone(), CommandBinding::Disabled);
    let mut now = sent.clone();
    now.commands
        .insert(names[1].clone(), CommandBinding::Disabled);
    revert_bindings(&old, &sent, &mut now);
    assert_eq!(now.commands[&names[0]], old.commands[&names[0]]);
    assert_eq!(now.commands[&names[1]], CommandBinding::Disabled);
}

#[test]
fn undo_steps_rule_follows_content_and_never_recreates_a_removed_rule() {
    let mut m = Model::new(&tessera_i18n::Localizer::with_locale("en"));
    let row = p::WorkspaceAssignmentRow {
        id: "Mail".into(),
        workspace: 1,
        window_titles: vec![],
        enabled: true,
    };
    m.workspace_assignment_rows = vec![row.clone()];
    let old = C::SetRuleEnabled {
        source: RuleSource::Assignment { index: 0 },
        enabled: true,
    };
    let key = settings_of(&old, &m).remove(0);
    m.workspace_assignment_rows[0].enabled = false;
    let delta = Delta {
        after: key.value_of(&m).unwrap(),
        key,
        before: old,
    };
    m.workspace_assignment_rows.insert(
        0,
        p::WorkspaceAssignmentRow {
            id: "Chat".into(),
            ..row
        },
    );
    assert_eq!(
        delta.inverse(&m),
        Some(C::SetRuleEnabled {
            source: RuleSource::Assignment { index: 1 },
            enabled: true
        })
    );
    m.workspace_assignment_rows.pop();
    assert_eq!(delta.inverse(&m), None);
}
