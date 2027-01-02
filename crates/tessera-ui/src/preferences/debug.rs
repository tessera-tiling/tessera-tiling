// SPDX-License-Identifier: GPL-3.0-or-later
//! Redacted, paste-safe diagnostic report for the Debug tab.

use crate::preferences::{ArrangementChoice, PreferencesModel, ScopeChoice};
use tessera_core::conciliation::{Divergence, DivergenceKind, SettleOutcome};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_i18n::FluentArgs;
use tessera_i18n::{Localizer, workspace_name};

use super::sections::SnapshotState;

mod recovery;
mod report;

pub use recovery::{RESET_LAYOUTS_DONE_ID, ResetLayoutsConfirmation};
pub use report::{
    REPORT_LOCALE_PREFIX, REPORT_TILING_ENABLED_FIELD, REPORT_WINDOWS_FIELD, debug_short_report,
    debug_summary, layout_preview_slug,
};

/// Longest runtime identifier the report accepts.
const MAX_RUNTIME_TOKEN: usize = 64;

/// The backend of the session as closed codes: no prose, no path, no title.
///
/// A plain value the producer fills and the report renders.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BackendFacts {
    /// The opaque identifier the backend reports; core reads no meaning from it.
    pub id: String,
    /// Wired but not yet verified or supported: the report states it.
    pub experimental: bool,
    /// Each operation and the code of its availability (`native`, `integration`, `degraded`,
    /// `unavailable`), in the backend's operation order.
    #[serde(deserialize_with = "crate::preferences::wire::interned::name_second")]
    pub capabilities: Vec<(String, &'static str)>,
}

/// An event the adapter reports, independent of the operations it accepts.
pub(super) const MOUSE_RESIZE: &str = "mouse_resize";

/// The capability name under which the backend reports that the system ships its own
/// drag-to-tile organizer, which resizes a dropped window after Tessera placed it.
pub const NATIVE_DRAG_TILING: &str = "native_drag_tiling";

/// What a capability code says an operation is, the closed set the report prints. A code the
/// set does not know is [`Self::Unknown`] and counts as reachable: only a code that says
/// `unavailable` keeps the controls that need it disabled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapabilityState {
    /// The system offers it natively.
    Native,
    /// An integration offers it.
    Integration,
    /// It works with less than the full feature.
    Degraded,
    /// The backend cannot do it.
    Unavailable,
    /// A code the set does not know.
    Unknown,
}

impl CapabilityState {
    /// The state `code` names.
    pub fn from_code(code: &str) -> Self {
        match code {
            "native" => Self::Native,
            "integration" => Self::Integration,
            "degraded" => Self::Degraded,
            "unavailable" => Self::Unavailable,
            _ => Self::Unknown,
        }
    }

    /// Whether the operation the code describes is there.
    pub const fn is_available(self) -> bool {
        !matches!(self, Self::Unavailable)
    }
}

impl BackendFacts {
    /// The stable name and status shared by Preferences and both diagnostic reports.
    pub fn mouse_resize_capability(reported: bool) -> (String, &'static str) {
        (
            MOUSE_RESIZE.to_owned(),
            if reported { "native" } else { "unavailable" },
        )
    }

    /// Only an explicit event capability enables the resize switch.
    pub(crate) fn reports_mouse_resize(&self) -> bool {
        self.capabilities
            .iter()
            .any(|(name, code)| name == MOUSE_RESIZE && *code == "native")
    }

    /// Whether the backend reports the system's own drag-to-tile organizer
    /// ([`NATIVE_DRAG_TILING`]) as available.
    pub fn has_native_drag_tiling(&self) -> bool {
        self.capabilities.iter().any(|(name, code)| {
            name == NATIVE_DRAG_TILING && CapabilityState::from_code(code).is_available()
        })
    }
}

