// SPDX-License-Identifier: GPL-3.0-or-later
//! The General pane model: the saved settings and session facts the General section edits.

use crate::preferences::Margins;
use tessera_core::overflow::OverflowPolicy;
use tessera_settings::McpMode;

use crate::toolkit::component::{TextArg, TextRef};

/// HUD presentation options configured in the General pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HudOptions {
    pub enables_layout_hud: bool,
    pub enables_layout_hud_on_space_change: bool,
    pub enables_window_count_hud: bool,
    /// How long a notice stays on screen (`hud-duration-ms`), in milliseconds.
    pub duration_ms: u32,
}

impl Default for HudOptions {
    fn default() -> Self {
        Self::from(&tessera_settings::Preferences::default())
    }
}

impl From<&tessera_settings::Preferences> for HudOptions {
    fn from(prefs: &tessera_settings::Preferences) -> Self {
        Self {
            enables_layout_hud: prefs.enables_layout_hud,
            enables_layout_hud_on_space_change: prefs.enables_layout_hud_on_space_change,
            enables_window_count_hud: prefs.enables_window_count_hud,
            duration_ms: prefs.hud_duration_ms,
        }
    }
}

/// The overflow policies the preferences selector offers, in display order.
///
/// The order is a UI decision, so it lives here instead of in `tessera-core`.
/// The four policies are the four the core knows about; overlapping windows
/// are never one of them.
pub const OVERFLOW_POLICY_OPTIONS: [OverflowPolicy; 4] = [
    OverflowPolicy::MoveToOutput,
    OverflowPolicy::Float,
    OverflowPolicy::ShrinkNeighbors,
    OverflowPolicy::Minimize,
];

/// The catalog id that names the overflow policy option.
///
/// The id belongs to the `ui-overflow-policy-*` family the General section
/// renders in its overflow policy selector.
pub fn overflow_policy_option_id(policy: OverflowPolicy) -> tessera_i18n::Message {
    match policy {
        OverflowPolicy::MoveToOutput => tessera_i18n::ids::UI_OVERFLOW_POLICY_MOVE_TO_OUTPUT,
        OverflowPolicy::Float => tessera_i18n::ids::UI_OVERFLOW_POLICY_FLOAT,
        OverflowPolicy::ShrinkNeighbors => tessera_i18n::ids::UI_OVERFLOW_POLICY_SHRINK_NEIGHBORS,
        OverflowPolicy::Minimize => tessera_i18n::ids::UI_OVERFLOW_POLICY_MINIMIZE,
    }
}

/// Structured model for the Application preferences pane: what belongs to the
/// program itself and not to the windows it tiles.
///
/// The language, the notifications, the overlays and the tray icon live in the
/// configuration pane ([`GeneralPaneModel`]) because the configuration keeps
/// them there; only the state the configuration does not hold is here.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ApplicationPaneModel {
    /// Whether Tessera starts at login, as the platform's provider verified it.
    pub autostart: crate::autostart::AutostartState,
}

impl Default for ApplicationPaneModel {
    fn default() -> Self {
        Self {
            // Start at login is on until the user turns it off.
            autostart: crate::autostart::AutostartState::Enabled,
        }
    }
}

