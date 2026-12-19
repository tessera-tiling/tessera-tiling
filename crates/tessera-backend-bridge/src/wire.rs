// SPDX-License-Identifier: GPL-3.0-or-later
//! The wire forms of rectangles, window state, observations and operation results.

use serde::{Deserialize, Serialize};
use tessera_backend::facets::off_space;
use tessera_backend::{WindowFacts, WindowState};
use tessera_core::geometry::{RationalScale, Rect};
use tessera_core::layout::WindowId;
use tessera_core::model::WorkspaceId;
use tessera_core::observed::{Observed, ParentRelation, Unobserved, WindowMembership};

/// Rectangle as it crosses the bridge IPC: exactly these four numbers, nothing else.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WireRect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The neutral rectangle; `None` when the wire one has no area.
    pub fn to_rect(self) -> Option<Rect> {
        Rect::new(self.x, self.y, self.width, self.height)
    }

    pub fn from_rect(r: Rect) -> Self {
        Self {
            x: r.x(),
            y: r.y(),
            width: r.width(),
            height: r.height(),
        }
    }
}

/// Output scale as the compositor reports it (Mutter's monitor scale, KWin's device pixel
/// ratio): the raw factor, converted to an exact scale only here.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WireScale(pub f64);

impl WireScale {
    /// The exact scale; `None` (unavailable, never 1x) when the factor is not positive and
    /// finite or lies off the grids [`RationalScale::from_factor`] accepts.
    pub fn to_scale(self) -> Option<RationalScale> {
        RationalScale::from_factor(self.0)
    }
}

// Bitwise, so a wire DTO that holds a scale stays `Eq`.
impl PartialEq for WireScale {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for WireScale {}

/// Window state change requested via IPC.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum WindowStateAction {
    Maximize,
    Unmaximize,
    Minimize,
    PinSticky,
    UnpinSticky,
    EnterFullscreen,
    ExitFullscreen,
}
/// The state read back from the compositor after a focus, workspace, sticky, maximize,
/// minimize or fullscreen change: what the daemon compares with the request (never the request itself).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum Observation {
    /// Core `WindowId` is an opaque, session-scoped id; peers map native ids to it.
    Focus { window_id: Option<u64> },
    /// Core `WorkspaceId` index: zero-based workspace order, independent of native numbering.
    Workspace { workspace_id: u32 },
    /// Zero-based core workspace order indices for this window.
    WindowWorkspaces { workspace_ids: Vec<u32> },
    /// Whether the window is on every workspace/desktop (sticky).
    Sticky { on_all_workspaces: bool },
    /// Whether the window is in the real OS fullscreen mode.
    Fullscreen { fullscreen: bool },
    /// Whether the window is maximized on both axes and whether it is minimized.
    WindowState { maximized: bool, minimized: bool },
    /// Whether the window has no border (`hidden`) and whether the peer removed it itself
    /// (`ours`): only a border the peer removed is given back, a window that was bare before
    /// is left as it is.
    Decoration { hidden: bool, ours: bool },
}

/// Window state facts as both bridges carry them on the wire.
///
/// Every fact is required and nullable: `null` means the peer could not read
/// it (`Unobserved::Unread`), and an absent field is a decode error, never a default.
/// Off-space is not a wire fact: [`Self::observe_on`] judges it from the window's workspaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowStateDto {
    #[serde(deserialize_with = "Option::deserialize")]
    pub iconic: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub fullscreen: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub modal: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub sticky: Option<bool>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub fixed_size: Option<bool>,
    /// Maximized on both axes; the core decides what that means for tiling.
    #[serde(deserialize_with = "Option::deserialize")]
    pub maximized: Option<bool>,
}

impl Default for WindowStateDto {
    /// An ordinary window: every fact read and false.
    fn default() -> Self {
        Self {
            iconic: Some(false),
            fullscreen: Some(false),
            modal: Some(false),
            sticky: Some(false),
            fixed_size: Some(false),
            maximized: Some(false),
        }
    }
}

impl WindowStateDto {
    /// The state and workspace membership of a window the compositor lists on `workspaces`
    /// while `active` is the active workspace, off-space judged by the shared rule.
    pub fn observe_on(
        self,
        workspaces: Observed<&[WorkspaceId]>,
        active: WorkspaceId,
    ) -> (WindowState, WindowMembership) {
        let mut state = WindowState::from(self);
        let membership = WindowMembership::from_native(workspaces, state.sticky);
        state.off_space = off_space(&membership, active);
        (state, membership)
    }
}

fn observed(fact: Option<bool>) -> Observed<bool> {
    fact.map_or(Observed::Unknown(Unobserved::Unread), Observed::Known)
}

impl From<WindowStateDto> for WindowState {
    fn from(dto: WindowStateDto) -> Self {
        Self::observed(WindowFacts {
            iconic: observed(dto.iconic),
            fullscreen: observed(dto.fullscreen),
            modal: observed(dto.modal),
            sticky: observed(dto.sticky),
            maximized: observed(dto.maximized),
            // A state update alone names no workspace; `observe_on` judges it.
            off_space: Observed::Unknown(Unobserved::Unread),
            fixed_size: observed(dto.fixed_size),
        })
    }
}

