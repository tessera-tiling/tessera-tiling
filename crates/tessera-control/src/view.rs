// SPDX-License-Identifier: GPL-3.0-or-later
//! The wire shapes of the read answers: [`WindowView`] carries no title and
//! [`TitlePatterns`] can only serialize as [`REDACTED`] entries.

use serde::Serialize;
use tessera_core::layout::{LayoutId, SmartGapsMode, WindowId};
use tessera_core::model::{OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StateView {
    pub workspace: u32,
    pub scope: String,
    /// The native layout key, or the key of the custom layout while one owns the arrangement.
    pub layout: String,
    pub main_ratio: f64,
    pub tiling_enabled: bool,
    pub window_count: usize,
    pub zoomed_window: Option<u64>,
    pub scratchpad_window: Option<u64>,
    pub scratchpad_visible: bool,
    pub presentation_mode: bool,
    pub smart_gaps: String,
    /// The layout of every tiled monitor; `layout` and `main_ratio` name only the one a layout
    /// command changes.
    pub outputs: Vec<OutputLayoutView>,
}

/// The layout one monitor shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputLayoutView {
    pub id: u32,
    /// The native layout key, or the key of the custom layout that arranges the monitor.
    pub layout: String,
    pub main_ratio: f64,
    pub main_pane_count: usize,
}

impl OutputLayoutView {
    fn new(state: &Session, output: OutputId) -> Self {
        let in_force = state.effective(Some(output));
        Self {
            id: output.raw(),
            layout: layout_key(state, Some(output), in_force.layout()).to_owned(),
            main_ratio: in_force.options.main_pane_ratio,
            main_pane_count: in_force.options.main_pane_count,
        }
    }
}

/// The key of the custom layout `output` has, else the one of `native`.
fn layout_key(state: &Session, output: Option<OutputId>, native: LayoutId) -> &str {
    state
        .custom_layout_key(output)
        .unwrap_or_else(|| native.key())
}

impl StateView {
    /// Builds a [`StateView`] from the core [`Session`], including the active
    /// native or custom layout choice.
    pub fn new(state: &Session) -> Self {
        let in_force = state.effective(state.command_output());
        Self {
            workspace: state.workspace.raw(),
            scope: match state.policy.scope {
                TilingScope::AllOutputs => "all_outputs".into(),
                TilingScope::Output(output) => format!("output:{}", output.raw()),
            },
            layout: layout_key(state, state.command_output(), in_force.layout()).to_owned(),
            main_ratio: in_force.options.main_pane_ratio,
            tiling_enabled: state.policy.tiling_enabled,
            window_count: state.windows.len(),
            zoomed_window: state.zoomed_window.map(WindowId::raw),
            scratchpad_window: state.scratchpad_window.map(WindowId::raw),
            scratchpad_visible: state.scratchpad_visible,
            presentation_mode: state.presentation_mode,
            smart_gaps: match state.policy.smart_gaps {
                SmartGapsMode::Off => "off",
                SmartGapsMode::SingleTiled => "single-tiled",
                SmartGapsMode::SingleOrZoomed => "single-or-zoomed",
            }
            .to_owned(),
            outputs: state
                .tiled_outputs()
                .into_iter()
                .map(|output| OutputLayoutView::new(state, output))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PresetView {
    pub name: String,
    pub layout: String,
    pub main_pane_ratio: f64,
    pub main_pane_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One window as the agent sees it. There is deliberately no title field:
/// titles are not in `WindowIdentity` and are never exposed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowView {
    pub id: u64,
    pub class: Option<String>,
    pub instance: Option<String>,
    pub output: u32,
    pub workspace: u32,
    pub floating: bool,
    pub sticky: bool,
    pub minimized: bool,
    /// On another Space of the session (macOS): not minimized, but not on screen here;
    /// `frame` is stale.
    pub off_space: bool,
    pub fullscreen: bool,
    pub frame: Option<Frame>,
}

impl From<&Window> for WindowView {
    fn from(window: &Window) -> Self {
        // Class and instance are set by any X client: dropped of control/bidi
        // characters and cut, they reach the agent as data, never as a prompt.
        let label = |text: &str| {
            let clean = sanitize_text(text, WINDOW_LABEL_MAX_CHARS);
            (!clean.is_empty()).then_some(clean)
        };
        Self {
            id: window.id().raw(),
            class: label(&window.observed.identity.class),
            instance: label(&window.observed.identity.instance),
            output: window.output().raw(),
            workspace: window
                .observed
                .membership
                .workspace_or(WorkspaceId::new(0))
                .raw(),
            floating: window.is_floating(),
            sticky: window.is_sticky(),
            minimized: window.observed.minimized.is_known_true(),
            off_space: window.observed.off_space.is_known_true(),
            fullscreen: window.observed.fullscreen.is_known_true(),
            frame: window.observed.frame.map(|rect| Frame {
                x: rect.x(),
                y: rect.y(),
                width: rect.width(),
                height: rect.height(),
            }),
        }
    }
}

impl WindowView {
    pub(super) fn in_session(state: &Session, window: &Window) -> Self {
        let mut view = Self::from(window);
        view.minimized = state.effective_minimized(window).is_known_true();
        view.workspace = state
            .effective_membership(window)
            .workspace_or(state.workspace)
            .raw();
        view
    }
}

/// What a redacted window-title pattern reads as on the wire.
pub const REDACTED: &str = "<redacted>";

/// How many title patterns a rule has. The patterns can hold what a user typed
/// or read, so the type does not keep them: it can only serialize as that many
/// [`REDACTED`] entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitlePatterns(usize);

impl TitlePatterns {
    pub fn redacting(patterns: &[String]) -> Self {
        Self(patterns.len())
    }
}

impl Serialize for TitlePatterns {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(std::iter::repeat_n(REDACTED, self.0))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FloatingRuleView {
    pub id: String,
    pub window_titles: TitlePatterns,
}

/// The rules answer. Title-free by construction: [`TitlePatterns`] is the only
/// way a rule's titles reach it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RulesView {
    pub floating_is_blacklist: bool,
    pub floating: Vec<FloatingRuleView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub monitor_assignments: Vec<MonitorAssignmentView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonitorAssignmentView {
    pub id: String,
    pub enabled: bool,
    pub window_titles: TitlePatterns,
    /// None keeps the current workspace.
    pub workspace: Option<u32>,
    pub monitor: String,
    pub monitor_status: MonitorStatus,
    pub workspace_status: WorkspaceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorStatus {
    Connected,
    Disconnected,
    Ambiguous,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceStatus {
    Current,
    Available,
    Missing,
    Unsupported,
    MonitorSpansWorkspaces,
}