/// Structured model for the General preferences pane.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GeneralPaneModel {
    #[serde(default)]
    pub updates: super::Updates,
    pub window_margins: bool,
    pub smart_window_margins: bool,
    pub window_margin_size: u32,
    pub screen_padding: Margins,
    pub window_minimum_width: u32,
    pub window_minimum_height: u32,
    pub window_max_count: u32,
    pub new_windows_to_main: bool,
    pub follow_space_thrown_windows: bool,
    /// Return open windows when a monitor reconnects.
    pub return_windows_with_monitor: bool,
    pub workspace_auto_back_and_forth: bool,
    pub disable_padding_on_builtin_display: bool,
    pub restore_layouts_on_launch: bool,
    pub hud: HudOptions,
    pub hide_menu_bar_icon: bool,
    /// Whether tiling ignores the area menu bars and panels reserve
    /// (`ignore-menu-bar`).
    pub ignore_menu_bar: bool,
    pub notification_style: tessera_settings::NotificationStyle,
    /// The look of the interface (`ui-style`); applied at the next start.
    pub ui_style: tessera_settings::UiStyle,
    /// The light or dark appearance (`theme`); `auto` follows the system.
    pub theme: tessera_settings::ThemePreference,
    /// Whether Preferences paints the system accent (`accent-follow`).
    pub accent_follow: bool,
    /// The user accent as `#rrggbb` (`accent-color`); empty when none is stored.
    pub accent_color: String,
    /// What to do with a window that does not fit its tiled slot.
    pub overflow_policy: OverflowPolicy,
    /// Whether the HUD announces the policy when it is applied.
    pub overflow_hud_warning: bool,
    /// Whether restoring a window session starts the applications that are not running.
    pub window_sessions_launch: bool,
    /// Whether a layout is offered for each output that connects or changes shape.
    pub layout_suggestions: bool,
    /// The share of the output width the Centered layout uses, in percent.
    pub centered_max_width_percent: u32,
    /// The narrowest column the Adaptive columns layout makes, in millimetres.
    pub adaptive_column_min_width_mm: u32,
    /// The interface language the configuration stores (`language`): a
    /// shipped locale, or `None` for `auto` (and for a value this build does
    /// not ship, which reads as `auto`).
    #[serde(deserialize_with = "crate::preferences::wire::interned::option_text")]
    pub language: Option<crate::preferences::wire::Static>,
    /// Whether tiled windows keep their title bar and border
    /// (`window-decorations`).
    pub window_decorations: tessera_settings::WindowDecorations,
    /// When outer screen gaps collapse automatically (`smart-gaps`).
    pub smart_gaps: tessera_settings::SmartGapsMode,
    /// Whether the session can hide decorations at all, and which tiled
    /// windows keep them anyway.
    pub decorations_support: DecorationsSupport,
    /// Why the session cannot send a window to a workspace, already localized, `None` when it
    /// can. While it is `Some` the workspace assignments are not offered, and the rule editor
    /// offers no workspace effect.
    pub workspace_assignments_unsupported: Option<String>,
    /// Whether the embedded MCP server accepts AI agents (`mcp-enabled`).
    pub mcp_enabled: bool,
    /// What an agent may do (`mcp-mode`); kept while the switch is off.
    pub mcp_mode: tessera_settings::McpMode,
    /// Every tool the embedded MCP server can expose, in registry order. The app fills it;
    /// empty by default.
    pub mcp_tools: Vec<McpToolRow>,
    /// Whether MCP agents see every allowed tool or a saved selection. The saved settings format
    /// encodes `All` as an empty list; the model keeps that meaning explicit.
    pub mcp_allowed_tools: McpToolSelection,
    /// What the listener is observed to do, which the switch shows rather
    /// than the configuration alone.
    pub mcp_listener: McpListenerState,
    /// Why the listener failed to start, in the language of the session; `None` unless it failed.
    pub mcp_listener_failure: Option<String>,
    /// Session-only undo target, independent of the listener.
    #[serde(skip)]
    pub agent_undo: tessera_core::mcp::activity::AgentUndo,
    #[serde(skip)]
    pub agent_revision: u64,
    #[serde(skip)]
    pub agent_activity: tessera_core::mcp::activity::AgentActivity,

    /// Controls the session cannot back, by control id. A row with no function on this platform
    /// is left out of every provider's page (`control_offered`); a control missing here works.
    /// The value is the reason, shown only on the diagnostics page (D1).
    pub unavailable: std::collections::BTreeMap<String, String>,
    /// What the user allowed for system notifications; `NotApplicable` where
    /// the platform asks nothing.
    pub notification_access: crate::notification::NotificationAccess,
    /// Catalog copy supplied by the session for the reserved work area and system notices.
    pub usable_area_copy: Option<crate::provider::UsableAreaCopy>,
    pub notice_style_label: Option<crate::provider::StyleLabel>,
    /// How the session words the places a few rows name (length unit, icon, notification
    /// channel, usable area). The composition root fills it from what the session offers; the
    /// default is the generic wording.
    pub terms: SessionTerms,
    /// The looks the session can offer, `auto` first, then the registered providers. The
    /// composition root fills it from the provider registry; empty until it does, so no
    /// row offers a look nothing can serve.
    pub ui_styles: Vec<crate::view_model::UiStyleChoice>,
}

