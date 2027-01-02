// SPDX-License-Identifier: GPL-3.0-or-later
//! The page port: the state of the Preferences pages an extension contributes, built from what
//! the session holds, and the changes those pages send back.
//!
//! The core never reads a page's state or change: [`PreferencesModel::pages`] carries the state
//! by section slug and [`PreferencesChange::Contributed`] carries the change to the port that
//! owns the section. The session lends the port what it needs through [`PageHost`]. The core
//! build has none ([`NoPages`]).
//!
//! Pattern: Strategy, with a Null Object for the core build.
//!
//! [`PreferencesModel::pages`]: tessera_ui::preferences::PreferencesModel::pages
//! [`PreferencesChange::Contributed`]: tessera_ui::preferences::PreferencesChange::Contributed

use std::collections::BTreeMap;
use std::path::Path;

use crate::extensions::FeatureGate;
use tessera_config::AppConfig;
use tessera_core::profiles::{Explanation, ProfileName};
use tessera_core::saved_session::{RestoreOutcome, SavedSession};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;

use super::Feature;
use crate::{AppError, message_ids};

/// What the session lends a page port: the facts its pages show and the operations their
/// changes run.
pub trait PageHost {
    /// Whether the licence lets the session use `feature`.
    fn gate(&self, feature: Feature) -> FeatureGate;
    /// The session's localizer, for texts the pages show already worded.
    fn localizer(&self) -> &Localizer;
    /// The configuration in force, as read from its file.
    fn config(&self) -> &AppConfig;
    /// Why the profile in force is in force, once the follower has decided.
    fn profile_facts(&self) -> ProfileFacts;
    /// Writes one change against the revision shown when editing began.
    fn save_profiles(
        &mut self,
        revision: &str,
        edit: &tessera_config::ProfileEdit,
    ) -> Result<(), AppError>;
    /// Why the follower chose the active profile.
    fn profile_explanation(&self) -> Option<&Explanation>;
    /// The context profile in force, if any.
    fn active_profile(&self) -> Option<&ProfileName>;
    /// The profile the reader chose by hand, if any.
    fn manual_profile(&self) -> Option<&ProfileName>;
    /// Uses the profile `name` until the reader chooses again; `None` lets the conditions
    /// choose. Refused without access to context profiles or for an unknown name.
    ///
    /// # Errors
    ///
    /// The choice was refused, or switching to it failed.
    fn use_profile(&mut self, name: Option<&str>) -> Result<(), AppError>;
    /// Refuses unless the licence lets the session use `feature`.
    ///
    /// # Errors
    ///
    /// The licence does not let the session use `feature`.
    fn require(&self, feature: Feature) -> Result<(), AppError>;
    /// What the session knows about folder sync.
    fn sync_facts(&self) -> SyncFacts;
    /// Syncs the shared settings through `folder` from now on.
    ///
    /// # Errors
    ///
    /// The folder cannot be used.
    fn set_sync_folder(&mut self, folder: &Path) -> Result<(), AppError>;
    /// Stops syncing; the folder keeps what it holds.
    ///
    /// # Errors
    ///
    /// The configuration could not be saved.
    fn disable_sync(&mut self) -> Result<(), AppError>;
    /// Exports and imports at once instead of at the next poll.
    ///
    /// # Errors
    ///
    /// Sync is off or the folder failed.
    fn sync_now(&mut self) -> Result<(), AppError>;
    /// Settles the conflict on `key` with the other machine's value, or this machine's.
    ///
    /// # Errors
    ///
    /// Sync is off, the conflict is unknown or the folder failed.
    fn resolve_sync_conflict(&mut self, key: &str, take_remote: bool) -> Result<(), AppError>;
    /// Closes the notice about the files that came back.
    ///
    /// # Errors
    ///
    /// Sync has no state, or it could not be saved.
    fn close_restored_notice(&mut self) -> Result<(), AppError>;
    /// The saved window sessions, the restore in progress and the last one that ended;
    /// `None` where the session keeps no sessions folder.
    fn window_sessions(&self) -> Option<WindowSessionFacts>;
    /// Saves the open windows as the session `name`; replaces only after a warning.
    ///
    /// # Errors
    ///
    /// The name is not a session name, sessions are refused or the session exists.
    fn save_session(&mut self, name: &str, windows: &[u64], replace: bool) -> Result<(), AppError>;
    fn cancel_session(&mut self);
    /// # Errors
    /// Registration, persistence or a conflicting shortcut.
    fn bind_session(&mut self, name: &str, keys: &str) -> Result<(), AppError>;
    /// Restores the session `name`; the saved setting says whether missing applications
    /// are started.
    ///
    /// # Errors
    ///
    /// The name is not a session name, sessions are refused or the session does not read.
    fn restore_session(&mut self, name: &str) -> Result<(), AppError>;
    /// Renames the session `from` to `to`.
    ///
    /// # Errors
    ///
    /// A name is not a session name, sessions are refused or the rename failed.
    fn rename_session(&mut self, from: &str, to: &str) -> Result<(), AppError>;
    /// Deletes the session `name`; free, and a file that does not read alone stays.
    ///
    /// # Errors
    ///
    /// The name is not a session name or the delete failed.
    fn delete_session(&mut self, name: &str) -> Result<(), AppError>;
}

