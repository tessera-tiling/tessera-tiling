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

/// Pending intents for one window.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WindowIntent {
    pub membership: Option<Intent<WindowMembership>>,
    pub minimized: Option<Intent<bool>>,
    pub workspace: Option<Intent<WorkspaceId>>,
    pub output: Option<Intent<OutputId>>,
}

/// Which field of [`WindowIntent`] to drop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowIntentKind {
    Membership,
    Minimized,
    Workspace,
    Output,
}

/// Pending session-level intents awaiting confirmation by a newer observation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SessionIntent {
    pub workspace: Option<Intent<WorkspaceId>>,
    pub active_window: Option<Intent<Option<WindowId>>>,
}
