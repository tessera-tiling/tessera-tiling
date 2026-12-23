// SPDX-License-Identifier: GPL-3.0-or-later
use super::anchors::SearchAnchor;
use super::search::MONITORS_ONLY;
use crate::preferences::RULES_NEW_ID;
use crate::preferences::edit::ControlId as K;

const SPACING: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_SPACING;
const PANELS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_PANELS;
const MARGINS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_MARGINS;
const PADDING: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_PADDING;
const MONITORS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_MONITORS;
const LAYOUTS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_LAYOUTS;
const CYCLE: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_CYCLE;
pub(super) const SHORTCUTS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_SHORTCUTS;
const FLOATING: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_FLOATING;
const MOUSE: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_MOUSE;
const LANGUAGE: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_LANGUAGE;
const NOTIFICATIONS: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_NOTIFICATIONS;
const APPEARANCE: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_APPEARANCE;
const OVERFLOW: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_OVERFLOW;
const OVERFLOW_WARNING: tessera_i18n::Message =
    tessera_i18n::ids::UI_SEARCH_SYNONYM_OVERFLOW_WARNING;
const TILING: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_TILING;
const RULES: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_RULES;
const MAIN_AREA: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_MAIN_AREA;
const WORKSPACES: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_WORKSPACES;
const SESSION: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_SESSION;

// Each table opens with the search index for its page, in the
// page order and with its labels, so a query lists those rows first; the other controls of the page follow under their own labels.

pub(super) const APPLICATION_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        crate::preferences::edit::ControlId::Language.id(),
        tessera_i18n::ids::UI_LABEL_LANGUAGE,
        &[LANGUAGE],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::Theme.id(),
        tessera_i18n::ids::UI_LABEL_THEME,
        &[APPEARANCE],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::Autostart.id(),
        tessera_i18n::ids::UI_LABEL_AUTOSTART,
        &[],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::ShowTrayIcon.id(),
        tessera_i18n::ids::UI_SEARCH_ENTRY_TRAY_ICON,
        &[],
    )
    .on_menu_bar(tessera_i18n::ids::UI_LABEL_SHOW_MENUBAR_ICON),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::NotifyNewVersion.id(),
        tessera_i18n::ids::UI_LABEL_NOTIFY_NEW_VERSION,
        &[tessera_i18n::ids::UI_SECTION_APPLICATION_UPDATES],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::CheckNewVersion.id(),
        tessera_i18n::ids::UI_BUTTON_CHECK_NEW_VERSION,
        &[tessera_i18n::ids::UI_SECTION_APPLICATION_UPDATES],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::NotificationStyle.id(),
        tessera_i18n::ids::UI_SEARCH_ENTRY_NOTICES,
        &[NOTIFICATIONS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::HudDuration.id(),
        tessera_i18n::ids::UI_SEARCH_ENTRY_NOTICE_DURATION,
        &[NOTIFICATIONS],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::TestNotification.id(),
        tessera_i18n::ids::UI_LABEL_TEST_NOTIFICATION,
        &[NOTIFICATIONS],
    )
    .named(tessera_i18n::ids::UI_BUTTON_TEST_NOTIFICATION),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::Tiling.id(),
        tessera_i18n::ids::UI_HEADER_TILING_SWITCH,
        &[TILING],
    )
    .in_header(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::UiStyle.id(),
        tessera_i18n::ids::UI_LABEL_UI_STYLE,
        &[APPEARANCE],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::LayoutHud.id(),
        tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD,
        &[],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::LayoutHudSpace.id(),
        tessera_i18n::ids::UI_LABEL_ENABLES_LAYOUT_HUD_ON_SPACE_CHANGE,
        &[],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::WindowCountHud.id(),
        tessera_i18n::ids::UI_LABEL_ENABLES_WINDOW_COUNT_HUD,
        &[],
    )
    .when_offered(),
    SearchAnchor::control(
        K::AccentFollow.id(),
        tessera_i18n::ids::UI_LABEL_ACCENT_FOLLOW,
        &[APPEARANCE],
    ),
    SearchAnchor::control(
        K::AccentColor.id(),
        tessera_i18n::ids::UI_LABEL_ACCENT_COLOR,
        &[APPEARANCE],
    ),
];

