// SPDX-License-Identifier: GPL-3.0-or-later
//! A rule's workspace and monitor destination.

use crate::model::WorkspaceId;

/// The workspace a rule selects, or the workspace already in use.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DestinationWorkspace {
    Current,
    Named(WorkspaceId),
}

/// A persisted monitor identity and its display name.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct StableMonitor {
    key: String,
    name: String,
}

impl StableMonitor {
    /// Rejects an empty storage key or display name.
    #[must_use]
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Option<Self> {
        let (key, name) = (key.into(), name.into());
        (!key.trim().is_empty() && !name.trim().is_empty()).then_some(Self { key, name })
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl std::fmt::Debug for StableMonitor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StableMonitor")
            .field("key", &"[redacted]")
            .field("name", &self.name)
            .finish()
    }
}

/// Any monitor, or a monitor named by its stable storage key.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum DestinationMonitor {
    Any,
    Stable(StableMonitor),
}

/// The workspace and monitor a rule chooses as one destination.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RuleDestination {
    pub workspace: DestinationWorkspace,
    pub monitor: DestinationMonitor,
}

impl RuleDestination {
    /// Current workspace and any monitor leave the window where it opened.
    #[must_use]
    pub fn has_effect(&self) -> bool {
        !matches!(
            (&self.workspace, &self.monitor),
            (DestinationWorkspace::Current, DestinationMonitor::Any)
        )
    }
}
