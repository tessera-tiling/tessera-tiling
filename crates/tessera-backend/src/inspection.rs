// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend-neutral inspection model and facet.
//!
//! The diagnostic dumps (`debug windows`, `debug apps`, `--debug-info`) read
//! the window system without managing it. The model lives here so every
//! backend can supply the same facts, and the JSON keys stay stable technical
//! identifiers: bug reports and scripts must see the same keys in every
//! locale.
//!
//! Nothing in this module talks to a window manager: an adapter fills the
//! model from whatever its platform offers.

use std::collections::HashSet;
use std::hash::BuildHasher;

use crate::facets::{FrameExtents, OutputInfo};
use crate::registry::{BackendError, BackendSlug};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::WorkspaceId;
use tessera_core::observed::{Observed, WindowMembership};
use tessera_core::rules::{UnmanagedReason, WindowKind, WindowRuleSet};

pub use tessera_core::inspection::{AppDebugInfo, UNKNOWN_APP};
pub use tessera_core::text::REDACTED_TITLE;

/// Prefers the foreground window's known desktop, then the first desktop in inventory order.
/// A pinned window names no desktop.
pub fn observed_desktop<W: PartialEq, D>(
    foreground: Option<W>,
    windows: impl IntoIterator<Item = (W, Option<D>)>,
) -> Option<D> {
    let mut first = None;
    let mut foreground = foreground;
    for (window, desktop) in windows {
        if foreground.as_ref() == Some(&window) {
            if desktop.is_some() {
                return desktop;
            }
            foreground = None;
        }
        if first.is_none() {
            first = desktop;
        }
    }
    first
}

/// Allocate stable workspace IDs in native key order, independent of inventory order.
pub fn desktop_registration_order<K: Ord>(keys: impl IntoIterator<Item = K>) -> Vec<K> {
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_unstable();
    keys
}

/// A desktop with no known windows leaves the inventory unless it is active.
pub fn keep_discovered_desktop<T: PartialEq>(listed: bool, workspace: T, active: T) -> bool {
    listed || workspace == active
}

/// A desktop can be active before any listed window names it.
pub fn known_or_active_workspaces(
    known: impl IntoIterator<Item = WorkspaceId>,
    active: WorkspaceId,
) -> Vec<WorkspaceId> {
    let mut workspaces: Vec<_> = known.into_iter().collect();
    if workspaces.is_empty() {
        workspaces.push(active);
    }
    workspaces
}

/// Prefer the application description, its product name, then the executable name.
pub fn resource_application_name<'a>(
    description: Option<&'a str>,
    product: Option<&'a str>,
    executable: Option<&'a str>,
) -> Option<&'a str> {
    [description, product, executable]
        .into_iter()
        .flatten()
        .find(|name| !name.trim().is_empty())
}

/// Prefer the published display name, then the EDID label, then the device name.
pub fn observed_display_name(
    friendly: Option<&str>,
    identity: Option<&crate::EdidIdentity>,
    device: &str,
) -> String {
    friendly.map_or_else(
        || crate::EdidIdentity::name_on_screen(identity, device),
        str::to_owned,
    )
}

/// An owned popup is a dialog even when it asks for a taskbar button.
pub const fn owned_popup_window_type(owned: bool, popup: bool) -> crate::facets::WindowType {
    if owned && popup {
        crate::facets::WindowType::Dialog
    } else {
        crate::facets::WindowType::Normal
    }
}

/// The NT build number distinguishes the current Windows desktop releases.
pub const fn windows_desktop_major(build: u32) -> u32 {
    if build >= 22_000 { 11 } else { 10 }
}

/// Whether two observed frames can identify the same window after coordinate rounding.
#[must_use]
pub fn matching_observed_frames(a: Rect, b: Rect) -> bool {
    a.x().abs_diff(b.x()) <= 2
        && a.y().abs_diff(b.y()) <= 2
        && a.width().abs_diff(b.width()) <= 2
        && a.height().abs_diff(b.height()) <= 2
}