pub(super) const SESSION_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        "session.windows",
        tessera_i18n::ids::UI_SEARCH_ENTRY_MOVE_BETWEEN_AREAS,
        &[WORKSPACES],
    )
    .when_offered(),
    SearchAnchor::control(
        MONITORS_ONLY,
        tessera_i18n::ids::UI_SEARCH_ENTRY_MOVE_BETWEEN_MONITORS,
        &[MONITORS],
    )
    .focusing("session.windows")
    .when_offered(),
    SearchAnchor::control(
        crate::view_model::pages::areas::BOARD_ANCHOR,
        tessera_i18n::ids::UI_AREAS_LAYOUT_IN_USE,
        &[WORKSPACES, LAYOUTS],
    )
    .when_offered(),
    SearchAnchor::control(
        "session.follow-space",
        tessera_i18n::ids::UI_SEARCH_ENTRY_FOLLOW_TO_AREA,
        &[WORKSPACES],
    )
    .of(K::FollowThrown)
    .when_offered(),
    SearchAnchor::control(
        "session.return-monitor",
        tessera_i18n::ids::UI_LABEL_RETURN_MONITOR,
        &[],
    )
    .of(K::ReturnMonitor),
    SearchAnchor::control(
        "session.workspace-auto-back-and-forth",
        tessera_i18n::ids::UI_LABEL_WORKSPACE_AUTO_BACK_AND_FORTH,
        &[WORKSPACES],
    )
    .of(K::WorkspaceAutoBackAndForth)
    .when_offered(),
    SearchAnchor::control(
        "session.window-search",
        tessera_i18n::ids::UI_AREAS_SEARCH,
        &[WORKSPACES],
    ),
];

pub(super) const SPACING_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        "spacing.window-margins",
        tessera_i18n::ids::UI_SEARCH_ENTRY_WINDOW_MARGINS,
        &[MARGINS, SPACING, APPEARANCE],
    )
    .of(K::OuterMargins),
    SearchAnchor::control(
        "spacing.margin-size",
        tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE,
        &[MARGINS],
    )
    .of(K::TilingGap),
    SearchAnchor::control(
        "spacing.padding",
        tessera_i18n::ids::UI_LABEL_PADDING,
        &[
            PADDING,
            SPACING,
            tessera_i18n::ids::UI_SEARCH_SYNONYM_PADDING_SIDES,
        ],
    )
    .of(K::TilingPadding)
    .when_offered(),
    SearchAnchor::control(
        "spacing.window-decorations",
        tessera_i18n::ids::UI_LABEL_WINDOW_DECORATIONS,
        &[APPEARANCE],
    )
    .of(K::Look)
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::IgnoreMenuBar.id(),
        tessera_i18n::ids::UI_SEARCH_ENTRY_RESERVED_AREA,
        &[PANELS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::SmartMargins.id(),
        tessera_i18n::ids::UI_LABEL_SMART_WINDOW_MARGINS,
        &[MARGINS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::PaddingTop.id(),
        tessera_i18n::ids::UI_LABEL_PADDING_TOP,
        &[PADDING, SPACING],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::PaddingRight.id(),
        tessera_i18n::ids::UI_LABEL_PADDING_RIGHT,
        &[PADDING, SPACING],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::PaddingBottom.id(),
        tessera_i18n::ids::UI_LABEL_PADDING_BOTTOM,
        &[PADDING, SPACING],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::PaddingLeft.id(),
        tessera_i18n::ids::UI_LABEL_PADDING_LEFT,
        &[PADDING, SPACING],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::DisablePadding.id(),
        tessera_i18n::ids::UI_LABEL_DISABLE_PADDING_ON_BUILTIN_DISPLAY,
        &[PADDING],
    ),
    SearchAnchor::control(
        K::SmartGaps.id(),
        tessera_i18n::ids::UI_LABEL_SMART_GAPS,
        &[PADDING, SPACING],
    ),
];

