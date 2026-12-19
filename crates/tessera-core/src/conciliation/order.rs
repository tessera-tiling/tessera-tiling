// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::Rect;
use crate::layout::WindowId;
use crate::model::WorkspaceId;

/// Something Tessera ordered for one window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Order {
    /// Place the window at this frame. Frame orders come from
    /// `LayoutConciliator::plan_frames`, or from
    /// `LayoutConciliator::order_frame` for a one-off.
    Frame(Rect),
    /// Iconify (minimize) the window.
    Iconify,
    /// Move the window to this workspace.
    Workspace(WorkspaceId),
}

/// An [`Order`] about a window's state rather than its frame: what
/// `LayoutConciliator::order` and `LayoutConciliator::reissue` take.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateOrder {
    /// Iconify (minimize) the window.
    Iconify,
    /// Move the window to this workspace.
    Workspace(WorkspaceId),
}

impl From<StateOrder> for Order {
    fn from(order: StateOrder) -> Self {
        match order {
            StateOrder::Iconify => Self::Iconify,
            StateOrder::Workspace(workspace) => Self::Workspace(workspace),
        }
    }
}

/// One window as the backend observed it in this tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWindow {
    pub window: WindowId,
    pub frame: Rect,
    pub workspace: WorkspaceId,
    /// False while the window is iconified.
    pub mapped: bool,
    /// True while the window manager owns the window's frame (system
    /// fullscreen): it ignores move and resize requests, so frame orders for
    /// the window are paused like a drag, never spent against it.
    pub fullscreen: bool,
}
