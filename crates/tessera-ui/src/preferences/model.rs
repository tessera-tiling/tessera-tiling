// SPDX-License-Identifier: GPL-3.0-or-later
//! The model a preferences window renders, and the value types it carries.

use crate::preferences::{
    AboutPaneModel, ApplicationPaneModel, DebugPaneModel, DebugRuntimeFacts, DecorationsSupport,
    DiagnosticRow, FloatingPaneModel, GeneralPaneModel, HeldEntry, HudOptions, LAYOUT_ENTRIES,
    LayoutsPaneModel, McpListenerState, MousePaneModel, PreferencesChange, ReplacePlan,
    RuleBehavior, RuleCondition, RuleEffect, RuleSource, RulesPaneModel, SessionTerms,
    ShortcutsPaneModel, edit, layout_display_names, navigation, scope_output_label,
};
use crate::toolkit::drawn::DrawnValues;
use std::collections::BTreeMap;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::{LanguagePreference, Settings, UndecodableSection};

/// How long a toast without an action stays on the window.
pub const TOAST_LIFETIME: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a toast with an action stays: the user needs time to reach the button.
pub const TOAST_ACTION_LIFETIME: std::time::Duration = std::time::Duration::from_secs(9);
/// Left/right/top/bottom margins in pixels.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Margins {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

/// Window-rule fields edited as text in the preferences window.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RuleFields {
    /// Window class patterns that must stay floating.
    pub float_rules: String,
    /// Window class patterns that must always be tiled.
    pub include_rules: String,
    /// Window class patterns Tessera must leave alone.
    pub exclude_rules: String,
    /// Windows below this pixel size keep floating; `None` disables the rule.
    pub small_window_threshold: Option<u32>,
}

/// Which outputs participate in tiling.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ScopeChoice {
    AllOutputs,
    Output(String),
}

/// Shared or per-output layout selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ArrangementChoice {
    Shared,
    IndependentPerOutput,
}

impl ScopeChoice {
    /// The untranslated code the copyable report prints.
    pub fn code(&self) -> String {
        match self {
            Self::AllOutputs => "all-outputs".to_owned(),
            Self::Output(name) => name.clone(),
        }
    }

    /// The localized name the window and the HUD show.
    pub fn label(&self, localizer: &Localizer) -> String {
        match self {
            Self::AllOutputs => localizer.text("ui-action-scope-all-outputs"),
            Self::Output(name) => scope_output_label(localizer, name),
        }
    }
}

impl ArrangementChoice {
    /// The untranslated code the copyable report prints.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::IndependentPerOutput => "independent-per-output",
        }
    }

    /// The catalog id of the localized name.
    pub const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::Shared => tessera_i18n::ids::UI_ACTION_ARRANGEMENT_SHARED,
            Self::IndependentPerOutput => tessera_i18n::ids::UI_ACTION_ARRANGEMENT_INDEPENDENT,
        }
    }
}

/// One of the preference panes of the preferences window.
///
/// The model's tab and the navigation's section are one enum, declared once
/// with its table in [`navigation::SECTIONS`]; this name stays for the model.
pub type PreferenceTab = navigation::SectionId;

