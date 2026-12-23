// SPDX-License-Identifier: GPL-3.0-or-later
//! The table of native control ids.

macro_rules! control_ids {
    ($($variant:ident => $id:literal, $label:expr,)+) => {
        /// Every native control whose edit the shared rules know, by its stable id.
        ///
        /// The id strings are the wire between the view model, the native
        /// providers and the search anchors, so each one is spelled once, in the
        /// table below; the table also yields [`ControlId::ALL`], the `const`
        /// [`ControlId::id`] and [`ControlId::parse`], so adding a control is one
        /// line (id, then its label).
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum ControlId {
            $($variant,)+
        }

        impl ControlId {
            /// Every control, in table order.
            pub const ALL: &[ControlId] = &[$(ControlId::$variant,)+];

            /// The stable id of the control.
            pub const fn id(self) -> &'static str {
                match self {
                    $(ControlId::$variant => $id,)+
                }
            }

            /// The catalog id of the control's label: the name any page gives it,
            /// the About page's list of hidden controls included.
            pub const fn label_id(self) -> tessera_i18n::Message {
                match self {
                    $(ControlId::$variant => $label,)+
                }
            }

            /// The control a stable id names, or `None` for any other row id.
            pub fn parse(id: &str) -> Option<Self> {
                match id {
                    $($id => Some(ControlId::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

control_ids! {
    Language => "application.language", tessera_i18n::ids::UI_LABEL_LANGUAGE,
    SessionScope => "session.scope", tessera_i18n::ids::UI_LABEL_SCOPE,
    SessionOutput => "session.output", tessera_i18n::ids::UI_LABEL_OUTPUT,
    Arrangement => "session.arrangement", tessera_i18n::ids::UI_LABEL_INDEPENDENT_PER_OUTPUT,
    MinWidth => "layouts.min-width", tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_WIDTH,
    MinHeight => "layouts.min-height", tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_HEIGHT,
    MaxCount => "layouts.max-count", tessera_i18n::ids::UI_LABEL_WINDOW_MAX_COUNT,
    OverflowPolicy => "layouts.overflow-policy", tessera_i18n::ids::UI_OVERFLOW_POLICY_LABEL,
    McpMode => "application.mcp-mode", tessera_i18n::ids::UI_PREFERENCES_MCP_MODE,
    McpToolsScope => "application.mcp-tools-scope", tessera_i18n::ids::UI_PREFERENCES_MCP_TOOLS_TITLE,
    RestoreLayouts => "general.restore-layouts", tessera_i18n::ids::UI_LABEL_RESTORE_LAYOUTS_ON_LAUNCH,
    FocusFollowsMouse => "general.focus-follows-mouse", tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
    PointerWarp => "general.pointer-warp", tessera_i18n::ids::UI_LABEL_MOUSE_FOLLOWS_FOCUS,
    TilingLayout => "tiling.layout", tessera_i18n::ids::UI_LABEL_INITIAL_LAYOUT,
    TilingGap => "tiling.gap", tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE,
    MainPaneRatio => "session.main-pane-ratio", tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO,
    MainPaneCount => "session.main-pane-count", tessera_i18n::ids::UI_LABEL_MAIN_PANE_COUNT,
    OuterMargins => "tiling.outer-margins", tessera_i18n::ids::UI_LABEL_WINDOW_MARGINS,
    TilingPadding => "tiling.padding", tessera_i18n::ids::UI_LABEL_PADDING,
    PaddingTop => "spacing.padding-top", tessera_i18n::ids::UI_LABEL_PADDING_TOP,
    PaddingRight => "spacing.padding-right", tessera_i18n::ids::UI_LABEL_PADDING_RIGHT,
    PaddingBottom => "spacing.padding-bottom", tessera_i18n::ids::UI_LABEL_PADDING_BOTTOM,
    PaddingLeft => "spacing.padding-left", tessera_i18n::ids::UI_LABEL_PADDING_LEFT,
    HudDuration => "application.hud-duration", tessera_i18n::ids::UI_LABEL_HUD_DURATION,
    Look => "spacing.look", tessera_i18n::ids::UI_LABEL_WINDOW_DECORATIONS,
    UiStyle => "application.ui-style", tessera_i18n::ids::UI_LABEL_UI_STYLE,
    UiStyleRelaunch => "application.ui-style-relaunch", tessera_i18n::ids::UI_STYLE_NEXT_START,
    NotificationStyle => "application.notification-style", tessera_i18n::ids::UI_LABEL_NOTIFICATION_STYLE,
    LayoutHud => "application.layout-hud", tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD,
    WindowCountHud => "application.window-count-hud", tessera_i18n::ids::UI_LABEL_ENABLES_WINDOW_COUNT_HUD,
    DebugShowInfo => "debug.show-info", tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO,
    SmartMargins => "spacing.smart-margins", tessera_i18n::ids::UI_LABEL_SMART_WINDOW_MARGINS,
    NewWindowsToMain => "layouts.new-windows-to-main", tessera_i18n::ids::UI_LABEL_NEW_WINDOWS_TO_MAIN,
    DisablePadding => "spacing.disable-padding", tessera_i18n::ids::UI_LABEL_DISABLE_PADDING_ON_BUILTIN_DISPLAY,
    SmartGaps => "spacing.smart-gaps", tessera_i18n::ids::UI_LABEL_SMART_GAPS,
    Theme => "application.theme", tessera_i18n::ids::UI_LABEL_THEME,
    AccentFollow => "application.accent-follow", tessera_i18n::ids::UI_LABEL_ACCENT_FOLLOW,
    AccentColor => "application.accent-color", tessera_i18n::ids::UI_LABEL_ACCENT_COLOR,
    ShowTrayIcon => "application.show-tray-icon", tessera_i18n::ids::UI_LABEL_SHOW_TRAY_ICON,
    Autostart => "application.autostart", tessera_i18n::ids::UI_LABEL_AUTOSTART,
    IgnoreMenuBar => "spacing.ignore-menu-bar", tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR,
    LayoutHudSpace => "application.layout-hud-space", tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD_ON_SPACE_CHANGE,
    OverflowHudWarning => "layouts.overflow-hud-warning", tessera_i18n::ids::UI_OVERFLOW_HUD_WARNING_LABEL,
    LayoutSuggestions => "layouts.suggestions-switch", tessera_i18n::ids::UI_LAYOUTS_SUGGESTIONS_SWITCH,
    CenteredMaxWidth => "layouts.centered-max-width", tessera_i18n::ids::UI_LAYOUTS_CENTERED_MAX_WIDTH,
    AdaptiveMinColumn => "layouts.adaptive-min-column", tessera_i18n::ids::UI_LAYOUTS_ADAPTIVE_MIN_COLUMN,
    Tiling => "application.tiling", tessera_i18n::ids::UI_HEADER_TILING_SWITCH,
    McpEnabled => "application.mcp-enabled", tessera_i18n::ids::UI_PREFERENCES_MCP_ENABLED,
    MouseSwapsWindows => "mouse.swaps-windows", tessera_i18n::ids::UI_LABEL_MOUSE_SWAPS_WINDOWS,
    MouseResizesWindows => "mouse.resizes-windows", tessera_i18n::ids::UI_LABEL_MOUSE_RESIZES_WINDOWS,
    ResizeInterval => "layouts.resize-interval", tessera_i18n::ids::UI_LABEL_WINDOW_RESIZE_INTERVAL,
    PerWorkspaceLayouts => "workspaces.per-workspace-layouts", tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS,
    FollowThrown => "workspaces.follow-thrown", tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS,
    ReturnMonitor => "session.return-monitor", tessera_i18n::ids::UI_LABEL_RETURN_MONITOR,
    WorkspaceAutoBackAndForth => "workspaces.auto-back-and-forth", tessera_i18n::ids::UI_LABEL_WORKSPACE_AUTO_BACK_AND_FORTH,
    RuleApplications => "window-rules.applications", tessera_i18n::ids::UI_LABEL_FLOATING_APPLICATIONS,
    RuleBlacklist => "window-rules.blacklist", tessera_i18n::ids::UI_LABEL_FLOATING_IS_BLACKLIST,
    RuleSmallWindows => "window-rules.small-windows", tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS,
    RuleSmallThreshold => "window-rules.small-threshold", tessera_i18n::ids::UI_LABEL_SMALL_WINDOW_THRESHOLD,
    NotifyNewVersion => "application.notify-new-version", tessera_i18n::ids::UI_LABEL_NOTIFY_NEW_VERSION,
    CheckNewVersion => "application.check-new-version", tessera_i18n::ids::UI_BUTTON_CHECK_NEW_VERSION,
    TestNotification => "application.test-notification", tessera_i18n::ids::UI_LABEL_TEST_NOTIFICATION,
    OpenNotificationSettings => "application.open-notification-settings", tessera_i18n::ids::UI_LABEL_OPEN_NOTIFICATION_SETTINGS,
    OpenAutostartSettings => "application.open-autostart-settings", tessera_i18n::ids::UI_LABEL_OPEN_AUTOSTART_SETTINGS,
}

/// What a row draws besides its control, so a view reads it instead of spelling an anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowBody {
    /// The control alone.
    Plain,
    /// The control sits in a box of its own.
    Boxed,
    /// The row is a link to another page.
    Link,
    /// The row is the strip that says what a listener does.
    Status,
}

impl RowBody {
    /// The name of the body, what a provider's view reads instead of spelling an anchor.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Boxed => "boxed",
            Self::Link => "link",
            Self::Status => "status",
        }
    }
}

/// The body of the row anchored at `anchor`.
pub fn row_body(anchor: &str) -> RowBody {
    match anchor {
        a if a == ControlId::McpToolsScope.id() => RowBody::Boxed,
        "mouse.open-shortcuts" => RowBody::Link,
        "application.mcp-status" => RowBody::Status,
        _ => RowBody::Plain,
    }
}