pub(super) const LAYOUTS_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        "layouts.cycle",
        tessera_i18n::ids::UI_SEARCH_ENTRY_LAYOUTS_CYCLE,
        &[CYCLE, LAYOUTS],
    )
    .focusing(K::TilingLayout.id()),
    SearchAnchor::control(
        "layouts.add",
        tessera_i18n::ids::UI_LABEL_ADD_LAYOUT,
        &[LAYOUTS],
    )
    .focusing(K::TilingLayout.id()),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MainPaneCount.id(),
        tessera_i18n::ids::UI_LABEL_MAIN_PANE_COUNT,
        &[LAYOUTS, MAIN_AREA],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MainPaneRatio.id(),
        tessera_i18n::ids::UI_SESSION_MAIN_RATIO_LABEL,
        &[LAYOUTS, MAIN_AREA],
    ),
    SearchAnchor::control(
        "layouts.workspace-layouts",
        tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS,
        &[WORKSPACES],
    )
    .of(K::PerWorkspaceLayouts)
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::Arrangement.id(),
        tessera_i18n::ids::UI_LABEL_INDEPENDENT_PER_OUTPUT,
        &[MONITORS],
    )
    .when_offered(),
    SearchAnchor::control(
        "layouts.layout",
        tessera_i18n::ids::UI_LABEL_INITIAL_LAYOUT,
        &[LAYOUTS],
    )
    .of(K::TilingLayout),
    SearchAnchor::control(
        "layouts.restore-layouts",
        tessera_i18n::ids::UI_LABEL_RESTORE_LAYOUTS_ON_LAUNCH,
        &[LAYOUTS],
    )
    .of(K::RestoreLayouts),
    SearchAnchor::control(
        "layouts.capacity",
        tessera_i18n::ids::UI_SECTION_LAYOUTS_CAPACITY,
        &[OVERFLOW],
    )
    .focusing(crate::preferences::edit::ControlId::OverflowPolicy.id()),
    SearchAnchor::control(
        "layouts.custom",
        tessera_i18n::ids::UI_SECTION_LAYOUTS_CUSTOM,
        &[LAYOUTS],
    )
    .focusing("layouts.custom-layouts-folder"),
    SearchAnchor::control(
        "layouts.available",
        tessera_i18n::ids::UI_SECTION_LAYOUTS_AVAILABLE,
        &[LAYOUTS],
    )
    .focusing(K::TilingLayout.id()),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::NewWindowsToMain.id(),
        tessera_i18n::ids::UI_LABEL_NEW_WINDOWS_TO_MAIN,
        &[MAIN_AREA],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::ResizeInterval.id(),
        tessera_i18n::ids::UI_LABEL_WINDOW_RESIZE_INTERVAL,
        &[LAYOUTS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MinWidth.id(),
        tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_WIDTH,
        &[],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MinHeight.id(),
        tessera_i18n::ids::UI_LABEL_WINDOW_MINIMUM_HEIGHT,
        &[],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MaxCount.id(),
        tessera_i18n::ids::UI_LABEL_WINDOW_MAX_COUNT,
        &[],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::OverflowPolicy.id(),
        tessera_i18n::ids::UI_OVERFLOW_POLICY_LABEL,
        &[OVERFLOW],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::OverflowHudWarning.id(),
        tessera_i18n::ids::UI_OVERFLOW_HUD_WARNING_LABEL,
        &[OVERFLOW_WARNING],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::LayoutSuggestions.id(),
        tessera_i18n::ids::UI_LAYOUTS_SUGGESTIONS_SWITCH,
        &[LAYOUTS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::CenteredMaxWidth.id(),
        tessera_i18n::ids::UI_LAYOUTS_CENTERED_MAX_WIDTH,
        &[LAYOUTS],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::AdaptiveMinColumn.id(),
        tessera_i18n::ids::UI_LAYOUTS_ADAPTIVE_MIN_COLUMN,
        &[LAYOUTS],
    ),
    SearchAnchor::control(
        "layouts.custom-layouts-folder",
        tessera_i18n::ids::UI_LABEL_OPEN_CUSTOM_LAYOUTS_FOLDER,
        &[LAYOUTS],
    )
    .named(tessera_i18n::ids::UI_BUTTON_OPEN_CUSTOM_LAYOUTS_FOLDER),
    SearchAnchor::control(
        "layouts.table",
        tessera_i18n::ids::UI_LAYOUTS_WHERE_TITLE,
        &[LAYOUTS, WORKSPACES],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::SessionScope.id(),
        tessera_i18n::ids::UI_LABEL_SCOPE,
        &[MONITORS, TILING, SESSION],
    )
    .when_offered(),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::SessionOutput.id(),
        tessera_i18n::ids::UI_LABEL_OUTPUT,
        &[MONITORS],
    )
    .when_offered(),
];