/// Everything the preferences window renders.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PreferencesModel {
    /// The file needs a correction before settings can be changed.
    #[serde(default)]
    pub configuration_fault: Option<ConfigurationFault>,
    #[serde(default)]
    pub stopped: bool,

    pub application: ApplicationPaneModel,
    pub general: GeneralPaneModel,
    pub layouts: LayoutsPaneModel,
    pub shortcuts: ShortcutsPaneModel,
    pub floating: FloatingPaneModel,
    pub mouse: MousePaneModel,
    pub debug: DebugPaneModel,
    pub about: AboutPaneModel,
    /// Whether the reader's own layouts can be used; a model read without it offers none.
    #[serde(default)]
    pub custom_layouts: crate::extension::FeatureGate,
    /// State an extension writes and only its own pages read; the core carries it unread.
    #[serde(default)]
    pub extension: serde_json::Value,
    /// The state each contributed page reads, by section slug; only its extension writes it.
    #[serde(default)]
    pub pages: BTreeMap<String, serde_json::Value>,
    pub active_tab: PreferenceTab,
    /// The language in force when the model was built: the normalized, shipped locale of the
    /// localizer `from_config` received. It is the language the window is worded in, not the
    /// user's choice (`general.language`, where `None` means automatic).
    #[serde(deserialize_with = "crate::preferences::wire::interned::text")]
    pub locale: crate::preferences::wire::Static,

    /// Whether the session organizes windows, as the header switch shows it.
    pub tiling_enabled: bool,
    /// Whether the session may read windows but could list those of no other app: the header
    /// warns instead of presenting an empty organization as active.
    pub window_lists_unreadable: bool,
    /// The macOS Settings pane the permission texts name; injected by the composition root.
    pub permission_pane: crate::view_model::pages::permission::PermissionPane,
    pub selected_layout: LayoutId,
    /// Outputs currently connected, by the output identifier the session reports.
    pub outputs: Vec<String>,
    /// Monitors (output id, name) a window can be sent to; empty when the backend cannot
    /// move a window to another monitor.
    pub monitor_move_targets: Vec<(u32, String)>,
    /// Every monitor (output id, name) the session knows, whether or not a window can be sent
    /// to it: the cards of the areas page when areas cannot be moved between.
    pub monitors: Vec<(u32, String)>,
    /// The size of each monitor, its whole frame: output id → (width, height).
    ///
    /// The size is in the units of the desktop coordinates; a monitor the session does not
    /// know has no entry.
    pub monitor_sizes: BTreeMap<u32, (u32, u32)>,
    /// The physical connector of each monitor id, when its platform reports one.
    pub monitor_connectors: BTreeMap<u32, Option<String>>,
    /// The output the session's focus is on: the monitor of the focused window.
    pub focused_output: Option<u32>,
    /// The monitor whose layout and main pane `selected_layout`, `main_pane_count` and
    /// `main_pane_ratio_percent` are, or `None` while every monitor shares them.
    pub layout_output: Option<u32>,
    pub scope: ScopeChoice,
    pub arrangement: ArrangementChoice,
    pub main_pane_count: u32,
    /// Main pane size as a whole percentage; the bounds live with the settings
    /// schema (`parse::NumericField::MainPaneRatio`), not in this field's prose.
    pub main_pane_ratio_percent: u32,
    pub per_workspace_layouts: bool,
    pub workspace_layout_rows: Vec<WorkspaceLayoutRow>,
    /// The saved layout of an area on a monitor: (area, output identifier, layout).
    pub workspace_output_layouts: Vec<(u32, String, LayoutId)>,
    /// The 0-based workspace the session is on; the Areas and windows page opens on it.
    pub active_workspace: u32,
    pub workspace_assignment_rows: Vec<WorkspaceAssignmentRow>,
    /// One row per connected output: its shape, its width and the layout suggested for it.
    #[serde(default)]
    pub layout_suggestions: Vec<LayoutSuggestionRow>,
    /// The drawn values the window realizes its previews, diagram and card with. The
    /// composition root sets the active ones; a model built from a configuration alone starts
    /// with the approved values.
    /// Not on the wire: the design values follow the window's own design, never the controller's.
    #[serde(skip, default = "wire_drawn")]
    pub drawn: DrawnValues,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceLayoutRow {
    pub workspace: u32,
    pub name: String,
    pub layout: LayoutId,
}

/// An output as the layout suggestions see it.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutSuggestionRow {
    /// The output's storage key: what Apply and Dismiss act on.
    pub output: String,
    /// The output's display name: what the user reads.
    pub name: String,
    pub class: tessera_core::layout::OutputClass,
    /// The width in millimetres: reported by the output when `measured`, else estimated.
    pub width_mm: u32,
    pub measured: bool,
    /// The layout waiting for the user's answer; `None` when nothing is pending.
    pub layout: Option<LayoutId>,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceAssignmentRow {
    pub id: String,
    pub window_titles: Vec<String>,
    pub workspace: u32,
    /// Whether the assignment applies to new windows (absent in the file means enabled).
    pub enabled: bool,
}

impl PreferencesModel {
    /// Status to display in place of the ordinary header text.
    pub fn organization_warning(&self) -> Option<tessera_i18n::Message> {
        if self.stopped {
            Some(tessera_i18n::ids::ERROR_WINDOW_STOPPED)
        } else {
            self.configuration_fault
                .as_ref()
                .map(|_| tessera_i18n::ids::UI_CONFIG_PAUSED)
        }
    }

    /// Why the organization switch cannot be used right now.
    pub fn pause_reason(&self) -> Option<tessera_i18n::Message> {
        if self.stopped {
            Some(tessera_i18n::ids::ERROR_WINDOW_STOPPED)
        } else {
            self.configuration_fault
                .as_ref()
                .map(|_| tessera_i18n::ids::ERROR_CONFIG_PAUSED)
        }
    }

    /// A localizer for the language this model was built in.
    ///
    /// The model carries the locale tag, not the localizer, so a snapshot stays plain data;
    /// the catalogs load on the first lookup of the returned value.
    pub fn localizer(&self) -> Localizer {
        Localizer::with_locale(self.locale)
    }