/// The unit the session measures lengths in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LengthUnit {
    #[default]
    Pixels,
    Points,
}

/// Where the session keeps the application's status icon.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum StatusIconPlace {
    #[default]
    Tray,
    MenuBar,
}

/// Who owns the system notification channel, which the channel is named after.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SystemNotices {
    /// The desktop that shows them, when the session supplies its label.
    #[default]
    Desktop,
    NotificationCenter,
    ToastArea,
}

/// What the session reserves at the screen edges, which the usable-area switch is named after.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ReservedArea {
    /// Panels reserved by the session.
    #[default]
    Panels,
    Taskbar,
    MenuBarAndDock,
}

/// How the session names the modifier keys on key caps and in shortcut summaries.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ModifierNames {
    /// The catalog names, the command key named Super (`Ctrl`, `Alt`, `Shift`, `Super`).
    #[default]
    Super,
    /// The catalog names, the command key named Win.
    Win,
    /// One glyph per modifier and special key (`⌃⌥⇧⌘`).
    Glyphs,
}

/// The capability values the wording of the preferences follows. `Default` is the generic
/// wording.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SessionTerms {
    pub length_unit: LengthUnit,
    pub status_icon: StatusIconPlace,
    pub system_notices: SystemNotices,
    pub reserved_area: ReservedArea,
    pub modifier_names: ModifierNames,
}

/// What the embedded MCP listener is observed to do.
///
/// A closed set of states the General tab matches.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum McpListenerState {
    /// No listener exists (the switch is off, or nothing was observed yet).
    #[default]
    Stopped,
    /// The listener accepts agents.
    Running,
    /// The switch is on but the listener could not start.
    Failed,
    /// The switch is on but this session cannot host the listener.
    Unsupported,
    /// The switch is on but this build has no MCP server: it comes with Pro.
    NotInBuild,
}

impl McpListenerState {
    /// The catalog id of the line that says what the listener does, or `None`
    /// when there is nothing to say: stopped means off.
    pub const fn status_message_id(self) -> Option<tessera_i18n::Message> {
        match self {
            Self::Stopped => None,
            Self::Running => Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_RUNNING),
            Self::Failed => Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_FAILED),
            Self::Unsupported => Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_UNSUPPORTED),
            Self::NotInBuild => Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_NOT_IN_BUILD),
        }
    }
}

/// One tool of the embedded MCP server, as the preferences list it.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct McpToolRow {
    /// The tool's wire name, which `mcp-allowed-tools` stores.
    pub name: String,
    /// Whether the tool changes the desktop (offered only in `McpMode::Control`).
    pub mutates: bool,
}
/// Whether agents see every tool the mode allows or only this saved selection.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum McpToolSelection {
    /// Every tool the mode allows.
    #[default]
    All,
    /// Only these tools; empty selection is distinct from `All`.
    Selected(Vec<String>),
}

impl From<Vec<String>> for McpToolSelection {
    fn from(tools: Vec<String>) -> Self {
        if tools.is_empty() {
            Self::All
        } else {
            Self::Selected(tools)
        }
    }
}

impl McpToolRow {
    /// The catalog id of the group the tool is listed under: the read tools, or the tools that
    /// control the desktop.
    pub const fn group_message_id(&self) -> tessera_i18n::Message {
        if self.mutates {
            tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_CONTROL
        } else {
            tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_READ
        }
    }
}