/// The rule rows, then the mode choices and the small-window threshold,
/// which also answer to the floating search synonym, and the list itself.
pub(super) const RULES_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control("rules.new", RULES_NEW_ID, &[RULES]).focusing("rules.list"),
    SearchAnchor::control(
        "rules.test",
        tessera_i18n::ids::UI_SEARCH_ENTRY_TEST_RULE,
        &[RULES],
    )
    .focusing("rules.list"),
    SearchAnchor::control(
        "rules.area-order",
        tessera_i18n::ids::UI_SEARCH_ENTRY_AREA_RULES_ORDER,
        &[RULES, WORKSPACES],
    )
    .named(tessera_i18n::ids::UI_RULES_AREA_TITLE),
    SearchAnchor::control(
        "rules.small-windows",
        tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS,
        &[RULES, FLOATING],
    )
    .of(K::RuleSmallWindows),
    SearchAnchor::control(
        "rules.unlisted",
        tessera_i18n::ids::UI_LABEL_FLOATING_IS_BLACKLIST,
        &[RULES, FLOATING],
    )
    .focusing("rules.mode-tile"),
    SearchAnchor::control(
        "rules.mode-tile",
        tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED,
        &[RULES, FLOATING],
    ),
    SearchAnchor::control(
        "rules.mode-float",
        tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED,
        &[RULES, FLOATING],
    ),
    SearchAnchor::control(
        "rules.small-window-threshold",
        tessera_i18n::ids::UI_LABEL_SMALL_WINDOW_THRESHOLD,
        &[RULES, FLOATING],
    )
    .of(K::RuleSmallThreshold),
    SearchAnchor::control(
        "rules.list",
        tessera_i18n::ids::UI_LABEL_RULES_LIST,
        &[RULES, WORKSPACES],
    )
    .named(tessera_i18n::ids::UI_RULES_AREA_TITLE),
];

pub(super) const MOUSE_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        "mouse.focus-follows-mouse",
        tessera_i18n::ids::UI_LABEL_FOCUS_FOLLOWS_MOUSE,
        &[MOUSE],
    )
    .of(K::FocusFollowsMouse),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MouseSwapsWindows.id(),
        tessera_i18n::ids::UI_SEARCH_ENTRY_SWAP_ON_DRAG,
        &[MOUSE],
    ),
    SearchAnchor::control(
        "mouse.follows-focus",
        tessera_i18n::ids::UI_LABEL_MOUSE_FOLLOWS_FOCUS,
        &[MOUSE],
    )
    .of(K::PointerWarp),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::MouseResizesWindows.id(),
        tessera_i18n::ids::UI_LABEL_MOUSE_RESIZES_WINDOWS,
        &[MOUSE],
    ),
];