/// Selects a picked window only when exactly one observed title, class and frame match.
pub fn unique_picked_window<'a>(
    title: &str,
    class: &str,
    frame: Rect,
    candidates: impl IntoIterator<Item = (WindowId, &'a str, &'a str, Option<Rect>)>,
) -> Option<WindowId> {
    let mut matches =
        candidates
            .into_iter()
            .filter(|(_, candidate_title, candidate_class, candidate_frame)| {
                *candidate_title == title
                    && *candidate_class == class
                    && *candidate_frame == Some(frame)
            });
    let (only, _, _, _) = matches.next()?;
    matches.next().is_none().then_some(only)
}

/// Whether native facts describe a window that can confirm a pick.
#[must_use]
pub fn eligible_pick_target(is_window: bool, is_panel: bool, kind: Option<WindowKind>) -> bool {
    is_window && !is_panel && kind.is_some()
}

/// Returns whether to start a selector, or `None` when a pick is already running.
#[must_use]
pub const fn begin_pick_selector(pick_running: bool, selector_open: bool) -> Option<bool> {
    if pick_running {
        None
    } else {
        Some(!selector_open)
    }
}

/// Black foreground and white background for a monochrome pick cursor.
pub const PICK_CROSSHAIR_COLORS: [[u16; 3]; 2] = [[0; 3], [u16::MAX; 3]];

/// One client window as `tessera debug windows` reports it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowDebugInfo {
    /// Platform window id of the client window.
    pub id: u64,
    /// Window title, or [`REDACTED_TITLE`] after redaction.
    pub title: String,
    /// Application class, falling back to the instance.
    pub app_name: String,
    /// Application instance, empty when the client publishes none.
    /// Unlike [`Self::app_name`] it never falls back to
    /// the class.
    pub application_instance: String,
    /// Outer frame (client plus decorations) in screen-root coordinates.
    pub frame: Rect,
    /// The window manager's decoration sizes around the client, as
    /// [`WindowInfo::extents`](crate::WindowInfo::extents) has them: `None`
    /// when they are unknown (the property is absent or malformed), which is
    /// not `Some` of zeros, an undecorated window. When they are unknown,
    /// [`Self::frame`] leaves the decorations out.
    pub frame_extents: Option<FrameExtents>,
    /// Whether Tessera would tile this window (docks, splash screens,
    /// dialogs, transient, modal, and fixed-size clients are unmanaged).
    pub is_managed: bool,
    /// Why the core evaluator leaves the window alone; `None` exactly when
    /// [`Self::is_managed`]. A machine-readable code, not user-facing text:
    /// any presentation of it must be localized through `tessera-i18n`.
    pub unmanaged_reason: Option<UnmanagedReason>,
    /// The window's placement class with the window rules applied at the size
    /// the inspection reads now. The running controller judges
    /// `float-small-windows` by the size a window has on its own, before
    /// Tessera tiled it, which an inspection has no memory of: a window Tessera
    /// tiled below `small-window-size` reads as floating here and is still tiled.
    pub placement: tessera_core::rules::WindowPlacementClass,
    /// Whether the platform reports this window as fullscreen. The badge
    /// projecting the window reads this first: a fullscreen window lives on
    /// its own Space and is never floating, whatever its placement class
    /// says. `Unknown` keeps the previous behavior.
    pub fullscreen: tessera_core::observed::Observed<bool>,
    /// The process that owns the window, as its client published it
    /// (a process id property); `None` when it published none.
    pub pid: Option<u32>,
}

impl WindowDebugInfo {
    /// Replaces the title with [`REDACTED_TITLE`] when `redact` is set.
    pub fn apply_redaction(&mut self, redact: bool) {
        if redact {
            self.title = REDACTED_TITLE.to_owned();
        }
    }
}

/// One physical output.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorDebugInfo {
    pub name: String,
    pub primary: bool,
    pub frame: Rect,
}

/// Session facts for `tessera --debug-info`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EnvironmentDebugInfo {
    /// Window manager name, as the supporting window manager check reports it.
    pub window_manager: Option<String>,
    pub current_desktop: Option<u32>,
    pub desktop_count: u32,
    pub desktop_names: Vec<String>,
    pub active_window: Option<u64>,
    /// Adapter-specific facts keyed by stable technical identifiers.
    pub details: Vec<(String, String)>,
    pub monitors: Vec<MonitorDebugInfo>,
}