/// Neutral contract for a registered MCP tool's metadata. The extension that serves the tool
/// describes it.
pub trait McpToolDescriptor {
    /// The tool's wire name, which `mcp-allowed-tools` stores.
    fn tool_name(&self) -> &str;

    /// The catalog id of the group the tool is listed under: the read tools, or the tools that
    /// control the desktop.
    #[allow(dead_code)]
    fn group_message_id(&self) -> tessera_i18n::Message;
}

impl McpToolDescriptor for McpToolRow {
    fn tool_name(&self) -> &str {
        &self.name
    }

    fn group_message_id(&self) -> tessera_i18n::Message {
        McpToolRow::group_message_id(self)
    }
}

const MIN_UI_STYLE_CHOICES: usize = 3;

impl GeneralPaneModel {
    /// Whether the host has a look to choose: `auto` plus at least two providers. With one
    /// look the row is omitted, on every provider.
    pub fn ui_style_offered(&self) -> bool {
        self.ui_styles.len() >= MIN_UI_STYLE_CHOICES
    }

    /// The catalog id naming the look in use; a look this session does not offer reads as
    /// `auto`, which is what the session then does.
    pub fn ui_style_label_id(&self) -> tessera_i18n::Message {
        self.ui_styles
            .iter()
            .find(|choice| choice.style == self.ui_style)
            .map_or(crate::view_model::UiStyleChoice::AUTO.label_id, |choice| {
                choice.label_id
            })
    }

    /// The line "Allowed tools: N of M": how many of the tools the mode offers the agent sees,
    /// with "every tool" counting as all of them. The one place that counts; the Agents page
    /// tree carries this text on its count node.
    pub fn mcp_tools_count(&self) -> TextRef {
        let allowed = match &self.mcp_allowed_tools {
            McpToolSelection::All => None,
            McpToolSelection::Selected(names) => Some(names.as_slice()),
        };
        self.mcp_tools_count_for(self.mcp_mode, allowed)
    }

    pub(super) fn mcp_tools_count_for(&self, mode: McpMode, allowed: Option<&[String]>) -> TextRef {
        let mut offered = 0;
        let mut chosen = 0;
        for tool in &self.mcp_tools {
            if mode == McpMode::ReadOnly && tool.mutates {
                continue;
            }
            offered += 1;
            if allowed.is_none_or(|names| names.contains(&tool.name)) {
                chosen += 1;
            }
        }
        TextRef::new(tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_COUNT)
            .arg("chosen", TextArg::Count(chosen))
            .arg("total", TextArg::Count(offered))
    }

    /// The tools the mode allows: all in `McpMode::Control`, only the read ones in
    /// `McpMode::ReadOnly`.
    pub fn mcp_tools_offered(&self) -> Vec<&McpToolRow> {
        let control = self.mcp_mode == tessera_settings::McpMode::Control;
        self.mcp_tools
            .iter()
            .filter(|tool| control || !tool.mutates)
            .collect()
    }

    /// Whether the agent sees every tool the mode allows.
    pub fn mcp_allows_every_tool(&self) -> bool {
        matches!(&self.mcp_allowed_tools, McpToolSelection::All)
    }

    /// Whether the agent may use `name`.
    pub fn mcp_tool_is_allowed(&self, name: &str) -> bool {
        match &self.mcp_allowed_tools {
            McpToolSelection::All => true,
            McpToolSelection::Selected(tools) => tools.iter().any(|tool| tool == name),
        }
    }

    /// The list to save after ticking or unticking `name`; `None` when the change would
    /// leave the list empty (which would mean "every tool", not "none").
    pub fn mcp_allowed_with(&self, name: &str, allowed: bool) -> Option<Vec<String>> {
        let mut list: Vec<String> = match &self.mcp_allowed_tools {
            McpToolSelection::All => self
                .mcp_tools_offered()
                .into_iter()
                .map(|tool| tool.name.clone())
                .collect(),
            McpToolSelection::Selected(tools) => tools.clone(),
        };
        if allowed {
            if !list.iter().any(|known| known == name) {
                list.push(name.to_owned());
            }
        } else {
            list.retain(|known| known != name);
        }
        (!list.is_empty()).then_some(list)
    }