    /// Whether the per-monitor switch of "Where to use" is drawn: only with several monitors
    /// to tell apart (the matrix lists them all) and a session that backs the arrangement.
    pub fn per_monitor_switch_offered(&self) -> bool {
        self.outputs.len() > 1
            && self
                .general
                .control_offered(edit::ControlId::Arrangement.id())
    }

    /// The name the 0-based `workspace` is listed by: the window manager's
    /// name for it, or the numbered fallback.
    pub fn workspace_name(&self, localizer: &tessera_i18n::Localizer, workspace: u32) -> String {
        let named = self
            .workspace_layout_rows
            .iter()
            .find(|row| row.workspace == workspace)
            .map(|row| row.name.as_str())
            .filter(|name| !name.is_empty());

        super::workspace_display_name(localizer, workspace, named)
    }

    /// Every window rule as one list: the floating rules and the workspace
    /// assignments this model holds, read as they are now.
    pub fn rules(&self) -> RulesPaneModel {
        RulesPaneModel::from_parts(&self.floating, &self.workspace_assignment_rows)
    }

    /// What the model holds once [`PreferencesChange::ReplaceRule`] is saved:
    /// the same rewrite the session makes, so a page that shows this model
    /// agrees with the configuration without reading it again.
    pub fn replace_rule(
        &mut self,
        source: RuleSource,
        title_position: usize,
        app: &str,
        condition: &RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) {
        let held = match source {
            RuleSource::Floating { index } => {
                self.floating
                    .applications
                    .get(index)
                    .map(|bundle| HeldEntry {
                        titles: bundle.window_titles.len(),
                        enabled: bundle.enabled,
                        app: bundle.bundle_id.clone(),
                        workspace: None,
                    })
            }
            RuleSource::Assignment { index } => {
                self.workspace_assignment_rows
                    .get(index)
                    .map(|row| HeldEntry {
                        titles: row.window_titles.len(),
                        enabled: row.enabled,
                        app: row.id.clone(),
                        workspace: Some(row.workspace),
                    })
            }
        };
        let Some(held) = held else {
            return;
        };
        match ReplacePlan::new(&held, source, app, condition, effect) {
            ReplacePlan::InPlace { sole, app, titles } => {
                let first = titles.first().cloned().unwrap_or_default();
                let (entry_app, entry_titles) = match source {
                    RuleSource::Floating { index } => {
                        let entry = &mut self.floating.applications[index];
                        entry.open_in_main = behavior.open_in_main;
                        entry.sticky = behavior.sticky;
                        entry.open_fullscreen = behavior.open_fullscreen;
                        entry.float_placement = behavior.float_placement;
                        (&mut entry.bundle_id, &mut entry.window_titles)
                    }
                    RuleSource::Assignment { index } => {
                        let entry = &mut self.workspace_assignment_rows[index];
                        if let RuleEffect::Workspace(workspace) = effect {
                            entry.workspace = workspace;
                        }
                        (&mut entry.id, &mut entry.window_titles)
                    }
                };
                *entry_app = app;
                if sole {
                    *entry_titles = titles;
                } else if let Some(slot) = entry_titles.get_mut(title_position) {
                    *slot = first;
                }
            }
            ReplacePlan::Move {
                sole,
                app,
                titles,
                enabled,
                effect,
            } => {
                match source {
                    RuleSource::Floating { index } => {
                        if sole {
                            self.floating.applications.remove(index);
                        } else {
                            let titles = &mut self.floating.applications[index].window_titles;
                            if title_position < titles.len() {
                                titles.remove(title_position);
                            }
                        }
                    }
                    RuleSource::Assignment { index } => {
                        if sole {
                            self.workspace_assignment_rows.remove(index);
                        } else {
                            let titles = &mut self.workspace_assignment_rows[index].window_titles;
                            if title_position < titles.len() {
                                titles.remove(title_position);
                            }
                        }
                    }
                }
                match effect {
                    RuleEffect::Float => {
                        self.floating
                            .applications
                            .push(tessera_settings::FloatingBundle {
                                bundle_id: app,
                                window_titles: titles,
                                enabled,
                                open_in_main: behavior.open_in_main,
                                sticky: behavior.sticky,
                                open_fullscreen: behavior.open_fullscreen,
                                float_placement: behavior.float_placement,
                            })
                    }
                    RuleEffect::Workspace(workspace) => {
                        self.workspace_assignment_rows.push(WorkspaceAssignmentRow {
                            id: app,
                            window_titles: titles,
                            workspace,
                            enabled,
                        })
                    }
                    RuleEffect::Both(_) => {}
                }
            }
        }
    }

