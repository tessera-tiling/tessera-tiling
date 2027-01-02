// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Duration;

use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::model::WorkspaceId;
use crate::observed::{WindowIntentKind, WindowMove};

use super::order::Order;
use super::settle::SettleOutcome;

/// A request the app must send to the backend now.
///
/// The conciliator decides the request; the app executes it as an `Effect`.
/// That executor is the only place that asks the
/// backend for geometry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Correction {
    RequestFrame {
        window: WindowId,
        frame: Rect,
        movement: Option<WindowMove>,
    },
    Iconify {
        window: WindowId,
    },
    MoveToWorkspace {
        window: WindowId,
        workspace: WorkspaceId,
        movement: Option<WindowMove>,
    },
}

impl Correction {
    pub fn movement(&self) -> Option<&WindowMove> {
        match self {
            Self::RequestFrame { movement, .. } | Self::MoveToWorkspace { movement, .. } => {
                movement.as_ref()
            }
            Self::Iconify { .. } => None,
        }
    }

    /// The window the correction is for.
    #[must_use]
    pub fn window(&self) -> WindowId {
        match self {
            Self::RequestFrame { window, .. }
            | Self::Iconify { window }
            | Self::MoveToWorkspace { window, .. } => *window,
        }
    }
}

/// How the observation fails an order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DivergenceKind {
    /// A frame order the observed frame does not satisfy.
    FrameMismatch { requested: Rect, observed: Rect },
    /// An iconify order for a window that is still mapped.
    StillMapped,
    /// A workspace order for a window on another workspace.
    WrongWorkspace {
        expected: WorkspaceId,
        observed: WorkspaceId,
    },
    /// An order for a window absent from the observation.
    Missing,
}

impl DivergenceKind {
    /// The order the divergence fails; `Missing` names none.
    #[must_use]
    pub fn order(self) -> Option<Order> {
        match self {
            Self::FrameMismatch { requested, .. } => Some(Order::Frame(requested)),
            Self::StillMapped => Some(Order::Iconify),
            Self::WrongWorkspace { expected, .. } => Some(Order::Workspace(expected)),
            Self::Missing => None,
        }
    }
}

/// An order the observation does not satisfy and no outcome explains.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Divergence {
    pub window: WindowId,
    pub kind: DivergenceKind,
    /// Requests sent for the order so far, counting one sent in this tick.
    /// Always 0 for [`DivergenceKind::Missing`]: it is reported once per
    /// window, whatever orders the window has, and nothing is sent for it.
    pub attempts: u8,
    /// The budget is spent: no request follows until the order changes, or
    /// until it has been satisfied (or explained) for the settle timeout and
    /// then diverges again.
    pub exhausted: bool,
}

/// What the app does about an order the conciliator gave up on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GiveUpAction {
    /// The window keeps a larger size than every applied request: the refusal
    /// teaches a minimum. The app hands the outcome to the overflow handling
    /// and announces nothing itself.
    Teach(SettleOutcome),
    /// An iconify or workspace order stops overriding the observation: the
    /// app drops the window's pending intent of this kind, places the window
    /// again and announces the give-up.
    Release(WindowIntentKind),
    /// The app announces that the window could not be placed.
    Announce,
}

/// An order the conciliator gave up on, reported once per generation of the
/// order (see `LayoutConciliator::generation`): the divergence itself stays
/// in [`Reconciliation::divergences`] on every tick.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GiveUp {
    pub window: WindowId,
    pub order: Order,
    pub generation: u64,
    pub movement: Option<WindowMove>,
    pub action: GiveUpAction,
    /// The exhausted divergence the give-up reports, for the log.
    pub divergence: Divergence,
}

/// The conciliator's decision for one tick.
///
/// Every list is ordered by window id. A window held by a drag appears in
/// none of them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reconciliation {
    /// Requests to send now: first sends and retries.
    pub corrections: Vec<Correction>,
    /// Orders the observation fails, whether corrected now or exhausted.
    pub divergences: Vec<Divergence>,
    /// Frames that differ from their order because the window manager said
    /// why (`Clamped`, `Rejected` or `Suppressed`).
    pub explained: Vec<SettleOutcome>,
    /// Windows whose request is out and whose answer is not due yet.
    pub pending: Vec<WindowId>,
    /// Orders given up on in this tick, each once per generation.
    pub give_up: Vec<GiveUp>,
}

/// Where the request of an order stands in time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderWait {
    /// No request was sent since the order was set or last satisfied.
    Unsent,
    /// A request is out; its answer is due in `due_in` (zero when overdue).
    Running { due_in: Duration },
    /// A drag holds the window; `left` resumes when it is released.
    Paused { left: Duration },
    /// The order was judged for its last request: nothing is awaited.
    Over,
}

/// One order the conciliator holds, for reading only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrderView {
    pub window: WindowId,
    pub order: Order,
    pub generation: u64,
    /// Requests sent since the order was set or its budget last refilled.
    pub attempts: u8,
    pub wait: OrderWait,
    /// The window manager's answer to the latest frame request.
    pub outcome: Option<SettleOutcome>,
    /// Where the window was when the frame request went out.
    pub asked_at: Option<Rect>,
    /// The frame of an order this one replaced before the window applied it.
    pub replaced: Option<Rect>,
    /// Whether the give-up of this generation was reported.
    pub given_up: bool,
    /// Whether the window is a late client, which holds the space it occupies.
    pub slow: bool,
}

impl OrderView {
    /// Whether `frame` can be the work of this frame order while its request is out: the window
    /// has not left the place it was asked at, it stands on the ordered frame in another size, or
    /// the request of a replaced order landed late. Any other frame comes from outside Tessera.
    #[must_use]
    pub fn may_show(&self, frame: Rect) -> bool {
        let Order::Frame(target) = self.order else {
            return false;
        };
        let Some(asked_at) = self.asked_at else {
            return true;
        };
        [Some(target), Some(asked_at), self.replaced]
            .into_iter()
            .flatten()
            .any(|own| own.intersection(frame).is_some())
    }
}