/// Which windows an inspection lists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectionScope {
    /// Only windows Tessera would tile.
    ManagedOnly,
    /// Every client window, managed or not.
    All,
}

impl InspectionScope {
    /// Whether unmanaged windows are listed.
    pub fn includes_unmanaged(self) -> bool {
        self == Self::All
    }
}

/// Whether an inspection keeps window titles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleVisibility {
    /// Titles are replaced by [`REDACTED_TITLE`].
    Redacted,
    /// Titles are reported as the client published them.
    Visible,
}

impl TitleVisibility {
    /// Whether titles are replaced by [`REDACTED_TITLE`].
    pub fn is_redacted(self) -> bool {
        self == Self::Redacted
    }
}

/// What a window inspection lists and how it reports titles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InspectionRequest {
    pub scope: InspectionScope,
    pub titles: TitleVisibility,
}

/// Read-only inspection of the window system.
///
/// An adapter that cannot inspect does not implement this facet: the session
/// then reports the operation as unsupported instead of returning an empty
/// inventory that reads like a healthy, empty session.
pub trait InspectionFacet {
    /// Every client window, managed or not.
    fn windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError>;

    /// The windows of `windows` grouped by application.
    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError>;

    /// The window manager, the desktops, and the physical outputs.
    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError>;
}

/// Maximum desktop count a platform property may claim before it is rejected as malformed.
pub const MAX_DESKTOPS: u32 = 4096;

/// Raw per-window facts read from a platform before rule evaluation and title redaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawInspectedWindow {
    /// Platform window id of the client window.
    pub id: u64,
    /// Raw window title before redaction.
    pub title: String,
    /// Application class (or bundle id / app id), empty when the client publishes none.
    pub application_class: String,
    /// Application instance, empty when the client publishes none.
    pub application_instance: String,
    /// Outer frame in screen-root coordinates.
    pub frame: Rect,
    /// Decoration extents around the client, when known.
    pub frame_extents: Option<FrameExtents>,
    /// Owning process id, when published.
    pub pid: Option<u32>,
    /// Core window snapshot used to evaluate floating rules (`should_float_with_title`).
    pub snapshot: tessera_core::observed::Window,
    /// Recognized window kind before transient fallback, or `None` for an unknown role.
    pub kind: Option<WindowKind>,
    /// Window traits for `managed_verdict`.
    pub traits: tessera_core::rules::WindowTraits,
}

/// Resolves the inspected display label: the application class, falling back to instance when empty.
#[must_use]
pub fn resolved_application_name(application_class: &str, application_instance: &str) -> String {
    if application_class.is_empty() {
        application_instance.to_owned()
    } else {
        application_class.to_owned()
    }
}

/// Resolves the effective window kind from an optional role and transient relation.
#[must_use]
pub const fn inspected_window_kind(kind: Option<WindowKind>, transient: bool) -> WindowKind {
    match kind {
        Some(WindowKind::Standard) if transient => WindowKind::Dialog,
        Some(known) => known,
        None => WindowKind::SystemSurface,
    }
}

/// Sorts enumerated outputs in ascending [`OutputId`](crate::OutputId) order.
pub fn sort_outputs_by_id(outputs: &mut [OutputInfo]) {
    outputs.sort_by_key(|info| info.output);
}

/// Whether an inspection/scan saw at least one foreign application and every foreign application
/// failed its window-list read.
#[must_use]
pub fn every_foreign_app_unlisted<S: BuildHasher>(
    foreign: &HashSet<u32, S>,
    unlisted: &HashSet<u32, S>,
) -> bool {
    !foreign.is_empty() && foreign.is_subset(unlisted)
}

/// Whether a window counts as resizable: its size is settable or its zoom button is enabled.
#[must_use]
pub const fn window_is_resizable(size_settable: bool, zoom_button_enabled: bool) -> bool {
    size_settable || zoom_button_enabled
}

/// Selects the client list for window inventory, preferring stacking order when present and
/// non-empty and falling back to `fallback` otherwise.
pub fn select_client_list<F>(
    stacking: Option<Vec<WindowId>>,
    fallback: F,
) -> Result<Vec<WindowId>, BackendError>
where
    F: FnOnce() -> Result<Vec<WindowId>, BackendError>,
{
    match stacking {
        Some(clients) if !clients.is_empty() => Ok(clients),
        _ => fallback(),
    }
}

