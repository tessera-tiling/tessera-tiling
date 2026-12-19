// SPDX-License-Identifier: GPL-3.0-or-later
//! The JSON line of one control command, as the client writes it and the port reads it.

use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub(super) enum WireCommand {
    Reload,
    RunAction {
        action: String,
    },
    /// A second start hands off to the running instance: open its Preferences window.
    OpenPreferences,
    /// Turns the connection into a long-lived preferences session
    /// ([`super::preferences_session`]).
    PreferencesSession,
    ReadSync,
    SetSyncFolder {
        folder: String,
    },
    DisableSync,
    SyncNow,
    ResolveSyncConflict {
        key: String,
        take_remote: bool,
    },
    ReadLayoutSuggestions,
    ApplyLayoutSuggestion {
        output: String,
    },
    ReadProfiles,
    /// `None` hands the choice back to the profile conditions.
    UseProfile {
        name: Option<String>,
    },
    /// Re-reads the licence file and answers the access it gives.
    ReloadAccess,
    SaveSession {
        name: String,
        replace: bool,
    },
    RestoreSession {
        name: String,
        launch: bool,
    },
    ReadSessions,
    /// The conciliator's view: the orders it holds and the divergences it found.
    ReadReconciliation,
    DeleteSession {
        name: String,
        force: bool,
    },
    RenameSession {
        from: String,
        to: String,
    },
}

impl WireCommand {
    pub(super) fn to_json_line(&self, token: Option<&str>) -> String {
        let mut obj = match self {
            Self::Reload => json!({ "op": "reload" }),
            Self::RunAction { action } => json!({ "op": "run_action", "action": action }),
            Self::OpenPreferences => json!({ "op": "open_preferences" }),
            Self::PreferencesSession => json!({ "op": "preferences_session" }),
            Self::ReadSync => json!({ "op": "read_sync" }),
            Self::SetSyncFolder { folder } => json!({ "op": "set_sync_folder", "folder": folder }),
            Self::DisableSync => json!({ "op": "disable_sync" }),
            Self::SyncNow => json!({ "op": "sync_now" }),
            Self::ResolveSyncConflict { key, take_remote } => json!({
                "op": "resolve_sync_conflict",
                "key": key,
                "take_remote": take_remote,
            }),
            Self::ReadLayoutSuggestions => json!({ "op": "read_layout_suggestions" }),
            Self::ApplyLayoutSuggestion { output } => {
                json!({ "op": "apply_layout_suggestion", "output": output })
            }
            Self::ReadProfiles => json!({ "op": "read_profiles" }),
            Self::UseProfile { name } => json!({ "op": "use_profile", "name": name }),
            Self::ReloadAccess => json!({ "op": "license_reload" }),
            Self::SaveSession { name, replace } => {
                json!({ "op": "save_session", "name": name, "replace": replace })
            }
            Self::RestoreSession { name, launch } => {
                json!({ "op": "restore_session", "name": name, "launch": launch })
            }
            Self::ReadSessions => json!({ "op": "read_sessions" }),
            Self::ReadReconciliation => json!({ "op": "read_reconciliation" }),
            Self::DeleteSession { name, force } => {
                json!({ "op": "delete_session", "name": name, "force": force })
            }
            Self::RenameSession { from, to } => {
                json!({ "op": "rename_session", "from": from, "to": to })
            }
        };
        if let Some(tok) = token
            && let Some(map) = obj.as_object_mut()
        {
            map.insert("token".to_owned(), Value::String(tok.to_owned()));
        }
        obj.to_string()
    }

    pub(super) fn parse_line(line: &str) -> Option<(Option<String>, Self)> {
        let value: Value = serde_json::from_str(line.trim()).ok()?;
        let token = value
            .get("token")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let op = value.get("op").and_then(Value::as_str)?;
        let text = |key| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let flag = |key| value.get(key).and_then(Value::as_bool).unwrap_or(false);
        let cmd = match op {
            "reload" => Self::Reload,
            "run_action" => {
                let action = value.get("action").and_then(Value::as_str)?.to_owned();
                Self::RunAction { action }
            }
            "open_preferences" => Self::OpenPreferences,
            "preferences_session" => Self::PreferencesSession,
            "read_sync" => Self::ReadSync,
            "set_sync_folder" => Self::SetSyncFolder {
                folder: value.get("folder").and_then(Value::as_str)?.to_owned(),
            },
            "disable_sync" => Self::DisableSync,
            "sync_now" => Self::SyncNow,
            "resolve_sync_conflict" => Self::ResolveSyncConflict {
                key: value.get("key").and_then(Value::as_str)?.to_owned(),
                take_remote: value.get("take_remote").and_then(Value::as_bool)?,
            },
            "read_layout_suggestions" => Self::ReadLayoutSuggestions,
            "apply_layout_suggestion" => {
                let output = value.get("output").and_then(Value::as_str)?.to_owned();
                Self::ApplyLayoutSuggestion { output }
            }
            "read_profiles" => Self::ReadProfiles,
            "use_profile" => Self::UseProfile {
                name: value.get("name").and_then(Value::as_str).map(str::to_owned),
            },
            "license_reload" => Self::ReloadAccess,
            "save_session" => Self::SaveSession {
                name: text("name")?,
                replace: flag("replace"),
            },
            "restore_session" => Self::RestoreSession {
                name: text("name")?,
                launch: flag("launch"),
            },
            "read_sessions" => Self::ReadSessions,
            "read_reconciliation" => Self::ReadReconciliation,
            "delete_session" => Self::DeleteSession {
                name: text("name")?,
                force: flag("force"),
            },
            "rename_session" => Self::RenameSession {
                from: text("from")?,
                to: text("to")?,
            },
            _ => return None,
        };
        Some((token, cmd))
    }
}