/// Facts only a live toolkit session can report, typed so none of them can carry
/// a window title or a filesystem path into the report.
///
/// The report is pasted into public bug trackers. A free-form `Vec<String>`
/// would let any producer smuggle a title or `/home/<user>/...` into it, so the
/// contract is the shape: a toolkit version and three identifier-like tokens.
/// A token must be a single word of letters, digits, `-`, `_`, `.` or `:`
/// (`:0`, `wayland-0`, `XFCE`, `ubuntu:GNOME`); anything else (spaces, `/`,
/// control characters, overlong values) is dropped instead of reported.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DebugRuntimeFacts {
    display: Option<String>,
    session_type: Option<String>,
    desktop: Option<String>,
    ui_provider: Option<String>,
    ui_fallback: Option<String>,
    #[serde(deserialize_with = "crate::preferences::wire::interned::name_first")]
    host: Vec<(&'static str, String)>,
}

impl DebugRuntimeFacts {
    /// Builds the facts, dropping every value that is not a plain identifier.
    pub fn new(display: Option<&str>, session_type: Option<&str>, desktop: Option<&str>) -> Self {
        Self {
            display: display.and_then(Self::token),
            session_type: session_type.and_then(Self::token),
            desktop: desktop.and_then(Self::token),
            ..Self::default()
        }
    }

    /// Adds the UI provider and the providers passed over before it: ids and
    /// the unused `TESSERA_UI` or `ui-style` value only, never the load errors (paths).
    pub fn with_ui_choice(mut self, choice: Option<&crate::UiChoice>) -> Self {
        let Some(choice) = choice else { return self };
        self.ui_provider = Self::token(choice.id.as_str());
        self.ui_fallback = choice.fallback.as_ref().and_then(|fallback| {
            // Only a plain token is shown, spelled as the user wrote it.
            let forced = fallback
                .forced
                .as_deref()
                .and_then(Self::token)
                .and_then(|_| fallback.forced_label());
            let parts: Vec<String> = forced
                .into_iter()
                .chain(fallback.reasons.iter().map(|(id, _)| id.to_string()))
                .collect();
            (!parts.is_empty()).then(|| parts.join("; "))
        });
        self
    }

    /// Adds one fact the host reports about itself (system version, architecture,
    /// permission grants, signature kind). Dropped unless it is a plain token, as the
    /// session variables are, so a path never reaches the pasted report.
    pub fn with_host_fact(mut self, key: &'static str, value: &str) -> Self {
        self.host
            .extend(Self::token(value).map(|value| (key, value)));
        self
    }

    /// Names the session where the environment supplied no valid value.
    pub fn or_session(mut self, session_type: &str, desktop: &str) -> Self {
        if self.session_type.is_none() {
            self.session_type = Self::token(session_type);
        }
        if self.desktop.is_none() {
            self.desktop = Self::token(desktop);
        }
        self
    }

    fn token(value: &str) -> Option<String> {
        let plain = !value.is_empty()
            && value.len() <= MAX_RUNTIME_TOKEN
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
        plain.then(|| value.to_owned())
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.extend(
            self.host
                .iter()
                .map(|(key, value)| format!("{key}: {value}")),
        );
        for (key, value) in [
            ("display", &self.display),
            ("xdg_session_type", &self.session_type),
            ("xdg_current_desktop", &self.desktop),
            ("ui-provider", &self.ui_provider),
            ("ui-provider-fallback", &self.ui_fallback),
        ] {
            if let Some(value) = value {
                lines.push(format!("{key}: {value}"));
            }
        }
        lines
    }
}

/// One divergence of the latest reconciliation, with the application of its window.
///
/// The Debug tab names the window by its id and, when the window publishes
/// one, by its application name, so the reader can tell which application
/// Tessera could not place.
///
/// A plain value the producer fills and the tab renders.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DivergenceRow {
    pub divergence: Divergence,
    /// The window's application name; `None` when the window publishes none.
    pub app: Option<String>,
}

/// One diagnostic the producer already mapped to a catalog id.
///
/// The producer owns the closed set of causes (observation stages, workspace
/// warnings) and maps each to an id with an exhaustive `match`; this crate
/// only localizes the id with its arguments. The copyable report derives its
/// stable code from the same id, so the two never drift apart.
///
/// A plain value; the mapping lives with the producer's enum.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DiagnosticRow {
    /// A `ui-debug-*` catalog id.
    pub message_id: tessera_i18n::Message,
    /// Fluent arguments of the message, in the order the report lists them.
    #[serde(deserialize_with = "crate::preferences::wire::interned::name_first")]
    pub args: Vec<(&'static str, String)>,
}

