// SPDX-License-Identifier: Elastic-2.0
//! What the Sync page knows about folder sync, built from what the session lends, and the
//! changes the page sends back. The folder I/O, the clock and the licence stay in the session.

use std::path::Path;
pub use tessera_app::{SyncComputer, SyncConflict};

use tessera_app::{AppError, Feature, PageHost};
use tessera_ui::extension::FeatureGate;

/// Whether the session may use folder sync.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SyncAccess {
    Available,
    /// Sold here but not licensed: the page says it needs Pro.
    Locked,
    /// Not offered on this platform: the section is absent.
    #[default]
    Unsupported,
}

/// What the Sync page reads.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SyncPaneModel {
    pub access: SyncAccess,
    /// Whether the session exports and polls.
    pub enabled: bool,
    /// The folder the session syncs through, absent before one is chosen.
    pub folder: Option<String>,
    /// The label of this machine.
    pub machine: Option<String>,
    /// Whole minutes since the last export and import, absent before the first.
    pub last_export_minutes: Option<u64>,
    pub last_import_minutes: Option<u64>,
    /// The other machines seen, by label.
    pub machines: Vec<SyncComputer>,
    pub unreachable: bool,
    /// Machines whose snapshot the sync client has not delivered whole for a while.
    pub waiting: Vec<String>,
    /// The keys changed on two machines at once, awaiting a choice.
    pub conflicts: Vec<SyncConflict>,
    /// The files and folders that were missing and came back, until the notice is closed.
    #[serde(default)]
    pub restored: Vec<String>,
    /// The last sync failure, already in the window's language.
    pub last_error: Option<String>,
}

/// What the Sync page asks the session to do.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SyncChange {
    /// Syncs the shared settings through this folder from now on.
    SetFolder(String),
    /// Stops syncing; the folder keeps what it holds.
    Disable,
    /// Exports and imports at once instead of at the next poll.
    Now,
    /// Settles the conflict on `key` with the other machine's value, or this machine's.
    Resolve { key: String, take_remote: bool },
    /// Closes the notice about the files that came back.
    CloseRestored,
}

/// The state of the Sync page, read from `host`.
#[must_use]
pub fn pane(host: &dyn PageHost) -> SyncPaneModel {
    let access = match host.gate(Feature::CONFIG_SYNC) {
        FeatureGate::Available => SyncAccess::Available,
        FeatureGate::Locked => SyncAccess::Locked,
        FeatureGate::Unsupported => SyncAccess::Unsupported,
    };
    let facts = host.sync_facts();
    SyncPaneModel {
        access,
        enabled: facts.enabled,
        folder: facts.folder,
        machine: facts.machine,
        last_export_minutes: facts.last_export_minutes,
        last_import_minutes: facts.last_import_minutes,
        machines: facts.machines,
        unreachable: facts.unreachable,
        waiting: facts.waiting,
        conflicts: facts.conflicts,
        restored: facts.restored,
        last_error: facts.last_error,
    }
}

/// Applies `change` to `host`. Only turning sync off works without Pro.
///
/// # Errors
///
/// The licence does not allow sync, or the session refused or failed the change.
pub fn apply(host: &mut dyn PageHost, change: SyncChange) -> Result<(), AppError> {
    if change != SyncChange::Disable {
        host.require(Feature::CONFIG_SYNC)?;
    }
    match change {
        SyncChange::Disable => host.disable_sync(),
        SyncChange::SetFolder(folder) => host.set_sync_folder(Path::new(&folder)),
        SyncChange::Now => host.sync_now(),
        SyncChange::Resolve { key, take_remote } => host.resolve_sync_conflict(&key, take_remote),
        SyncChange::CloseRestored => host.close_restored_notice(),
    }
}
