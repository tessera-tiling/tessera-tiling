// SPDX-License-Identifier: Elastic-2.0
//! What the Window sessions page knows about saved sessions, built from what the session lends,
//! and the changes the page sends back. The session files, the launcher and the licence stay in
//! the session.

use tessera_app::{AppError, PageHost};
use tessera_core::saved_session::RestoreOutcome;

/// The saved window sessions, the restore in progress and the report of the last one.
#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowSessionsPaneModel {
    pub sessions: Vec<WindowSessionRow>,
    /// The session files that are not listed, because no session can have their name.
    pub misnamed_files: Vec<String>,
    pub restoring: bool,
    pub windows: Vec<(u64, String)>,
    pub shortcuts: std::collections::BTreeMap<String, String>,
    pub refused: Vec<String>,
    pub workspace_moves: bool,
    pub report: Option<WindowSessionReport>,
}

/// One saved session: its name, how many windows it holds and when it was saved.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowSessionRow {
    pub name: String,
    pub entries: usize,
    pub saved_at: String,
}

/// The last restore that ended: its session and, per saved entry, the application and what
/// restoring it did.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowSessionReport {
    pub name: String,
    pub entries: Vec<(String, RestoreOutcome)>,
}

/// What the Window sessions page asks the session to do.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowSessionChange {
    /// Saves the open windows as the session of this name.
    Save {
        name: String,
        windows: Vec<u64>,
        replace: bool,
    },
    Shortcut {
        name: String,
        keys: String,
    },
    Cancel,
    /// Restores the saved session of this name.
    Restore(String),
    Rename {
        from: String,
        to: String,
    },
    Delete(String),
}

/// The state of the Window sessions page, read from `host`; `None` where the session keeps
/// no sessions folder.
#[must_use]
pub fn pane(host: &dyn PageHost) -> Option<WindowSessionsPaneModel> {
    let facts = host.window_sessions()?;
    let zone = jiff::tz::TimeZone::system();
    Some(WindowSessionsPaneModel {
        sessions: facts
            .saved
            .into_iter()
            .map(|saved| WindowSessionRow {
                name: saved.name.as_str().to_owned(),
                entries: saved.entries.len(),
                saved_at: i64::try_from(saved.saved_at_unix)
                    .ok()
                    .and_then(|second| jiff::Timestamp::from_second(second).ok())
                    .map(|at| {
                        at.to_zoned_datetime(zone.clone())
                            .strftime("%Y-%m-%d %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default(),
            })
            .collect(),
        misnamed_files: facts.misnamed_files,
        restoring: facts.restoring,
        windows: facts.windows,
        shortcuts: host.config().session_shortcuts(),
        refused: facts.refused,
        workspace_moves: facts.workspace_moves,
        report: facts
            .last_restore
            .map(|(name, entries)| WindowSessionReport { name, entries }),
    })
}

/// Applies `change` to `host`; the session refuses all but Delete without Pro.
///
/// # Errors
///
/// A name is not a session name, the licence does not allow sessions, or the session failed
/// the change.
pub fn apply(host: &mut dyn PageHost, change: WindowSessionChange) -> Result<(), AppError> {
    match change {
        WindowSessionChange::Save {
            name,
            windows,
            replace,
        } => host.save_session(&name, &windows, replace),
        WindowSessionChange::Shortcut { name, keys } => host.bind_session(&name, &keys),
        WindowSessionChange::Cancel => {
            host.cancel_session();
            Ok(())
        }
        WindowSessionChange::Restore(name) => host.restore_session(&name),
        WindowSessionChange::Rename { from, to } => host.rename_session(&from, &to),
        WindowSessionChange::Delete(name) => host.delete_session(&name),
    }
}
