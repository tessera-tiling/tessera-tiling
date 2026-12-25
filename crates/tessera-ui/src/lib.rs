// SPDX-License-Identifier: GPL-3.0-or-later
//! Toolkit-neutral half of Tessera's user interface.
//!
//! This crate owns what every UI provider shares: the preferences model and
//! the [`PreferencesChange`] values a window reports, their validation, the
//! section table and the local search, the HUD text, the named application
//! actions, the provider registry ([`UiRegistry`]) and the application handle
//! the composition root holds. It depends on no toolkit: the GTK family lives
//! in `tessera-ui-gtk`. It is deliberately thin: it holds no tiling state and
//! performs no X11 or backend work. The composition root converts `Settings`
//! into a [`PreferencesModel`], opens the provider the registry selects, and
//! applies every [`PreferencesChange`] the UI reports.
//!
//! The tray (StatusNotifierItem) and the desktop notifications are freedesktop
//! services, not GTK widgets: they live in `tessera-ui-platform-freedesktop` and implement
//! the tray and notification traits defined here.
//!
//! Everything user-visible is localized through `tessera-i18n`; no English or
//! Portuguese copy is embedded in this crate.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
// `unsafe` lives only in `plugin` (the C ABI of UI plugins), which opts in itself.
#![deny(unsafe_code)]
#![allow(
    rustdoc::broken_intra_doc_links,
    rustdoc::private_intra_doc_links,
    rustdoc::redundant_explicit_links
)]

pub mod accent;
pub mod application;
pub mod autostart;
pub mod brand;
pub mod color_scheme;
pub mod extension;
pub mod headless;
pub mod hud;
pub mod integration;
pub mod notification;
pub mod panel;
pub mod plugin;
pub mod preferences;
pub mod preview;
pub mod provider;
pub mod redact;
pub mod stacking;
pub mod system_appearance;
pub mod thumbnail;
pub mod toolkit;
pub mod tray;
pub mod trust;
pub mod view_model;
pub mod wcag;
pub use tray::{NativeTrayBackend, NativeTrayHandle, NativeTrayProvider, TrayAvailability};
pub use tray::{
    NoopTrayHandle, ShortcutPart, TrayAction, TrayActionCallback, TrayError, TrayHandle,
    TrayLayoutPlace, TrayMenuItem, TrayMenuModel, TrayProvider, TrayShortcut,
    UnsupportedTrayProvider, layout_message,
};

pub use application::{
    ActionBus, ActionRegistry, AppLifecycle, ApplicationCatalog, ApplicationHandle, Clipboard,
    ClipboardFailure, FatalAlert, FatalAlertError, HudHost, InstanceClaim, OpenError, OpenRequest,
    OpenTarget, Opener, PreferencesHost, RgbaIcon, SingleInstanceError, SingleInstanceGuard,
    SingleInstancePort, Timers, TrayHost, UiApplicationHold, UiRuntimeError, UiRuntimeFailure,
    UnsupportedApplicationCatalog, UnsupportedOpener, WakeRegistration, WakeTrigger,
};
pub use autostart::{
    AUTOSTART_ARG, AutostartError, AutostartProvider, AutostartState, DesktopServiceManager,
    ServiceStatusReport, ServiceUnitAction, ServiceUnitError, ServiceUnitStatus,
    UnsupportedAutostartProvider,
};
pub use headless::HeadlessRuntime;
pub use hud::{
    HUD_IDS, Hud, HudDriver, HudMessage, HudPhase, HudStep, HudSurface, HudTimeline,
    HudWindowLayer, hud_text,
};
pub use integration::{
    Confirmed, FlowRefusal, IntegrationAction, IntegrationError, IntegrationFault, IntegrationFlow,
    IntegrationHandle, IntegrationJob, IntegrationKind, IntegrationOutcome, IntegrationProvider,
    IntegrationResult, IntegrationState, IntegrationStatus,
};
#[cfg(test)]
pub use notification::InMemoryNotificationBackend;
pub use notification::{
    HudNotificationStrategy, NotificationError, NotificationStrategy, Notifier,
};
pub use notification::{
    NativeNotificationBackend, NativeNotificationProvider, NotificationAccess,
    NotificationAvailability,
};
pub use preferences::navigation::{
    ContributedSection, SearchEntry, SearchIndex, SearchMatch, SectionDescriptor, SectionId,
    SectionRegistryError, build_search_index, register_sections, registered_sections,
};
pub use preferences::sections::{
    AdjustmentDestination, MouseControlAvailability, MouseControlDescription, MouseControlGroup,
    SectionSummary, ShortcutRowDescription, SnapshotState, describe_shortcuts,
    destination_group_title,
};
pub use preferences::{
    ArrangementChoice, ChangeFailure, FieldError, LAYOUT_ENTRIES, LayoutEntry, Margins,
    NumericField, PickStartError, PreferencesChange, PreferencesModel, PreferencesRefresh,
    RuleCondition, RuleEffect, RuleFields, ScopeChoice, SessionChange, SessionChanges,
    ShortcutAction, ShortcutActionExt, ShortcutCollisionRow, ShortcutRegistration, ShortcutRow,
    action_names, action_request, combination_keys, combination_label, command_message_id,
    debug_short_report, debug_summary, default_shortcuts, floating_rule_fields, is_command_action,
    key_bounds, layout_description, layout_display_names, layout_label, message_ids, parse_bounded,
    parse_numeric, parse_resize_step, parse_rule_list, parse_shortcut, preferences_refresh,
    scope_output_label, uniform_margins, uniform_padding,
};
pub use preview::{PreviewScene, PreviewWindow, build_scene, render_svg, window_pose};
pub use provider::{
    Design, Desktop, DesktopToolkit, LocationFault, Platform, UI_LOOKS, UI_OVERRIDE_VARIABLE,
    UI_STYLE_KEY, UiChoice, UiError, UiFallback, UiForcedBy, UiProbe, UiProviderFactory,
    UiProviderId, UiRegistry, UiSelection, UiSessionFacts, UiUnavailableReason, desktop_limits,
    is_qt_desktop, session_terms,
};
pub use toolkit::appearance::{EnvironmentAppearance, classify_color_scheme};
pub use toolkit::component::SpacingHighlight;
pub use toolkit::factory::ResponsiveFactory;
pub use toolkit::factory::ScreenReaderAnnouncer;
pub use toolkit::names::{ColorScheme, DefaultThemePalette, ThemePalette};
pub use toolkit::paint::{
    PointF, RectF, Rgba, VectorPainter, paint_area_miniature, paint_hud_card, paint_layout_preview,
    paint_mouse_diagram, paint_spacing_highlight, paint_spacing_preview,
    paint_spacing_preview_with_highlight,
};