    /// Turns one rule on or off and reports the change, or `None` when the
    /// rule does not exist or already is in that state.
    pub fn set_rule_enabled(
        &mut self,
        source: RuleSource,
        enabled: bool,
    ) -> Option<PreferencesChange> {
        let slot = match source {
            RuleSource::Floating { index } => {
                &mut self.floating.applications.get_mut(index)?.enabled
            }
            RuleSource::Assignment { index } => {
                &mut self.workspace_assignment_rows.get_mut(index)?.enabled
            }
        };
        if *slot == enabled {
            return None;
        }
        *slot = enabled;
        Some(PreferencesChange::SetRuleEnabled { source, enabled })
    }

    /// Words the desktop-named rows for `reported`, the Linux desktop the composition root read
    /// from the session. The notice label also falls back to the session and manager the About
    /// pane states; the reserved-area row names only a reported desktop.
    pub fn fill_desktop_copy(&mut self, reported: Option<crate::Desktop>) {
        self.general.usable_area_copy = reported.map(crate::Desktop::usable_area_copy);
        self.general.notice_style_label = reported
            .or_else(|| {
                self.about
                    .session
                    .notices_desktop(&self.about.window_manager)
            })
            .map(crate::Desktop::notice_style_label);
    }

    /// Builds the synthetic UI model used before any configuration is loaded.
    ///
    /// `new` is the placeholder the preferences window shows while no
    /// configuration is available, so it keeps the pane models' own defaults.
    /// [`PreferencesModel::from_config`] is the faithful reflection of a real
    /// configuration and therefore intentionally keeps the configuration values.
    pub fn new(localizer: &Localizer) -> Self {
        let mut model = Self::from_config(Settings::default(), localizer);
        model.general = GeneralPaneModel::default();
        model.mouse = MousePaneModel::default();
        model.debug = DebugPaneModel::default();
        model
    }

