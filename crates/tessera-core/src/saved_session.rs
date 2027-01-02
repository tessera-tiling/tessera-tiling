// SPDX-License-Identifier: GPL-3.0-or-later
//! Saved window sessions: a named snapshot of which applications sit where, the
//! matcher that pairs saved entries with open windows, and the restore planner.
//!
//! A saved session holds an application identity and a placement per window. It
//! never holds a title, a process id, a command line or a path.

mod launcher;
mod matcher;
mod planner;
mod run;

use serde::{Deserialize, Serialize};

pub use launcher::{LaunchError, LaunchHandle, Launcher, Resolution, UnsupportedLauncher};
pub use matcher::{OpenWindow, match_windows};
pub use planner::{EntryPlan, PlacementStep, plan_entry};
pub use run::{APP_WINDOW_TIMEOUT, RESTORE_TIMEOUT, RestoreRun};

use crate::geometry::Rect;
use crate::model::{IdentityField, OutputKey, Session};
use crate::observed::Window;

/// The format version written into every saved session. Version 1 has the fields of version 2, but
/// it can hold parts of the desktop as windows.
pub const SESSION_FORMAT_VERSION: u32 = 2;

const NAME_MAX_LEN: usize = 64;
/// Relative coordinates are in this many parts of the work area.
const RELATIVE_UNITS: i64 = 10_000;

/// A session name: 1 to 64 characters from `a-z`, `0-9` and `-`, safe as a file stem.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SessionName(String);

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid session name {0:?}")]
pub struct SessionNameError(pub String);