/// Typed facts of the running session that the Debug pane reports.
///
/// The producer fills structure, not prose: every field is a closed enum, a
/// number, or a row mapped to a catalog id, so the report never carries a
/// window title. Free-form values are percent-encoded before emission as a
/// safety net. Output identifiers are redacted at emission too.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DiagnosticSummary {
    pub layout: LayoutId,
    pub scope: ScopeChoice,
    pub arrangement: ArrangementChoice,
    pub main_pane_count: u32,
    pub main_pane_ratio: f64,
    pub outputs: Vec<String>,
    pub window_count: usize,
    /// The windows tiling manages (visible, on the active workspace); `window_count` counts every
    /// observed window.
    pub managed_window_count: usize,
    pub tiling_enabled: bool,
    pub divergences: Vec<DivergenceRow>,
    /// The geometry outcomes of the last tick. They explain a frame that was
    /// clamped, rejected or suppressed, so they are not divergences.
    pub geometry_outcomes: Vec<SettleOutcome>,
    /// Operations tiling needs that the selected backend does not expose. A
    /// non-empty list means tiling is off and the session runs in diagnostic
    /// mode; it is not an observation failure.
    pub missing_operations: Vec<DiagnosticRow>,
    pub observation_failures: Vec<DiagnosticRow>,
    pub workspace_layout_warnings: Vec<DiagnosticRow>,
    pub workspace_assignment_diagnostics: Vec<DiagnosticRow>,
    /// Configuration the session loaded but cannot honor, such as a rule
    /// selector its backend never fills.
    pub config_warnings: Vec<DiagnosticRow>,
}

#[cfg(test)]
impl DiagnosticSummary {
    /// A quiet one-window session, for tests that spell out only the field they exercise.
    pub fn sample() -> Self {
        Self {
            layout: LayoutId::Tall,
            scope: ScopeChoice::AllOutputs,
            arrangement: ArrangementChoice::Shared,
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            outputs: Vec::new(),
            window_count: 1,
            managed_window_count: 1,
            tiling_enabled: true,
            divergences: Vec::new(),
            geometry_outcomes: Vec::new(),
            missing_operations: Vec::new(),
            observation_failures: Vec::new(),
            workspace_layout_warnings: Vec::new(),
            workspace_assignment_diagnostics: Vec::new(),
            config_warnings: Vec::new(),
        }
    }
}

/// The catalog id of one divergence kind.
pub fn divergence_message(kind: &DivergenceKind) -> tessera_i18n::Message {
    match kind {
        DivergenceKind::FrameMismatch { .. } => {
            tessera_i18n::ids::UI_DEBUG_DIVERGENCE_FRAME_MISMATCH
        }
        DivergenceKind::StillMapped => tessera_i18n::ids::UI_DEBUG_DIVERGENCE_STILL_MAPPED,
        DivergenceKind::WrongWorkspace { .. } => {
            tessera_i18n::ids::UI_DEBUG_DIVERGENCE_WRONG_WORKSPACE
        }
        DivergenceKind::Missing => tessera_i18n::ids::UI_DEBUG_DIVERGENCE_MISSING,
    }
}

/// The one spelling of a window id (`0x%08x`): `tessera debug windows` and
/// `tessera debug apps` print it, and every diagnostic that names a window
/// uses it.
pub fn window_code(window: WindowId) -> String {
    format!("{:#010x}", window.raw())
}

/// A frame in the X geometry notation, `WIDTHxHEIGHT+X+Y`, as the Debug tab,
/// the copyable report and the HUD show it.
pub fn rect_code(rect: Rect) -> String {
    format!(
        "{}x{}{:+}{:+}",
        rect.width(),
        rect.height(),
        rect.x(),
        rect.y()
    )
}