/// Name of the `app.set-language` action.
///
/// It takes one string parameter, a locale tag (`gapplication action
/// app.tesseratiling.Tessera set-language "'pt-BR'"`), and switches the language of the
/// running session without a restart. It is owned here, next to the other
/// named actions, so the composition root never repeats the name.
pub const SET_LANGUAGE_ACTION: &str = "set-language";

/// D-Bus application id; it is also what makes the controller single-instance.
pub const APPLICATION_ID: &str = "app.tesseratiling.Tessera";

/// The product name. A brand constant, identical in every shipped locale, so
/// it stays out of the message catalog.
pub const APP_NAME: &str = "Tessera";

/// Named action that presents the preferences window.
pub const PREFERENCES_ACTION: &str = "preferences";

/// Named action that presents the preferences window on the permissions page
/// the page [`PERMISSIONS_PAGE`] names.
pub const PERMISSIONS_ACTION: &str = "preferences-permissions";

/// Named action that asks the system for the permission it withholds: one press, and no
/// window of Tessera opens. A provider registers it where the system has such a permission.
pub const ASK_PERMISSION_ACTION: &str = "ask-permission";

/// Named action that presents the preferences window on the About page with the
/// restore prompt open. The tray asks before it acts.
pub const RESET_LAYOUTS_ACTION: &str = "preferences-reset-layouts";

/// Named action a UI provider registers to rebuild its open preferences window after
/// the configuration was reloaded from disk (`SIGHUP`) or the connected monitors changed
/// (what the window lists and offers to move to). The controller runs it once a reload was
/// applied or a monitor was plugged in or out, and only when the provider registered it.
pub const PREFERENCES_RELOADED_ACTION: &str = "preferences-reloaded";

/// Named action a UI provider registers to tell an open preferences window that the session
/// changed under it (a window opened or closed on its own): the window's parts read a fresh
/// snapshot, as after one of its own commands, and nothing is rebuilt, so drafts and focus
/// stay. A provider without it is not asked.
pub const SESSION_CHANGED_ACTION: &str = "preferences-session-changed";

/// Page slug of the permissions page; it is not a `preferences::SectionId`.
pub const PERMISSIONS_PAGE: &str = "permissions";

/// Scalable SVG application icon shipped with Tessera.
pub const ICON_SVG: &str = include_str!("../assets/icons/app.tesseratiling.Tessera.svg");

/// Side in pixels of [`ICON_RGBA`]: the badge of a card at twice its size.
pub const ICON_RGBA_SIDE: u32 = 80;

/// [`ICON_SVG`] as straight alpha RGBA, for a toolkit that draws no SVG.
pub const ICON_RGBA: &[u8; (ICON_RGBA_SIDE * ICON_RGBA_SIDE * 4) as usize] =
    include_bytes!("../assets/icons/tessera-icon-80.rgba");

/// Icon name used by the preferences window.
pub const WINDOW_ICON_NAME: &str = "tessera-window";

pub mod working_set;