    /// Constructs a `PreferencesModel` from an `Settings` and localized strings.
    pub fn from_config(config: impl Into<Settings>, localizer: &Localizer) -> Self {
        let config: Settings = config.into();
        let padding = Margins {
            top: config.screen_padding_top,
            right: config.screen_padding_right,
            bottom: config.screen_padding_bottom,
            left: config.screen_padding_left,
        };
        let mut config_decode_failures = Vec::new();
        if config
            .undecodable
            .contains(&UndecodableSection::Preferences)
        {
            config_decode_failures.push(DiagnosticRow {
                message_id: tessera_i18n::ids::UI_DEBUG_CONFIG_PREFERENCES_UNDECODABLE,
                args: Vec::new(),
            });
        }
        let prefs = &config.preferences;

        let general = GeneralPaneModel {
            window_margins: config.window_margins,
            smart_window_margins: config.smart_window_margins,
            window_margin_size: config.window_margin_size,
            screen_padding: padding,
            window_minimum_width: config.window_minimum_width,
            window_minimum_height: config.window_minimum_height,
            window_max_count: config.window_max_count,
            new_windows_to_main: prefs.new_windows_to_main,
            follow_space_thrown_windows: prefs.follow_space_thrown_windows,
            workspace_auto_back_and_forth: prefs.workspace_auto_back_and_forth,
            disable_padding_on_builtin_display: prefs.disable_padding_on_builtin_display,
            restore_layouts_on_launch: prefs.restore_layouts_on_launch,
            hud: HudOptions {
                enables_layout_hud: prefs.enables_layout_hud,
                enables_layout_hud_on_space_change: prefs.enables_layout_hud_on_space_change,
                enables_window_count_hud: prefs.enables_window_count_hud,
                duration_ms: prefs.hud_duration_ms,
            },
            hide_menu_bar_icon: prefs.hide_menu_bar_icon,
            ignore_menu_bar: prefs.ignore_menu_bar,
            notification_style: prefs.notification_style,
            ui_style: prefs.ui_style.clone(),
            theme: prefs.theme,
            accent_follow: prefs.accent_follow,
            accent_color: prefs.accent_color.clone(),
            overflow_policy: prefs.overflow_policy,
            overflow_hud_warning: prefs.overflow_hud_warning,
            window_sessions_launch: prefs.window_sessions_launch,
            language: LanguagePreference::from_value(&prefs.language).locale(),
            window_decorations: prefs.window_decorations,
            smart_gaps: prefs.smart_gaps,
            decorations_support: DecorationsSupport::default(),
            workspace_assignments_unsupported: None,
            mcp_enabled: prefs.mcp_enabled,
            mcp_mode: prefs.mcp_mode,
            mcp_tools: Vec::new(),
            mcp_allowed_tools: prefs.mcp_allowed_tools.clone().into(),
            mcp_listener: McpListenerState::default(),
            mcp_listener_failure: None,
            mcp_undo_count: 0,
            unavailable: std::collections::BTreeMap::new(),
            notification_access: crate::notification::NotificationAccess::default(),
            usable_area_copy: None,
            notice_style_label: None,
            terms: SessionTerms::default(),
            ui_styles: Vec::new(),
            layout_suggestions: prefs.layout_suggestions,
            centered_max_width_percent: prefs.centered_max_width_percent,
            adaptive_column_min_width_mm: prefs.adaptive_column_min_width_mm,
        };

        let layouts = LayoutsPaneModel {
            active_cycle: config.layouts.clone(),
            available_layouts: LAYOUT_ENTRIES.to_vec(),
            entries: layout_display_names(localizer),
            window_resize_step: prefs.window_resize_step,
            custom_layouts: Vec::new(),
        };

        let shortcuts = if config.undecodable.contains(&UndecodableSection::Bindings) {
            config_decode_failures.push(DiagnosticRow {
                message_id: tessera_i18n::ids::UI_DEBUG_CONFIG_BINDINGS_UNDECODABLE,
                args: Vec::new(),
            });
            ShortcutsPaneModel::from(Vec::new())
        } else {
            ShortcutsPaneModel::from_bindings(&config.bindings)
        };

        let selected_app_index = if config.floating.is_empty() {
            None
        } else {
            Some(0)
        };
        let window_titles = config
            .floating
            .first()
            .map(|entry| entry.window_titles.clone())
            .unwrap_or_default();

        let floating = FloatingPaneModel {
            applications: config.floating.clone(),
            selected_app_index,
            window_titles,
            is_blacklist: config.floating_is_blacklist,
            float_small_windows: config.float_small_windows,
            small_window_threshold: config.small_window_size,
        };

        let mouse = MousePaneModel {
            mouse_follows_focus: prefs.mouse_follows_focus,
            focus_follows_mouse: prefs.focus_follows_mouse,
            mouse_swaps_windows: prefs.mouse_swaps_windows,
            mouse_resizes_windows: prefs.mouse_resizes_windows,
        };
        let debug = DebugPaneModel {
            config_decode_failures,
            debug_layout_info: prefs.debug_layout_info,
            diagnostic_summary: None,
            ui_provider: None,
            integration: None,
            backend: None,
            last_write_failure: None,
            window_sizes_unsaved: false,
            file_warnings: Vec::new(),
            first_arrangement_failure: None,
            log_folder: None,
            runtime: DebugRuntimeFacts::default(),
        };

        Self {
            locale: localizer.locale(),
            application: ApplicationPaneModel::default(),
            general,
            layouts,
            shortcuts,
            floating,
            mouse,
            debug,
            about: AboutPaneModel::default(),
            custom_layouts: crate::extension::FeatureGate::Unsupported,
            extension: serde_json::Value::Null,
            pages: BTreeMap::new(),
            active_tab: PreferenceTab::Session,
            tiling_enabled: config.tiling_enabled,
            configuration_fault: None,
            stopped: false,
            window_lists_unreadable: false,
            permission_pane: crate::view_model::pages::permission::PermissionPane::default(),
            selected_layout: config.layouts.first().copied().unwrap_or(LayoutId::DEFAULT),
            outputs: Vec::new(),
            monitor_move_targets: Vec::new(),
            monitors: Vec::new(),
            monitor_sizes: BTreeMap::new(),
            monitor_connectors: BTreeMap::new(),
            focused_output: None,
            layout_output: None,
            scope: ScopeChoice::AllOutputs,
            arrangement: ArrangementChoice::Shared,
            main_pane_count: 1,
            main_pane_ratio_percent: 50,
            per_workspace_layouts: prefs.per_workspace_layouts,
            workspace_layout_rows: Vec::new(),
            workspace_output_layouts: Vec::new(),
            active_workspace: 0,
            workspace_assignment_rows: Vec::new(),
            layout_suggestions: Vec::new(),
            drawn: DrawnValues::DEFAULT,
        }
    }
}

/// The design values a decoded model starts from; the window sets its own.
fn wire_drawn() -> DrawnValues {
    DrawnValues::DEFAULT
}

/// Localized configuration problem. Only Preferences receives the source excerpt.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConfigurationFault {
    pub title: String,
    pub code: Option<String>,
    pub reason: String,
}