impl SessionName {
    pub fn new(name: impl Into<String>) -> Result<Self, SessionNameError> {
        let name = name.into();
        let valid = (1..=NAME_MAX_LEN).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if valid {
            Ok(Self(name))
        } else {
            Err(SessionNameError(name))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SessionName {
    type Error = SessionNameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<SessionName> for String {
    fn from(name: SessionName) -> Self {
        name.0
    }
}

/// A named snapshot of application placements.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SavedSession {
    pub version: u32,
    pub name: SessionName,
    pub saved_at_unix: u64,
    pub entries: Vec<SessionEntry>,
}

/// One saved window: which application, and where it sat.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SessionEntry {
    pub app: AppKey,
    /// A glob the window title must match; only ever written by the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_pattern: Option<String>,
    pub output: OutputKey,
    /// Absent when the backend cannot move windows between workspaces, or for a
    /// window on every workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspacePlacement>,
    pub slot: SlotPlacement,
    #[serde(default)]
    pub state: WindowStateFlags,
}

/// The identity value an application reports in the field its backend fills.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct AppKey {
    pub field: IdentityField,
    pub value: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkspacePlacement {
    pub index: u32,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotPlacement {
    /// Position among the tiled windows of the area, from the first.
    Tiled { order: u16 },
    /// `None` when the frame or the work area was unknown at capture.
    Floating { frame: Option<RelativeRect> },
}

/// A frame relative to its output's work area, in 1/10000 of the work area. Each part is rounded to
/// the nearest unit, and back to the nearest pixel: in a work area of up to 10000 pixels a frame
/// comes back exactly, and in a larger one it moves at most once.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelativeRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl RelativeRect {
    /// `frame` relative to `area`.
    pub fn of(frame: Rect, area: Rect) -> Self {
        let scale =
            |offset: i64, length: u32| nearest(offset * RELATIVE_UNITS, i64::from(length.max(1)));
        let x = scale(i64::from(frame.x()) - i64::from(area.x()), area.width());
        let y = scale(i64::from(frame.y()) - i64::from(area.y()), area.height());
        let width = scale(i64::from(frame.width()), area.width());
        let height = scale(i64::from(frame.height()), area.height());
        Self {
            x: saturate(x),
            y: saturate(y),
            width: u32::try_from(width).unwrap_or(u32::MAX),
            height: u32::try_from(height).unwrap_or(u32::MAX),
        }
    }

    /// The absolute frame inside `area`, or `None` when it is empty.
    pub fn within(self, area: Rect) -> Option<Rect> {
        let scale = |part: i64, length: u32| nearest(part * i64::from(length), RELATIVE_UNITS);
        Rect::new(
            saturate(i64::from(area.x()) + scale(i64::from(self.x), area.width())),
            saturate(i64::from(area.y()) + scale(i64::from(self.y), area.height())),
            u32::try_from(scale(i64::from(self.width), area.width())).unwrap_or(u32::MAX),
            u32::try_from(scale(i64::from(self.height), area.height())).unwrap_or(u32::MAX),
        )
    }
}

/// `value / by` as the nearest whole number, for a positive `by`.
const fn nearest(value: i64, by: i64) -> i64 {
    (value + value.signum() * (by / 2)) / by
}

fn saturate(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct WindowStateFlags {
    /// `None` when the platform did not report the state; restore leaves it alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximized: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    #[serde(default)]
    pub sticky: bool,
}

impl WindowStateFlags {
    /// Whether the saved maximized or fullscreen state differs from what `window` reports.
    /// A state unknown on either side never differs.
    pub fn platform_state_differs(&self, window: &Window) -> bool {
        let differs = |saved: Option<bool>, now: Option<&bool>| {
            saved.zip(now).is_some_and(|(saved, now)| saved != *now)
        };
        differs(self.maximized, window.observed.maximized.known())
            || differs(self.fullscreen, window.observed.fullscreen.known())
    }
}

/// What restoring one entry did.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "outcome")]
pub enum RestoreOutcome {
    Placed,
    AlreadyPlaced,
    LaunchedAndPlaced,
    /// The application has no window and the restore was asked to launch nothing.
    NotRunning,
    /// No installed application matches the entry.
    NotLaunchable,
    /// The open windows of the application are ones Tessera does not manage (a panel, a dock, the
    /// desktop): none was touched and nothing was launched.
    Unmanaged,
    TimedOut,
    Canceled,
    /// The person moved the window to another monitor or workspace while the restore ran;
    /// it stays there.
    MovedByUser,
    /// The saved output is gone; the window went to `fallback`, if any output exists.
    OutputMissing {
        fallback: Option<OutputKey>,
    },
    /// The entry names a workspace, and the backend cannot move windows between workspaces or
    /// the output shows the same windows on every one.
    WorkspaceUnsupported,
    /// The launch or a placement step failed; `error` is the message id, with its data.
    Failed {
        error: String,
    },
}

impl RestoreOutcome {
    pub const fn is_placed(&self) -> bool {
        matches!(
            self,
            Self::Placed | Self::AlreadyPlaced | Self::LaunchedAndPlaced
        )
    }
}

/// One outcome per saved entry, in file order.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RestoreReport {
    pub outcomes: Vec<RestoreOutcome>,
}

impl RestoreReport {
    /// Whether every entry ended where it was saved.
    pub fn is_complete(&self) -> bool {
        self.outcomes.iter().all(RestoreOutcome::is_placed)
    }
}

impl SavedSession {
    /// Whether the entries of `app` can stand for a panel, a dock or the desktop: a file of
    /// version 1 holds those as floating windows on every workspace.
    pub fn may_be_desktop_part(&self, app: &AppKey) -> bool {
        self.version < 2
            && self
                .entries
                .iter()
                .filter(|entry| entry.app == *app)
                .all(|entry| {
                    entry.state.sticky && matches!(entry.slot, SlotPlacement::Floating { .. })
                })
    }

    /// Captures the managed windows of `session`: tiled windows in output and layout
    /// order, then floating ones. Windows of Tessera itself, transient windows and
    /// windows without an application identity are left out. Workspaces are recorded
    /// only when `workspace_moves` is true, since only then can they be restored.
    pub fn capture(
        session: &Session,
        name: SessionName,
        saved_at_unix: u64,
        workspace_moves: bool,
        chosen: Option<&[crate::layout::WindowId]>,
    ) -> Self {
        Self::capture_with(
            session,
            name,
            saved_at_unix,
            workspace_moves,
            chosen,
            |_| None,
        )
    }

    pub fn capture_with(
        session: &Session,
        name: SessionName,
        saved_at_unix: u64,
        workspace_moves: bool,
        chosen: Option<&[crate::layout::WindowId]>,
        identity: impl Fn(&Window) -> Option<String>,
    ) -> Self {
        let field = match session.class_field {
            IdentityField::Any => IdentityField::WmClass,
            field => field,
        };
        let mut keyed: Vec<_> = session
            .windows
            .values()
            .filter(|window| {
                capturable(window) && chosen.is_none_or(|ids| ids.contains(&window.id()))
            })
            .filter_map(|window| {
                let output_index = session
                    .outputs
                    .iter()
                    .position(|output| output.id == window.output())?;
                let output = &session.outputs[output_index];
                let workspace = window.observed.membership.workspace_or(session.workspace);
                let slot = if let Some(order) = tiled_order(session, window) {
                    SlotPlacement::Tiled { order }
                } else {
                    SlotPlacement::Floating {
                        frame: window
                            .observed
                            .frame
                            .zip(session.output_work_area(output.id))
                            .map(|(frame, area)| RelativeRect::of(frame, area)),
                    }
                };
                let has_workspace =
                    !window.is_sticky() && !session.spans_workspaces(window.output());
                let entry = SessionEntry {
                    app: identity(window).map_or_else(
                        || AppKey {
                            field,
                            value: window.observed.identity.class.to_string(),
                        },
                        |value| AppKey {
                            field: IdentityField::AppUserModelId,
                            value,
                        },
                    ),
                    title_pattern: None,
                    output: output.key.clone(),
                    workspace: (workspace_moves && has_workspace).then(|| WorkspacePlacement {
                        index: workspace.raw(),
                        name: session
                            .workspaces
                            .iter()
                            .find(|candidate| candidate.id == workspace)
                            .map(|candidate| candidate.name.clone())
                            .unwrap_or_default(),
                    }),
                    slot,
                    state: WindowStateFlags {
                        maximized: window.observed.maximized.known().copied(),
                        fullscreen: window.observed.fullscreen.known().copied(),
                        sticky: window.is_sticky(),
                    },
                };
                let order = match slot {
                    SlotPlacement::Tiled { order } => (0, order),
                    SlotPlacement::Floating { .. } => (1, 0),
                };
                Some(((output_index, order, workspace.raw(), window.id()), entry))
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        Self {
            version: SESSION_FORMAT_VERSION,
            name,
            saved_at_unix,
            entries: keyed.into_iter().map(|(_, entry)| entry).collect(),
        }
    }
}

/// Whether a saved session holds `window`, and so whether a restore may take it for an entry: not
/// one of Tessera itself, not transient, and with an application identity.
pub fn capturable(window: &Window) -> bool {
    !window.observed.own_process.is_known_true()
        && !window.is_transient()
        && !window.observed.identity.class.is_empty()
}

fn is_tiled(window: &Window) -> bool {
    capturable(window) && !window.is_floating() && window.placement().is_tiled()
}

/// The position of `window` among the tiled windows of its area, or `None` when it
/// does not tile.
fn tiled_order(session: &Session, window: &Window) -> Option<u16> {
    if !is_tiled(window) {
        return None;
    }
    let workspace = window.observed.membership.workspace_or(session.workspace);
    let order = session
        .area_members(workspace, window.output())
        .into_iter()
        .filter(|id| session.windows.get(id).is_some_and(is_tiled))
        .position(|id| id == window.id())?;
    Some(u16::try_from(order).unwrap_or(u16::MAX))
}