/// Drops a single client with a malformed property from inventory while propagating any other fault.
pub fn skip_malformed_window<T>(
    slug: BackendSlug,
    window: WindowId,
    result: Result<Option<T>, BackendError>,
) -> Result<Option<T>, BackendError> {
    match result {
        Err(BackendError::Malformed { property, detail }) => {
            crate::trace::log_event_detail(
                slug,
                &format_args!(
                    "malformed property; window skipped window={} property={} detail={}",
                    window.raw(),
                    property,
                    detail
                ),
            );
            Ok(None)
        }
        other => other,
    }
}

/// Resolves a missing desktop index to `active`.
#[must_use]
pub const fn resolve_window_workspace(desktop: Option<u32>, active: u32) -> u32 {
    match desktop {
        Some(index) => index,
        None => active,
    }
}

/// Resolves window workspace membership, treating a missing desktop as known membership of `active`.
#[must_use]
pub fn window_membership_or_active(
    desktop: Option<u32>,
    all_desktops: bool,
    active: u32,
) -> WindowMembership {
    let listed = [WorkspaceId::new(resolve_window_workspace(desktop, active))];
    WindowMembership::from_native(Observed::Known(&listed), Observed::Known(all_desktops))
}

/// Validates a reported desktop count against [`MAX_DESKTOPS`], defaulting an absent value to 1.
pub fn validated_desktop_count(reported: Option<u32>, property: &str) -> Result<u32, BackendError> {
    match reported {
        None => Ok(1),
        Some(count) if count > MAX_DESKTOPS => Err(BackendError::malformed(
            property,
            format!("{count} desktops is above the limit of {MAX_DESKTOPS}"),
        )),
        Some(count) => Ok(count),
    }
}

/// Evaluates management and floating rules on `raw` and applies `request` scope and title
/// redaction uniformly. Returns `None` when `request.scope` excludes unmanaged windows.
#[must_use]
pub fn evaluate_inspected_window(
    raw: RawInspectedWindow,
    request: InspectionRequest,
    rules: &WindowRuleSet,
) -> Option<WindowDebugInfo> {
    let kind = inspected_window_kind(raw.kind, raw.snapshot.observed.parent.is_transient());
    let verdict = tessera_core::rules::managed_verdict(kind, raw.traits);
    let is_managed = verdict.is_managed();
    if !is_managed && !request.scope.includes_unmanaged() {
        return None;
    }
    let placement =
        tessera_core::rules::placement_class_under_rules(&raw.snapshot, rules, Some(&raw.title));
    let app_name = resolved_application_name(&raw.application_class, &raw.application_instance);
    let mut info = WindowDebugInfo {
        id: raw.id,
        title: raw.title,
        app_name,
        application_instance: raw.application_instance,
        frame: raw.frame,
        frame_extents: raw.frame_extents,
        is_managed,
        unmanaged_reason: verdict.unmanaged_reason(),
        placement,
        fullscreen: raw.snapshot.observed.fullscreen,
        pid: raw.pid,
    };
    info.apply_redaction(request.titles.is_redacted());
    Some(info)
}

/// Platform-neutral source of raw inspected windows and environment facts.
///
/// Adapters implementing [`RawInspectionSource`] get uniform management/floating rule
/// evaluation, scope filtering, and title redaction via [`evaluate_inspected_window`].
pub trait RawInspectionSource {
    /// Lists raw client windows before rule evaluation and title redaction.
    fn raw_windows(&self) -> Result<Vec<RawInspectedWindow>, BackendError>;

    /// Reads the environment summary for `tessera --debug-info`.
    fn raw_environment(&self) -> Result<EnvironmentDebugInfo, BackendError>;