/// What the session knows about saved window sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowSessionFacts {
    pub windows: Vec<(u64, String)>,
    pub refused: Vec<String>,
    pub workspace_moves: bool,
    /// The sessions that read, in the order the folder lists them.
    pub saved: Vec<SavedSession>,
    /// The files of the folder that no session can be called, so `saved` leaves them out.
    pub misnamed_files: Vec<String>,
    /// Whether a restore runs.
    pub restoring: bool,
    /// The last restore that ended: its session and, per saved entry, the application and
    /// what restoring it did.
    pub last_restore: Option<(String, Vec<(String, RestoreOutcome)>)>,
}

/// Identity and delivery information for a computer in the selected folder.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SyncComputer {
    pub machine: String,
    pub label: String,
    pub system: Option<String>,
    pub format: u32,
    pub written_at_unix: u64,
    #[serde(default)]
    pub imported_at: Option<u64>,
}

/// The two values awaiting a decision.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SyncConflict {
    pub key: String,
    pub label: String,
    pub local: Option<serde_json::Value>,
    pub remote: Option<serde_json::Value>,
    /// The resolve argument for these two values. The session makes it: a number can change in its
    /// last digit on the way to a window in another process.
    #[serde(default)]
    pub answer_key: String,
}

/// What the session knows about folder sync.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SyncFacts {
    /// Whether the session exports and polls.
    pub enabled: bool,
    /// The folder the session syncs through, absent before one is chosen.
    pub folder: Option<String>,
    /// The label of this machine.
    pub machine: Option<String>,
    pub unreachable: bool,
    /// Whole minutes since the last export and import, absent before the first.
    pub last_export_minutes: Option<u64>,
    pub last_import_minutes: Option<u64>,
    /// The other machines seen, by label.
    pub machines: Vec<SyncComputer>,
    /// Machines whose snapshot the sync client has not delivered whole for a while.
    pub waiting: Vec<String>,
    /// The keys changed on two machines at once, awaiting a choice.
    pub conflicts: Vec<SyncConflict>,
    /// The files and folders that were missing and came back, until the user closes the notice.
    pub restored: Vec<String>,
    /// The last sync failure, already in the session's language.
    pub last_error: Option<String>,
}

/// The pages an extension contributes whose state the session holds.
pub trait PagePort {
    /// The optional state of a granted section, read from `host`.
    fn state(&self, section: SectionId, host: &dyn PageHost) -> Option<serde_json::Value>;

    /// Applies `change`, which the page of `section` sent, to `host`.
    ///
    /// # Errors
    ///
    /// The port refused or failed the change.
    fn apply(
        &self,
        host: &mut dyn PageHost,
        section: SectionId,
        change: serde_json::Value,
    ) -> Result<(), AppError>;
}

/// The pages of the core build: none, so no contributed change can be applied.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPages;

impl PagePort for NoPages {
    fn state(&self, _section: SectionId, _host: &dyn PageHost) -> Option<serde_json::Value> {
        None
    }

    fn apply(
        &self,
        _host: &mut dyn PageHost,
        _section: SectionId,
        _change: serde_json::Value,
    ) -> Result<(), AppError> {
        Err(AppError::new(message_ids::COMMAND_UNAVAILABLE))
    }
}

/// The context of one page snapshot. The revision contains no configuration text.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProfileFacts {
    pub revision: String,
    pub context: tessera_core::profiles::ContextFacts,
    pub applications: Vec<tessera_core::ApplicationIdentity>,
    pub layouts: BTreeMap<String, String>,
    pub gap: u32,
    pub padding: u32,
}

/// A menu contribution evaluated only for a granted feature.
pub trait TrayContribution {
    fn requires(&self) -> super::Feature;
    fn entries(
        &self,
        menu: &tessera_ui::toolkit::id::NodeId,
        host: &dyn PageHost,
    ) -> Vec<tessera_ui::toolkit::component::TreeNode>;
}
