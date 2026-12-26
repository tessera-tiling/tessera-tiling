// SPDX-License-Identifier: GPL-3.0-or-later
//! Configuration folder sync as pure values: which configuration keys cross
//! machines.
//!
//! [`class_of`] is one exhaustive `match` with no wildcard arm, so a new
//! [`ConfigKey`] variant does not compile until it is classified. Keys the
//! configuration codec does not know are Local.

pub mod folder;
pub mod merge;
pub mod snapshot;

/// Whether a configuration key crosses machines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncClass {
    /// Exported to the sync folder and imported from other machines.
    Shared,
    /// Kept on this machine only.
    Local,
}

/// Every named key of `tessera.yml`, spelled as in the file.
///
/// Shortcut binding keys are an open family (custom commands,
/// `select-<layout>-layout`) recognised by the configuration codec, which maps
/// each to [`ConfigKey::Binding`]; their names do not parse here.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, strum::EnumString, strum::VariantArray,
)]
#[strum(serialize_all = "kebab-case")]
pub enum ConfigKey {
    WindowMaxCount,
    TilingEnabled,
    Layouts,
    WindowMargins,
    SmartWindowMargins,
    WindowMarginSize,
    WindowMinimumWidth,
    WindowMinimumHeight,
    Floating,
    FloatingIsBlacklist,
    FloatSmallWindows,
    SmallWindowSize,
    ScreenPaddingTop,
    ScreenPaddingRight,
    ScreenPaddingBottom,
    ScreenPaddingLeft,
    HudDurationMs,
    WindowResizeStep,
    MouseFollowsFocus,
    FocusFollowsMouse,
    MouseSwapsWindows,
    MouseResizesWindows,
    EnablesLayoutHud,
    EnablesLayoutHudOnSpaceChange,
    EnablesWindowCountHud,
    DebugLayoutInfo,
    RestoreLayoutsOnLaunch,
    ActiveLayout,
    NewWindowsToMain,
    FollowSpaceThrownWindows,
    FollowMonitorThrownWindows,
    ReturnWindowsWithMonitor,
    DisablePaddingOnBuiltinDisplay,
    HideMenuBarIcon,
    IgnoreMenuBar,
    Language,
    UiStyle,
    Theme,
    AccentFollow,
    AccentColor,
    NotificationStyle,
    WindowDecorations,
    OverflowPolicy,
    OverflowHudWarning,
    PerWorkspaceLayouts,
    McpEnabled,
    McpMode,
    McpAllowedTools,
    SmartGaps,
    WorkspaceAutoBackAndForth,
    WindowSessionsLaunch,
    SessionShortcuts,
    TesseraOutputLayouts,
    TesseraWorkspaceLayouts,
    WorkspaceAssignments,
    Presets,
    /// The machine's list of Shared keys pinned as Local.
    SyncLocalKeys,
    /// Any shortcut binding or modifier-group key.
    #[strum(disabled)]
    Binding,
    Profiles,
    LayoutSuggestions,
    CenteredMaxWidthPercent,
    AdaptiveColumnMinWidthMm,
    IndependentLayoutsPerOutput,
    NotifyNewVersion,
}

impl ConfigKey {
    /// Every variant, in declaration order.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

/// The class of `key`. Output, workspace and topology memory, every `mcp-*`
/// key and diagnostics are Local; a synced file never changes them.
#[must_use]
pub const fn class_of(key: &ConfigKey) -> SyncClass {
    use ConfigKey as K;
    match key {
        K::WindowMaxCount
        | K::Layouts
        | K::WindowMargins
        | K::SmartWindowMargins
        | K::WindowMarginSize
        | K::WindowMinimumWidth
        | K::WindowMinimumHeight
        | K::Floating
        | K::FloatingIsBlacklist
        | K::FloatSmallWindows
        | K::SmallWindowSize
        | K::HudDurationMs
        | K::WindowResizeStep
        | K::MouseFollowsFocus
        | K::FocusFollowsMouse
        | K::MouseSwapsWindows
        | K::MouseResizesWindows
        | K::EnablesLayoutHud
        | K::EnablesLayoutHudOnSpaceChange
        | K::EnablesWindowCountHud
        | K::LayoutSuggestions
        | K::CenteredMaxWidthPercent
        | K::AdaptiveColumnMinWidthMm
        | K::NewWindowsToMain
        | K::FollowSpaceThrownWindows
        | K::FollowMonitorThrownWindows
        | K::Language
        | K::ReturnWindowsWithMonitor
        | K::Theme
        | K::AccentFollow
        | K::AccentColor
        | K::NotificationStyle
        | K::WindowDecorations
        | K::OverflowPolicy
        | K::OverflowHudWarning
        | K::PerWorkspaceLayouts
        | K::SmartGaps
        | K::WorkspaceAutoBackAndForth
        | K::Profiles
        | K::Presets
        | K::Binding => SyncClass::Shared,
        K::DebugLayoutInfo
        | K::RestoreLayoutsOnLaunch
        | K::IndependentLayoutsPerOutput
        | K::ActiveLayout
        | K::DisablePaddingOnBuiltinDisplay
        | K::HideMenuBarIcon
        | K::IgnoreMenuBar
        | K::McpEnabled
        | K::McpMode
        | K::McpAllowedTools
        | K::TesseraOutputLayouts
        | K::SessionShortcuts
        | K::NotifyNewVersion
        | K::WindowSessionsLaunch
        | K::TesseraWorkspaceLayouts
        | K::WorkspaceAssignments
        | K::ScreenPaddingTop
        | K::ScreenPaddingBottom
        | K::ScreenPaddingLeft
        | K::ScreenPaddingRight
        | K::TilingEnabled
        | K::UiStyle
        | K::SyncLocalKeys => SyncClass::Local,
    }
}

/// Whether `key` is exported and imported on this machine: Shared and not in
/// `pinned` (the `sync-local-keys` list). `None` is a key the codec does not
/// know, which stays Local.
#[must_use]
pub fn is_synced(key: Option<ConfigKey>, pinned: &[ConfigKey]) -> bool {
    key.is_some_and(|key| class_of(&key) == SyncClass::Shared && !pinned.contains(&key))
}