    /// Evaluates raw windows against `request` and `rules`.
    fn evaluate_windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Ok(self
            .raw_windows()?
            .into_iter()
            .filter_map(|raw| evaluate_inspected_window(raw, request, rules))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::WindowDebugInfo;
    use crate::facets::FrameExtents;
    use tessera_core::geometry::Rect;
    use tessera_core::rules::UnmanagedReason;

    /// The report model stays vendor-neutral: no field name or Debug text carries a
    /// window manager or operating system name.
    #[test]
    fn window_debug_info_names_no_window_manager_or_os() {
        let info = WindowDebugInfo {
            id: 1,
            title: "title".to_owned(),
            app_name: "com.example.App".to_owned(),
            application_instance: "instance".to_owned(),
            frame: Rect::new(0, 0, 1, 1).unwrap(),
            frame_extents: Some(FrameExtents::new(1, 1, 1, 1)),
            is_managed: false,
            unmanaged_reason: Some(UnmanagedReason::Modal),
            placement: tessera_core::rules::WindowPlacementClass::Tiled,
            fullscreen: tessera_core::observed::Observed::Unknown(
                tessera_core::observed::Unobserved::Unread,
            ),
            pid: Some(1),
        };
        let text = format!("{info:#?}").to_lowercase();
        assert!(info.unmanaged_reason.is_some(), "every field is rendered");
        for name in ["kwin", "gnome", "mutter", "windows", "macos", "x11"] {
            assert!(!text.contains(name), "`{name}` in {text}");
        }
    }

    #[test]
    fn evaluate_inspected_window_checks_title_rules_before_redacting_and_filters_scope() {
        use super::{
            EnvironmentDebugInfo, InspectionRequest, InspectionScope, REDACTED_TITLE,
            RawInspectedWindow, RawInspectionSource, TitleVisibility, evaluate_inspected_window,
        };
        use crate::registry::BackendError;
        use tessera_core::layout::WindowId;
        use tessera_core::model::{OutputId, WorkspaceId};
        use tessera_core::observed::Window as ObservedWindow;
        use tessera_core::rules::{WindowKind, WindowRule, WindowRuleSet, WindowTraits};

        let frame = Rect::new(0, 0, 800, 600).unwrap();
        let make_raw = |id: u64, title: &str, kind: Option<WindowKind>| {
            let mut snapshot =
                ObservedWindow::new(WindowId::new(id), OutputId::new(1), WorkspaceId::new(0));
            snapshot.observed.frame = Some(frame);
            snapshot.observed.client = Some(frame);
            snapshot.observed.identity.class = "com.example.App".into();
            RawInspectedWindow {
                id,
                title: title.to_owned(),
                application_class: "com.example.App".to_owned(),
                application_instance: "app".to_owned(),
                frame,
                frame_extents: None,
                pid: Some(42),
                snapshot,
                kind,
                traits: WindowTraits::default(),
            }
        };

        let rules = WindowRuleSet {
            floating_rules: vec![WindowRule::with_titles(
                "com.example.App",
                vec!["Preferences"],
            )],
            floating_is_blacklist: true,
            ..WindowRuleSet::default()
        };

        let evaluated = evaluate_inspected_window(
            make_raw(1, "Preferences", Some(WindowKind::Standard)),
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Redacted,
            },
            &rules,
        )
        .expect("managed window included");
        assert!(evaluated.is_managed);
        assert_eq!(
            evaluated.placement,
            tessera_core::rules::WindowPlacementClass::Floating
        );
        assert_eq!(evaluated.title, REDACTED_TITLE);

        assert!(
            evaluate_inspected_window(
                make_raw(2, "Panel", Some(WindowKind::SystemSurface)),
                InspectionRequest {
                    scope: InspectionScope::ManagedOnly,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .is_none()
        );

        struct FakeSource(Vec<RawInspectedWindow>);
        impl RawInspectionSource for FakeSource {
            fn raw_windows(&self) -> Result<Vec<RawInspectedWindow>, BackendError> {
                Ok(self.0.clone())
            }
            fn raw_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
                Ok(EnvironmentDebugInfo::default())
            }
        }

        let source = FakeSource(vec![
            make_raw(1, "Preferences", Some(WindowKind::Standard)),
            make_raw(2, "Panel", Some(WindowKind::SystemSurface)),
        ]);
        let all = source
            .evaluate_windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("evaluate_windows");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].title, "Preferences");
        assert!(!all[1].is_managed);
    }
}
