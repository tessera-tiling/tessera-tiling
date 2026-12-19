// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace facet.

use std::fmt;

use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What a workspace activation achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceActivationOutcome {
    /// The workspace became the active one.
    Executed { workspace: WorkspaceId },
    /// The workspace was already the active one.
    NoOp { workspace: WorkspaceId },
}

impl WorkspaceActivationOutcome {
    /// `Some` only when the peer read back the target, classified by whether a request was sent.
    #[must_use]
    pub fn confirm(workspace: WorkspaceId, observed: u32, request_sent: bool) -> Option<Self> {
        if observed != workspace.raw() {
            return None;
        }
        Some(if request_sent {
            Self::Executed { workspace }
        } else {
            Self::NoOp { workspace }
        })
    }
}

impl WorkspaceActivationOutcome {
    #[must_use]
    pub const fn workspace(&self) -> WorkspaceId {
        match *self {
            Self::Executed { workspace } | Self::NoOp { workspace } => workspace,
        }
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

impl fmt::Display for WorkspaceActivationOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Executed { workspace } => {
                write!(formatter, "executed: workspace {}", workspace.raw())
            }
            Self::NoOp { workspace } => {
                write!(formatter, "no-op: workspace {}", workspace.raw())
            }
        }
    }
}

/// What a window move to another workspace achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowWorkspaceMoveOutcome {
    /// The window now lives on the target workspace.
    Executed {
        window: WindowId,
        workspace: WorkspaceId,
    },
    /// The window already lived on the target workspace.
    NoOp {
        window: WindowId,
        workspace: WorkspaceId,
    },
}

impl WindowWorkspaceMoveOutcome {
    /// `Some` only when the peer read back exactly the target workspace.
    #[must_use]
    pub fn confirm(
        window: WindowId,
        workspace: WorkspaceId,
        observed: &[u32],
        request_sent: bool,
    ) -> Option<Self> {
        if observed != [workspace.raw()] {
            return None;
        }
        Some(if request_sent {
            Self::Executed { window, workspace }
        } else {
            Self::NoOp { window, workspace }
        })
    }
}

impl WindowWorkspaceMoveOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window, .. } | Self::NoOp { window, .. } => window,
        }
    }

    #[must_use]
    pub const fn workspace(&self) -> WorkspaceId {
        match *self {
            Self::Executed { workspace, .. } | Self::NoOp { workspace, .. } => workspace,
        }
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

impl fmt::Display for WindowWorkspaceMoveOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Executed { window, workspace } => write!(
                formatter,
                "executed: window {window:?} workspace {}",
                workspace.raw()
            ),
            Self::NoOp { window, workspace } => write!(
                formatter,
                "no-op: window {window:?} workspace {}",
                workspace.raw()
            ),
        }
    }
}

/// What a sticky change achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowStickyOutcome {
    /// The window's sticky state changed to the requested one.
    Executed { window: WindowId, sticky: bool },
    /// The window already had the requested sticky state.
    NoOp { window: WindowId, sticky: bool },
}

impl WindowStickyOutcome {
    /// `Some` only when the peer read back the requested state, classified by whether a request was sent.
    #[must_use]
    pub fn confirm(
        window: WindowId,
        requested: bool,
        observed: bool,
        request_sent: bool,
    ) -> Option<Self> {
        (observed == requested).then_some(if request_sent {
            Self::Executed {
                window,
                sticky: requested,
            }
        } else {
            Self::NoOp {
                window,
                sticky: requested,
            }
        })
    }
}

impl WindowStickyOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window, .. } | Self::NoOp { window, .. } => window,
        }
    }

    #[must_use]
    pub const fn sticky(&self) -> bool {
        match *self {
            Self::Executed { sticky, .. } | Self::NoOp { sticky, .. } => sticky,
        }
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

impl fmt::Display for WindowStickyOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Executed { window, sticky } => {
                write!(formatter, "executed: window {window:?} sticky {sticky}")
            }
            Self::NoOp { window, sticky } => {
                write!(formatter, "no-op: window {window:?} sticky {sticky}")
            }
        }
    }
}

/// Enumerates available workspaces and reads the currently active workspace.
pub trait WorkspaceEnumeration {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError>;

    fn active(&self) -> Result<WorkspaceId, BackendError>;
}

/// Activates or switches to a workspace.
pub trait WorkspaceActivation {
    /// Requests that `workspace` become the active workspace.
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError>;
}

/// Moves a window to a target workspace.
pub trait WindowWorkspaceMove {
    /// Requests that `window` live on `workspace`.
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError>;
}

/// Marks a window as sticky (visible across all workspaces) or confines it to the active workspace.
pub trait WindowSticky {
    /// Requests the sticky state of `window`.
    ///
    /// Returns [`OperationResult::Unsupported`] when the backend does not
    /// pin windows at all; an applied outcome only once the observed state
    /// confirms the request.
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_confirm_requires_the_observed_workspace_to_be_the_target() {
        let workspace = WorkspaceId::new(3);
        assert_eq!(
            WorkspaceActivationOutcome::confirm(workspace, 3, true),
            Some(WorkspaceActivationOutcome::Executed { workspace })
        );
        assert_eq!(
            WorkspaceActivationOutcome::confirm(workspace, 3, false),
            Some(WorkspaceActivationOutcome::NoOp { workspace })
        );
        assert_eq!(
            WorkspaceActivationOutcome::confirm(workspace, 4, true),
            None
        );
    }

    #[test]
    fn move_confirm_requires_exact_target_and_classifies_no_op() {
        let (window, workspace) = (WindowId::new(1), WorkspaceId::new(2));
        assert_eq!(
            WindowWorkspaceMoveOutcome::confirm(window, workspace, &[2], true),
            Some(WindowWorkspaceMoveOutcome::Executed { window, workspace })
        );
        assert_eq!(
            WindowWorkspaceMoveOutcome::confirm(window, workspace, &[2], false),
            Some(WindowWorkspaceMoveOutcome::NoOp { window, workspace })
        );
        for observed in [&[][..], &[1], &[1, 2], &[2, 2]] {
            assert_eq!(
                WindowWorkspaceMoveOutcome::confirm(window, workspace, observed, true),
                None
            );
        }
    }

    #[test]
    fn sticky_confirm_requires_the_observed_state_to_equal_the_request() {
        let window = WindowId::new(1);
        for sticky in [true, false] {
            assert_eq!(
                WindowStickyOutcome::confirm(window, sticky, sticky, true),
                Some(WindowStickyOutcome::Executed { window, sticky })
            );
            assert_eq!(
                WindowStickyOutcome::confirm(window, sticky, sticky, false),
                Some(WindowStickyOutcome::NoOp { window, sticky })
            );
            assert_eq!(
                WindowStickyOutcome::confirm(window, sticky, !sticky, true),
                None
            );
        }
    }
    use tessera_core::{WorkspaceRef, WorkspaceScope};
    #[test]
    fn legacy_backend_workspace_id_maps_to_global_reference() {
        let legacy = WorkspaceId::new(42);
        let reference = WorkspaceRef::from(legacy);
        assert_eq!(reference.id().raw(), legacy.raw());
        assert_eq!(reference.scope(), WorkspaceScope::Global);
    }
}