    /// Whether the MCP switch shows on: enabled in the configuration and not
    /// observed failing, unsupported or absent from the build.
    pub fn mcp_switch_on(&self) -> bool {
        self.mcp_enabled
            && !matches!(
                self.mcp_listener,
                McpListenerState::Failed
                    | McpListenerState::Unsupported
                    | McpListenerState::NotInBuild
            )
    }

    /// Whether the session can back `id`. The one rule behind "a row with no function here is
    /// omitted": every provider, the shared page model included, asks it before building a row.
    pub fn control_offered(&self, id: &str) -> bool {
        !self.unavailable.contains_key(id)
    }

    /// Whether the Spacing "usable area" section is offered: it holds one switch, so a
    /// session that cannot back it (one that keeps windows clear of the reserved edges itself) has
    /// nothing to show.
    pub fn usable_area_offered(&self) -> bool {
        self.control_offered(crate::preferences::edit::ControlId::IgnoreMenuBar.id())
    }

    /// Whether the Spacing "title bars" section is offered: it holds the choice to hide
    /// them and its notes, so an adapter that cannot hide them leaves the section empty.
    pub fn title_bars_offered(&self) -> bool {
        matches!(
            self.decorations_support,
            DecorationsSupport::Supported { .. }
        )
    }
}

/// What the session can do with window decorations.
///
/// A closed set of states the General tab matches.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DecorationsSupport {
    /// The window-manager adapter can hide decorations. Each line, already
    /// localized, says why some tiled windows keep theirs; empty when none
    /// does.
    Supported { refusals: Vec<String> },
    /// The adapter in use cannot hide decorations, or no session was asked:
    /// the choice is not offered.
    #[default]
    Unsupported,
}

impl Default for GeneralPaneModel {
    fn default() -> Self {
        Self {
            window_margins: false,
            smart_window_margins: false,
            window_margin_size: 0,
            screen_padding: Margins::default(),
            window_minimum_width: 0,
            window_minimum_height: 0,
            window_max_count: 0,
            new_windows_to_main: false,
            return_windows_with_monitor: true,
            workspace_auto_back_and_forth: false,
            disable_padding_on_builtin_display: false,
            restore_layouts_on_launch: true,
            hud: HudOptions::default(),
            hide_menu_bar_icon: false,
            ignore_menu_bar: false,
            notification_style: tessera_settings::NotificationStyle::default(),
            ui_style: tessera_settings::UiStyle::default(),
            theme: tessera_settings::ThemePreference::default(),
            accent_follow: true,
            accent_color: String::new(),
            overflow_policy: OverflowPolicy::MoveToOutput,
            overflow_hud_warning: false,
            window_sessions_launch: true,
            language: None,
            window_decorations: tessera_settings::WindowDecorations::default(),
            smart_gaps: tessera_settings::SmartGapsMode::default(),
            decorations_support: DecorationsSupport::default(),
            workspace_assignments_unsupported: None,
            mcp_enabled: false,
            mcp_mode: tessera_settings::McpMode::default(),
            mcp_tools: Vec::new(),
            mcp_allowed_tools: McpToolSelection::All,
            mcp_listener: McpListenerState::default(),
            mcp_listener_failure: None,
            unavailable: std::collections::BTreeMap::new(),
            notification_access: crate::notification::NotificationAccess::default(),
            usable_area_copy: None,
            notice_style_label: None,
            terms: SessionTerms::default(),
            ui_styles: Vec::new(),
            layout_suggestions: true,
            centered_max_width_percent: tessera_settings::CENTERED_MAX_WIDTH_PERCENT_DEFAULT,
            adaptive_column_min_width_mm: tessera_settings::ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT,
            follow_space_thrown_windows: tessera_settings::Preferences::default()
                .follow_space_thrown_windows,
            agent_undo: Default::default(),
            agent_revision: 0,
            agent_activity: Default::default(),
            updates: Default::default(),
        }
    }
}