/// The localized sentence the Debug tab shows for one divergence.
pub fn divergence_text(row: &DivergenceRow, localizer: &Localizer) -> String {
    let divergence = &row.divergence;
    let mut args = FluentArgs::new();
    args.set("window", window_code(divergence.window));
    // The catalog places the class, when there is one, and words the count.
    args.set("named", if row.app.is_some() { "true" } else { "false" });
    args.set("app", row.app.as_deref().unwrap_or_default());
    args.set("attempts", divergence.attempts);
    args.set(
        "exhausted",
        if divergence.exhausted {
            "true"
        } else {
            "false"
        },
    );
    match divergence.kind {
        DivergenceKind::FrameMismatch {
            requested,
            observed,
        } => {
            args.set("requested", rect_code(requested));
            args.set("observed", rect_code(observed));
        }
        DivergenceKind::WrongWorkspace { expected, observed } => {
            args.set(
                "expected",
                workspace_name(localizer, expected.raw().saturating_add(1)),
            );
            args.set(
                "observed",
                workspace_name(localizer, observed.raw().saturating_add(1)),
            );
        }
        DivergenceKind::StillMapped | DivergenceKind::Missing => {}
    }
    localizer.text_with(divergence_message(&divergence.kind).as_str(), &args)
}

/// The localized sentence the Debug tab shows for one diagnostic row.
pub fn diagnostic_text(row: &DiagnosticRow, localizer: &Localizer) -> String {
    localizer.text_with_pairs(row.message_id.as_str(), &row.args)
}

/// Classifies the typed snapshot: present means collected, absent means the
/// session has not reported one yet.
pub fn diagnostic_snapshot_state(summary: Option<&DiagnosticSummary>) -> SnapshotState {
    if summary.is_some() {
        SnapshotState::Collected
    } else {
        SnapshotState::Missing
    }
}

/// A capability this system does not offer, for the diagnostics page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HiddenControlRow {
    /// Ids of the controls this capability hides.
    pub ids: Vec<String>,
    /// Label of the capability, or the id of a control the table does not know.
    pub title: String,
    /// Why the system does not offer it; different reasons for the same capability, joined by `" "`.
    pub reason: String,
}

/// Localized title of a hidden control's row: the label of the capability it
/// belongs to. A control that is not a capability (for example, the one that would
/// cover the menu bar) has no row: `None`.
fn hidden_control_title(id: &str, localizer: &Localizer) -> Option<String> {
    use super::edit::ControlId;
    let label_id = match id {
        "workspaces.assignments" => "ui-about-cap-areas",
        "rules.click-picker" => "ui-about-cap-click-pick",
        _ => match ControlId::parse(id) {
            Some(ControlId::NotifyNewVersion | ControlId::CheckNewVersion) => {
                "ui-section-application-updates"
            }
            Some(
                ControlId::FollowThrown
                | ControlId::WorkspaceAutoBackAndForth
                | ControlId::PerWorkspaceLayouts
                | ControlId::LayoutHudSpace,
            ) => "ui-about-cap-areas",
            Some(ControlId::McpEnabled | ControlId::McpMode) => "ui-about-cap-mcp-bridge",
            Some(_) => return None,
            None => return Some(id.to_owned()),
        },
    };
    Some(localizer.text(label_id))
}

/// One row per capability: controls of the same capability become one row; a
/// control that is not a capability does not appear.
pub fn hidden_controls(model: &PreferencesModel, localizer: &Localizer) -> Vec<HiddenControlRow> {
    let mut rows: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    for (id, reason) in &model.general.unavailable {
        let reason = if reason.is_empty() {
            localizer.text("ui-about-hidden-reason-generic")
        } else {
            reason.clone()
        };
        let Some(title) = hidden_control_title(id, localizer) else {
            continue;
        };
        match rows
            .iter_mut()
            .find(|(row_title, _, _)| *row_title == title)
        {
            Some((_, ids, reasons)) => {
                ids.push(id.clone());
                if !reasons.contains(&reason) {
                    reasons.push(reason);
                }
            }
            None => rows.push((title, vec![id.clone()], vec![reason])),
        }
    }
    rows.into_iter()
        .map(|(title, ids, reasons)| HiddenControlRow {
            ids,
            title,
            reason: reasons.join(" "),
        })
        .collect()
}

/// How many area rules are saved but cannot act (0 when areas exist or there are no rules).
pub fn area_rules_without_effect(model: &PreferencesModel) -> usize {
    if model
        .general
        .unavailable
        .contains_key("workspaces.assignments")
    {
        model
            .workspace_assignment_rows
            .iter()
            .filter(|row| row.destination.monitor == tessera_core::DestinationMonitor::Any)
            .count()
    } else {
        0
    }
}