/// A window's transient parent as both bridges carry it on the wire: `"none"`,
/// `{"id": <positive integer>}`, `"transient_without_identity"` or `"unknown"`.
///
/// A parent id that is not a positive integer is a decode error, never a sentinel zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireParent {
    None,
    Id(WireParentId),
    TransientWithoutIdentity,
    Unknown,
}

/// A parent window id on the wire: a positive integer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct WireParentId(u64);

impl TryFrom<u64> for WireParentId {
    type Error = &'static str;

    fn try_from(id: u64) -> Result<Self, Self::Error> {
        if id == 0 {
            Err("a parent window id is a positive integer")
        } else {
            Ok(Self(id))
        }
    }
}

impl From<WireParentId> for u64 {
    fn from(id: WireParentId) -> Self {
        id.0
    }
}

impl From<WireParent> for ParentRelation {
    fn from(parent: WireParent) -> Self {
        match parent {
            WireParent::None => Self::KnownNone,
            WireParent::Id(WireParentId(id)) => Self::Parent(WindowId::new(id)),
            WireParent::TransientWithoutIdentity => Self::TransientWithoutIdentity,
            WireParent::Unknown => Self::Unknown,
        }
    }
}

/// Wire shape of a mutation result (`status`/`detail`), as both bridges send it; it decodes into
/// [`OperationReply`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    tag = "status",
    content = "detail",
    rename_all = "snake_case"
)]
pub enum WireOperationResult {
    Applied {
        operation_id: u64,
        #[serde(default)]
        observed_frame: Option<WireRect>,
        /// Absolute monotonic microseconds of the compositor signal, when dated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signal_monotonic_us: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        observed_state: Option<Observation>,
        /// The requested state already held before the request.
        #[serde(default)]
        unchanged: bool,
    },
    Denied {
        operation_id: u64,
        reason: String,
    },
    Unsupported {
        operation_id: u64,
        reason: String,
    },
    Error {
        operation_id: u64,
        message: String,
    },
}

/// A mutation result as both bridges read it.
///
/// The wire form carries an observed frame (move/resize) or an observed state; an `applied`
/// reply with neither, or with both, decodes to `Applied` without a frame, which confirms
/// nothing; an adapter reports that bare `Applied` as unconfirmed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "WireOperationResult", into = "WireOperationResult")]
pub enum OperationReply {
    Applied {
        operation_id: u64,
        observed_frame: Option<WireRect>,
        /// Absolute monotonic microseconds of the compositor signal; `None` when undated.
        signal_monotonic_us: Option<u64>,
    },
    /// Applied, with the state the peer read back; `unchanged` says it already held before the
    /// request.
    AppliedState {
        operation_id: u64,
        observed: Observation,
        unchanged: bool,
    },
    Denied {
        operation_id: u64,
        reason: String,
    },
    Unsupported {
        operation_id: u64,
        reason: String,
    },
    Error {
        operation_id: u64,
        message: String,
    },
}

impl OperationReply {
    /// The operation this reply answers; every variant carries one.
    pub fn operation_id(&self) -> u64 {
        match self {
            Self::Applied { operation_id, .. }
            | Self::AppliedState { operation_id, .. }
            | Self::Denied { operation_id, .. }
            | Self::Unsupported { operation_id, .. }
            | Self::Error { operation_id, .. } => *operation_id,
        }
    }
}

impl From<WireOperationResult> for OperationReply {
    fn from(wire: WireOperationResult) -> Self {
        match wire {
            WireOperationResult::Applied {
                operation_id,
                observed_frame: None,
                observed_state: Some(observed),
                unchanged,
                ..
            } => Self::AppliedState {
                operation_id,
                observed,
                unchanged,
            },
            WireOperationResult::Applied {
                operation_id,
                observed_frame,
                signal_monotonic_us,
                observed_state: None,
                ..
            } => Self::Applied {
                operation_id,
                observed_frame,
                signal_monotonic_us,
            },
            WireOperationResult::Applied { operation_id, .. } => Self::Applied {
                operation_id,
                observed_frame: None,
                signal_monotonic_us: None,
            },
            WireOperationResult::Denied {
                operation_id,
                reason,
            } => Self::Denied {
                operation_id,
                reason,
            },
            WireOperationResult::Unsupported {
                operation_id,
                reason,
            } => Self::Unsupported {
                operation_id,
                reason,
            },
            WireOperationResult::Error {
                operation_id,
                message,
            } => Self::Error {
                operation_id,
                message,
            },
        }
    }
}

impl From<OperationReply> for WireOperationResult {
    fn from(typed: OperationReply) -> Self {
        match typed {
            OperationReply::Applied {
                operation_id,
                observed_frame,
                signal_monotonic_us,
            } => Self::Applied {
                operation_id,
                observed_frame,
                signal_monotonic_us,
                observed_state: None,
                unchanged: false,
            },
            OperationReply::AppliedState {
                operation_id,
                observed,
                unchanged,
            } => Self::Applied {
                operation_id,
                observed_frame: None,
                signal_monotonic_us: None,
                observed_state: Some(observed),
                unchanged,
            },
            OperationReply::Denied {
                operation_id,
                reason,
            } => Self::Denied {
                operation_id,
                reason,
            },
            OperationReply::Unsupported {
                operation_id,
                reason,
            } => Self::Unsupported {
                operation_id,
                reason,
            },
            OperationReply::Error {
                operation_id,
                message,
            } => Self::Error {
                operation_id,
                message,
            },
        }
    }
}
