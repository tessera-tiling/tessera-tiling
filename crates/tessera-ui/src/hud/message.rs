// SPDX-License-Identifier: GPL-3.0-or-later
use crate::toolkit::component::Level;
use crate::toolkit::tray::message_text;
use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::Localizer;

/// One HUD announcement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HudMessage<'a> {
    NewVersion {
        version: &'a str,
        running: &'a str,
    },
    SizesUnsaved,
    WriteRefused,
    ShortcutKeysHeld,
    FirstArrangementFailed,
    SeeDiagnostics,
    RefusedShortcuts(usize),
    IgnoredSettings(usize),
    StartupProblems(usize),
    PresentationProblems(usize),
    Problems(usize),
    /// A layout was selected or cycled to; its name is translated from the catalog.
    LayoutChanged(LayoutId),
    /// [`LayoutChanged`](Self::LayoutChanged) with the second line of its
    /// card: the whole announcement on one line ([`HudNotice::layout_card`]).
    LayoutChangedIn {
        layout: LayoutId,
        detail: &'a str,
    },
    /// The second line of a layout card that holds both parts: where the
    /// layout applies and its window count, already rendered.
    CardDetail {
        place: &'a str,
        windows: &'a str,
    },
    /// The second line of a layout card that names neither a place nor a count: the word
    /// "layout".
    CardLayout,
    /// The tiling scope changed; the name is already localized.
    ScopeChanged(&'a str),
    /// The arrangement mode changed; the name is already localized.
    ArrangementChanged(&'a str),
    /// A window manager adjusted a requested frame; both values are formatted for display.
    GeometryAdjusted {
        requested: &'a str,
        effective: &'a str,
    },
    /// Xfwm4 refused a geometry request outright.
    GeometryRejected {
        layout: LayoutId,
    },
    /// The number of managed windows on the active workspace.
    WindowCount(usize),
    /// Tessera gave up on an order for a window: the retry budget is spent
    /// and the window stays where the window manager left it. `app` names
    /// the window (its class, or its id when it publishes none).
    WindowNotPlaced {
        app: &'a str,
    },
    /// The number of AI agents connected to the MCP listener changed.
    McpAgentsChanged(usize),
    /// The overflow policy took effect on a window when the window limit was
    /// reached; the policy's name is translated from the catalog, `window` is
    /// already localized (its title, or its id when it has none).
    OverflowApplied {
        policy: OverflowPolicy,
        window: &'a str,
    },
    /// A window's size limits cannot fit the area, so it left the tiling and floats;
    /// `window` is already localized (its title, or its id when it has none).
    SizeLimitFloated {
        window: &'a str,
    },
    /// The windows of the monitor `output` do not fit, and none of them can leave the layout.
    WindowsDoNotFit {
        output: &'a str,
    },
    /// The minimum window size of the preferences does not fit the monitor `output`.
    MinimumSizeDoesNotFit {
        output: &'a str,
    },
    /// A mouse resize ran into the size limit of `window` (already localized) and stopped there.
    ResizeClamped {
        window: &'a str,
    },
    /// "Reorganize windows now" arranged this many windows.
    Reorganized(usize),
    /// "Reorganize windows now" found every window on its tile.
    ReorganizedNothing,
    ArrangeTray,
    WindowsUnavailable,
    WindowsEmpty,
    WindowsAlready,
    WindowsRestored,
    /// The windows it brought back from a float for lack of space (localized, listed).
    ReorganizedReturned {
        windows: &'a str,
    },
    /// The windows that still float because no layout has room for them (localized, listed).
    ReorganizedWaiting {
        windows: &'a str,
    },
    /// The monitor `output` whose layout cannot run, and the localized reason.
    ReorganizedBlocked {
        output: &'a str,
        reason: &'a str,
    },
    /// The Accessibility permission was withdrawn; tiling stops until it returns.
    PermissionRevoked,
    /// The Accessibility permission was granted again; tiling resumes.
    PermissionGranted,
    TilingLeftOff,
    FirstArrangement {
        key: &'a str,
    },
    /// A shortcut was pressed while a denied permission withholds window
    /// mutations: names "Tessera needs Accessibility" and the path to System
    /// Settings. `path` is the settings URI, or the localized fallback label.
    ShortcutNeedsAccessibility {
        path: &'a str,
    },
    /// The shortcut toggled "activate the window under the pointer"; `true` is the new state.
    FocusFollowsMouseChanged(bool),
    /// A shortcut switched tiling; `true` is the new state.
    TilingSwitched(bool),
    /// The shortcut toggled "open new windows in the main pane"; `true` is the new state.
    NewWindowsToMainChanged(bool),
    /// The shortcut toggled presentation mode; `true` is the new state.
    PresentationModeChanged(bool),
    /// The shortcut saved a rule for the focused window; `app` names its application.
    RuleSaved {
        app: &'a str,
    },
    /// The focused window publishes no application name, so no rule can match it.
    RuleNotSaved,
    /// The shortcut changed nothing: its monitor is outside the tiling scope.
    MonitorOutsideScope,
    /// The shortcut toggled the scratchpad and no window is assigned to it.
    ScratchpadEmpty,
    /// A shortcut changed the maximum number of arranged windows; zero is no limit.
    WindowMaximumChanged(usize),
    /// The shortcut assigned a window to the scratchpad; `app` names its application.
    ScratchpadAssigned {
        app: &'a str,
    },
    /// The shortcut toggled temporary focus zoom; `true` when zoomed.
    ZoomToggled(bool),
    /// A layout suits `output` (its name) and waits for an answer in Preferences; told once.
    LayoutSuggestion {
        output: &'a str,
        layout: LayoutId,
    },
    /// A context profile became active (its name), or none did and the base
    /// configuration applies again (`None`).
    ProfileSwitched(Option<&'a str>),
}

impl HudMessage<'_> {
    /// The catalog id [`hud_text`] renders this message with; [`HUD_IDS`] lists them all.
    pub const fn message(&self) -> tessera_i18n::Message {
        match self {
            Self::SizesUnsaved => tessera_i18n::Message::from_bundle("hud-problem-sizes"),
            Self::WriteRefused => tessera_i18n::Message::from_bundle("hud-problem-disk"),
            Self::ShortcutKeysHeld => tessera_i18n::Message::from_bundle("hud-problem-held"),
            Self::FirstArrangementFailed => tessera_i18n::Message::from_bundle("hud-problem-first"),
            Self::SeeDiagnostics => tessera_i18n::Message::from_bundle("hud-problem-see"),
            Self::RefusedShortcuts(_) => tessera_i18n::Message::from_bundle("hud-problem-keys"),
            Self::IgnoredSettings(_) => tessera_i18n::Message::from_bundle("hud-problem-settings"),
            Self::StartupProblems(_) => tessera_i18n::Message::from_bundle("hud-problem-start"),
            Self::PresentationProblems(_) => {
                tessera_i18n::Message::from_bundle("hud-problem-held-count")
            }
            Self::Problems(_) => tessera_i18n::Message::from_bundle("hud-problem-count"),
            Self::LayoutChanged(_) => tessera_i18n::ids::HUD_LAYOUT_CHANGED,
            Self::LayoutChangedIn { .. } => tessera_i18n::ids::HUD_LAYOUT_CHANGED_IN,
            Self::CardDetail { .. } => tessera_i18n::ids::HUD_CARD_DETAIL,
            Self::CardLayout => tessera_i18n::ids::HUD_CARD_DETAIL_LAYOUT,
            Self::ScopeChanged(_) => tessera_i18n::ids::HUD_SCOPE_CHANGED,
            Self::ArrangementChanged(_) => tessera_i18n::ids::HUD_ARRANGEMENT_CHANGED,
            Self::GeometryAdjusted { .. } => tessera_i18n::ids::HUD_GEOMETRY_ADJUSTED,
            Self::GeometryRejected { .. } => tessera_i18n::ids::HUD_GEOMETRY_REJECTED,
            Self::WindowCount(_) => tessera_i18n::ids::HUD_WINDOW_COUNT,
            Self::WindowNotPlaced { .. } => tessera_i18n::ids::HUD_WINDOW_NOT_PLACED,
            Self::McpAgentsChanged(_) => tessera_i18n::ids::HUD_MCP_AGENT_CHANGED,
            Self::OverflowApplied { .. } => tessera_i18n::ids::HUD_OVERFLOW_APPLIED,
            Self::SizeLimitFloated { .. } => tessera_i18n::ids::HUD_SIZE_LIMIT_FLOATED,
            Self::WindowsDoNotFit { .. } => tessera_i18n::ids::HUD_WINDOWS_DO_NOT_FIT,
            Self::MinimumSizeDoesNotFit { .. } => tessera_i18n::ids::HUD_MINIMUM_SIZE_DOES_NOT_FIT,
            Self::ResizeClamped { .. } => tessera_i18n::ids::HUD_RESIZE_CLAMPED,
            Self::Reorganized(_) => tessera_i18n::ids::HUD_REORGANIZED,
            Self::WindowsRestored => tessera_i18n::ids::HUD_WINDOWS_RESTORED,
            Self::WindowsAlready => tessera_i18n::ids::HUD_WINDOWS_ALREADY,
            Self::WindowsEmpty => tessera_i18n::ids::HUD_WINDOWS_EMPTY,
            Self::WindowsUnavailable => tessera_i18n::ids::HUD_WINDOWS_UNAVAILABLE,
            Self::ArrangeTray => tessera_i18n::ids::HUD_ARRANGE_TRAY,
            Self::ReorganizedNothing => tessera_i18n::ids::HUD_REORGANIZED_NOTHING,
            Self::ReorganizedReturned { .. } => tessera_i18n::ids::HUD_REORGANIZED_RETURNED,
            Self::ReorganizedWaiting { .. } => tessera_i18n::ids::HUD_REORGANIZED_WAITING,
            Self::ReorganizedBlocked { .. } => tessera_i18n::ids::HUD_REORGANIZED_BLOCKED,
            Self::PermissionRevoked => tessera_i18n::ids::HUD_PERMISSION_REVOKED,
            Self::TilingLeftOff => tessera_i18n::ids::HUD_TILING_LEFT_OFF,
            Self::FirstArrangement { .. } => tessera_i18n::ids::HUD_FIRST_ARRANGEMENT,
            Self::PermissionGranted => tessera_i18n::ids::HUD_PERMISSION_GRANTED,
            Self::ShortcutNeedsAccessibility { .. } => {
                tessera_i18n::ids::HUD_SHORTCUT_NEEDS_ACCESSIBILITY
            }
            Self::FocusFollowsMouseChanged(true) => tessera_i18n::ids::HUD_FOCUS_FOLLOWS_MOUSE_ON,
            Self::FocusFollowsMouseChanged(false) => tessera_i18n::ids::HUD_FOCUS_FOLLOWS_MOUSE_OFF,
            Self::TilingSwitched(true) => tessera_i18n::ids::HUD_TILING_ON,
            Self::TilingSwitched(false) => tessera_i18n::ids::HUD_TILING_OFF,
            Self::NewWindowsToMainChanged(true) => tessera_i18n::ids::HUD_NEW_WINDOWS_TO_MAIN_ON,
            Self::NewWindowsToMainChanged(false) => tessera_i18n::ids::HUD_NEW_WINDOWS_TO_MAIN_OFF,
            Self::PresentationModeChanged(true) => tessera_i18n::ids::HUD_PRESENTATION_MODE_ON,
            Self::PresentationModeChanged(false) => tessera_i18n::ids::HUD_PRESENTATION_MODE_OFF,
            Self::RuleSaved { .. } => tessera_i18n::ids::HUD_RULE_SAVED,
            Self::RuleNotSaved => tessera_i18n::ids::HUD_RULE_NOT_SAVED,
            Self::MonitorOutsideScope => tessera_i18n::ids::HUD_MONITOR_OUTSIDE_SCOPE,
            Self::ScratchpadEmpty => tessera_i18n::ids::HUD_SCRATCHPAD_EMPTY,
            Self::WindowMaximumChanged(_) => tessera_i18n::ids::HUD_WINDOW_MAXIMUM,
            Self::ScratchpadAssigned { .. } => tessera_i18n::ids::HUD_SCRATCHPAD_ASSIGNED,
            Self::ZoomToggled(true) => tessera_i18n::ids::HUD_ZOOM_ON,
            Self::ZoomToggled(false) => tessera_i18n::ids::HUD_ZOOM_OFF,
            Self::NewVersion { .. } => tessera_i18n::ids::HUD_NEW_VERSION,
            Self::LayoutSuggestion { .. } => tessera_i18n::ids::HUD_LAYOUT_SUGGESTION,
            Self::ProfileSwitched(Some(_)) => tessera_i18n::ids::HUD_PROFILE_SWITCHED,
            Self::ProfileSwitched(None) => tessera_i18n::ids::HUD_PROFILE_DEFAULT,
        }
    }

    /// How bad the news is. A failure: something Tessera had to do did not happen. A warning: it
    /// happened in part or in another way, and Tessera goes on. The rest answers a command or
    /// follows a rule of the user.
    pub const fn level(&self) -> Level {
        match self {
            Self::SizesUnsaved
            | Self::WriteRefused
            | Self::ShortcutKeysHeld
            | Self::RefusedShortcuts(_)
            | Self::FirstArrangementFailed
            | Self::StartupProblems(_)
            | Self::PresentationProblems(_)
            | Self::Problems(_)
            | Self::GeometryRejected { .. }
            | Self::WindowsUnavailable
            | Self::PermissionRevoked
            | Self::ShortcutNeedsAccessibility { .. } => Level::Failure,
            Self::IgnoredSettings(_)
            | Self::WindowNotPlaced { .. }
            | Self::SizeLimitFloated { .. }
            | Self::WindowsDoNotFit { .. }
            | Self::MinimumSizeDoesNotFit { .. }
            | Self::ReorganizedWaiting { .. }
            | Self::ReorganizedBlocked { .. }
            | Self::RuleNotSaved => Level::Warning,
            Self::NewVersion { .. }
            | Self::SeeDiagnostics
            | Self::LayoutChanged(_)
            | Self::LayoutChangedIn { .. }
            | Self::CardDetail { .. }
            | Self::CardLayout
            | Self::ScopeChanged(_)
            | Self::ArrangementChanged(_)
            | Self::WindowCount(_)
            | Self::McpAgentsChanged(_)
            | Self::GeometryAdjusted { .. }
            | Self::OverflowApplied { .. }
            | Self::MonitorOutsideScope
            | Self::ResizeClamped { .. }
            | Self::Reorganized(_)
            | Self::ReorganizedNothing
            | Self::ReorganizedReturned { .. }
            | Self::ArrangeTray
            | Self::WindowsEmpty
            | Self::WindowsAlready
            | Self::WindowsRestored
            | Self::PermissionGranted
            | Self::TilingLeftOff
            | Self::FirstArrangement { .. }
            | Self::FocusFollowsMouseChanged(_)
            | Self::TilingSwitched(_)
            | Self::NewWindowsToMainChanged(_)
            | Self::PresentationModeChanged(_)
            | Self::RuleSaved { .. }
            | Self::ScratchpadEmpty
            | Self::WindowMaximumChanged(_)
            | Self::ScratchpadAssigned { .. }
            | Self::ZoomToggled(_)
            | Self::LayoutSuggestion { .. }
            | Self::ProfileSwitched(_) => Level::Info,
        }
    }

    /// The layout this message names, which a provider may draw as a thumbnail.
    pub const fn layout(&self) -> Option<LayoutId> {
        match *self {
            Self::LayoutChanged(layout)
            | Self::LayoutChangedIn { layout, .. }
            | Self::GeometryRejected { layout }
            | Self::LayoutSuggestion { layout, .. } => Some(layout),
            Self::NewVersion { .. }
            | Self::SizesUnsaved
            | Self::WriteRefused
            | Self::ShortcutKeysHeld
            | Self::FirstArrangementFailed
            | Self::SeeDiagnostics
            | Self::RefusedShortcuts(_)
            | Self::IgnoredSettings(_)
            | Self::StartupProblems(_)
            | Self::PresentationProblems(_)
            | Self::Problems(_)
            | Self::ScopeChanged(_)
            | Self::CardDetail { .. }
            | Self::CardLayout
            | Self::ArrangementChanged(_)
            | Self::GeometryAdjusted { .. }
            | Self::WindowCount(_)
            | Self::WindowNotPlaced { .. }
            | Self::McpAgentsChanged(_)
            | Self::OverflowApplied { .. }
            | Self::SizeLimitFloated { .. }
            | Self::WindowsDoNotFit { .. }
            | Self::MinimumSizeDoesNotFit { .. }
            | Self::ResizeClamped { .. }
            | Self::Reorganized(_)
            | Self::ReorganizedNothing
            | Self::ArrangeTray
            | Self::WindowsUnavailable
            | Self::WindowsEmpty
            | Self::WindowsAlready
            | Self::WindowsRestored
            | Self::ReorganizedReturned { .. }
            | Self::ReorganizedWaiting { .. }
            | Self::ReorganizedBlocked { .. }
            | Self::PermissionRevoked
            | Self::TilingLeftOff
            | Self::FirstArrangement { .. }
            | Self::PermissionGranted
            | Self::ShortcutNeedsAccessibility { .. }
            | Self::FocusFollowsMouseChanged(_)
            | Self::TilingSwitched(_)
            | Self::NewWindowsToMainChanged(_)
            | Self::PresentationModeChanged(_)
            | Self::RuleSaved { .. }
            | Self::RuleNotSaved
            | Self::MonitorOutsideScope
            | Self::ScratchpadEmpty
            | Self::WindowMaximumChanged(_)
            | Self::ScratchpadAssigned { .. }
            | Self::ZoomToggled(_)
            | Self::ProfileSwitched(_) => None,
        }
    }
}

/// Renders `message` in the localizer's locale: its catalog text with its arguments, the
/// one description of a message that the tree of a notice carries too.
pub fn hud_text(message: HudMessage<'_>, localizer: &Localizer) -> String {
    message_text(message).resolve(localizer)
}
