// SPDX-License-Identifier: GPL-3.0-or-later
//! Intents: what Tessera asked the window system to do and still waits to see.

use super::{ObsSeq, WindowMembership};
use crate::layout::WindowId;
use crate::model::{OutputId, WorkspaceId};

/// Pending user/command intent awaiting confirmation by a newer observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Intent<T> {
    pub value: T,
    pub issued_after: ObsSeq,
}

impl<T: PartialEq> Intent<T> {
    /// Whether `observed` at `observed_seq` confirms this intent.
    pub fn is_confirmed_by(&self, observed: &T, observed_seq: ObsSeq) -> bool {
        observed_seq > self.issued_after && observed == &self.value
    }
}

/// Who asked for a window move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveOrigin {
    /// The user, by a command or in the Preferences window.
    User,
    /// Tessera: a window rule or the return of a monitor.
    Automatic,
}

impl MoveOrigin {
    /// Whether a refused request ends the move. The user is told that the window stays, so it
    /// must not move later. Nobody is told about an automatic move, so it is asked for again.
    pub const fn refusal_is_final(self) -> bool {
        matches!(self, Self::User)
    }
}

/// Identity of one accepted move. Clones and retries share the immutable token;
/// a new request allocates another token, independently of its target and observation.
#[derive(Clone, Debug)]
pub struct MoveOperation(std::sync::Arc<MoveOrigin>);

impl MoveOperation {
    pub fn new(origin: MoveOrigin) -> Self {
        Self(std::sync::Arc::new(origin))
    }

    pub fn origin(&self) -> MoveOrigin {
        *self.0
    }
}

impl PartialEq for MoveOperation {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for MoveOperation {}

/// Pending move of one window to a workspace or output.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MoveIntent<T> {
    pub value: T,
    pub issued_after: ObsSeq,
    pub operation: MoveOperation,
}

impl<T> MoveIntent<T> {
    pub fn new(value: T, issued_after: ObsSeq, origin: MoveOrigin) -> Self {
        Self {
            value,
            issued_after,
            operation: MoveOperation::new(origin),
        }
    }
}

impl<T: PartialEq> MoveIntent<T> {
    /// Whether a newer observation confirms the destination of this move.
    pub fn is_confirmed_by(&self, observed: &T, observed_seq: ObsSeq) -> bool {
        observed_seq > self.issued_after && observed == &self.value
    }
}

/// Pending intents for one window.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WindowIntent {
    pub membership: Option<Intent<WindowMembership>>,
    pub minimized: Option<Intent<bool>>,
    pub workspace: Option<MoveIntent<WorkspaceId>>,
    pub output: Option<MoveIntent<OutputId>>,
}

/// Which field of [`WindowIntent`] to drop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowIntentKind {
    Membership,
    Minimized,
    Workspace,
    Output,
}

/// The window move that owns a follow-up action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WindowMove {
    Workspace {
        window: WindowId,
        workspace: WorkspaceId,
        operation: MoveOperation,
    },
    Output {
        window: WindowId,
        output: OutputId,
        operation: MoveOperation,
    },
}

impl WindowMove {
    pub fn window(&self) -> WindowId {
        match self {
            Self::Workspace { window, .. } | Self::Output { window, .. } => *window,
        }
    }

    pub fn operation(&self) -> &MoveOperation {
        match self {
            Self::Workspace { operation, .. } | Self::Output { operation, .. } => operation,
        }
    }

    pub fn intent_kind(&self) -> WindowIntentKind {
        match self {
            Self::Workspace { .. } => WindowIntentKind::Workspace,
            Self::Output { .. } => WindowIntentKind::Output,
        }
    }
}

/// Independent focus survives the refusal of a window move.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FocusOrigin {
    Independent,
    Move(WindowMove),
}

/// Pending focus and the request that owns it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FocusIntent {
    pub value: Option<WindowId>,
    pub issued_after: ObsSeq,
    pub origin: FocusOrigin,
}

impl FocusIntent {
    /// Whether a newer observation confirms the requested focus.
    pub fn is_confirmed_by(&self, observed: &Option<WindowId>, observed_seq: ObsSeq) -> bool {
        observed_seq > self.issued_after && observed == &self.value
    }
}

/// Pending session-level intents awaiting confirmation by a newer observation.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionIntent {
    pub workspace: Option<Intent<WorkspaceId>>,
    pub active_window: Option<FocusIntent>,
}
