// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavior changes from the preferences window: commands, the mouse, window moves, the
//! overflow rule and the MCP listener.

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_ui::preferences::McpListenerState;

/// Applies a change to what Tessera does with windows, the mouse and its integrations.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        // `tessera-ui` presents the window itself before reporting this.
        PreferencesChange::OpenPreferences => Ok(None),
        PreferencesChange::FocusMain => {
            dispatch(session, Command::FocusMain)?;
            Ok(None)
        }
        // Core owns the default direction for this undirected UI command.
        PreferencesChange::SwapFocused => {
            dispatch(
                session,
                Command::Swap(tessera_core::commands::DEFAULT_SWAP_DIRECTION),
            )?;
            Ok(None)
        }
        // The same command the tray's toggle runs.
        PreferencesChange::SetTilingEnabled(on) => {
            dispatch(
                session,
                if on {
                    Command::EnableTiling
                } else {
                    Command::DisableTiling
                },
            )?;
            Ok(None)
        }
        PreferencesChange::ShowShortcuts => {
            dispatch(session, Command::ShowShortcuts)?;
            Ok(None)
        }
        PreferencesChange::Relaunch => {
            dispatch(session, Command::Relaunch)?;
            Ok(None)
        }
        // The poll loop sees the flag and stops the controller as it does for the tray's Quit.
        // The snapshot lives with the MCP host: the poll loop restores it once it sees the flag.
        PreferencesChange::UndoLastAgentAction => {
            session
                .process_requests
                .insert(ProcessRequest::UndoAgentAction);
            Ok(None)
        }
        PreferencesChange::Quit => {
            session.process_requests.insert(ProcessRequest::Quit);
            Ok(None)
        }
        PreferencesChange::SetMouseFollowsFocus(val) => {
            session.update_prefs(|p| p.mouse_follows_focus = val)?;
            Ok(None)
        }
        PreferencesChange::SetFocusFollowsMouse(val) => {
            session.update_prefs(|p| p.focus_follows_mouse = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetMouseSwapsWindows(val) => {
            session.update_prefs(|p| p.mouse_swaps_windows = val)?;
            Ok(None)
        }
        PreferencesChange::SetMouseResizesWindows(val) => {
            session.update_prefs(|p| p.mouse_resizes_windows = val)?;
            Ok(None)
        }
        PreferencesChange::SetWindowMaxCount(count) => {
            session.store.config.window_max_count = count;
            session.save_or_keep()?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetNewWindowsToMain(val) => {
            session.update_prefs(|p| p.new_windows_to_main = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetReturnMonitor(val) => {
            session.update_prefs(|p| p.return_windows_with_monitor = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetFollowSpaceThrownWindows(val) => {
            session.update_prefs(|p| p.follow_space_thrown_windows = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        PreferencesChange::SetWorkspaceAutoBackAndForth(val) => {
            session.update_prefs(|p| p.workspace_auto_back_and_forth = val)?;
            session.project(ProjectionCause::PreferenceChange)?;
            Ok(None)
        }
        // The core's per-window move: it refuses a window or an area it does
        // not know, and decides whether the view follows from the
        // `follow-space-thrown-windows` preference.
        PreferencesChange::MoveWindowToArea { window, area } => {
            use tessera_backend::BackendOperation;
            if !session
                .backend
                .capabilities()
                .is_available(BackendOperation::WindowWorkspaceMove)
            {
                return Err(AppError::with_detail(
                    AppError::operation_diagnostic_message_id(
                        tessera_backend::DiagnosticCode::OperationAbsent,
                    ),
                    BackendOperation::WindowWorkspaceMove.as_str(),
                ));
            }
            dispatch(
                session,
                Command::MoveWindowToWorkspace {
                    window,
                    workspace: CoreWorkspaceId::new(area),
                },
            )?;
            if session.state.policy.follow_space_thrown_windows {
                follow_with_own_windows(session, window, area);
            }
            Ok(None)
        }
        // The alternative to the area move: the core's per-window output move. An adapter
        // without the window move refuses it instead of reporting success.
        PreferencesChange::MoveWindowToMonitor { window, output } => {
            use tessera_backend::BackendOperation;
            if !session
                .backend
                .capabilities()
                .is_available(BackendOperation::WindowMove)
            {
                return Err(unsupported("areas.monitor-move"));
            }
            dispatch(
                session,
                Command::MoveWindowToOutput {
                    window,
                    output: OutputId::new(output),
                },
            )?;
            Ok(None)
        }
        PreferencesChange::SetOverflowPolicy(policy) => {
            session.update_prefs(|p| p.overflow_policy = policy)?;
            // The policy changed, so the windows that were learned against the
            // old one are re-tiled under the new one.
            session.retile_all(RelayoutCause::Preferences)?;
            Ok(None)
        }
        PreferencesChange::SetOverflowHudWarning(enabled) => {
            session.update_prefs(|p| p.overflow_hud_warning = enabled)?;
            Ok(None)
        }
        PreferencesChange::SetWindowSessionsLaunch(enabled) => {
            session.update_prefs(|p| p.window_sessions_launch = enabled)?;
            Ok(None)
        }
        PreferencesChange::SetMcpEnabled(val) => {
            session.update_prefs(|p| p.mcp_enabled = val)?;
            // "On" may be what the file already says: after a failed start it asks for another.
            if val && session.mcp.listener == McpListenerState::Failed {
                session.process_requests.insert(ProcessRequest::RetryMcp);
            }
            Ok(None)
        }
        PreferencesChange::SetMcpPermissions { mode, tools } => {
            let offered = session.extensions().mcp_tools();
            // A name the file already holds may stay, also one this build no longer knows: an
            // edit of another box must not fail because of it.
            let stored = session.config().mcp_allowed_tools();
            if tools.iter().any(|name| {
                !offered.iter().any(|tool| tool.name == *name) && !stored.contains(name)
            }) {
                return Err(unsupported("mcp-allowed-tools"));
            }
            // A right the file does not hold never takes effect: the change goes back, and
            // `retain_revocations` keeps the part that takes rights away.
            let previous = session.store.config.clone();
            session.store.edit_prefs(|p| {
                p.mcp_mode = mode;
                p.mcp_allowed_tools = tools;
            })?;
            session.store.save_or_restore(previous)?;
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

/// The lookup of Tessera's own windows failed after the move had landed.
const LOG_OWN_WINDOWS_LOOKUP_FAILED: &str = "log-warning-open-windows-snapshot-failed";

/// Takes Tessera's own windows (the Preferences, with its destination card and
/// undo toast) to `area` after the user's move, which already succeeded. This
/// is best effort: a failure is logged and never undoes or fails that move.
fn follow_with_own_windows(session: &mut App, moved: WindowId, area: u32) {
    let own = session.backend.inspection().and_then(|inspection| {
        inspection.windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Redacted,
            },
            &session.store.config.rule_set(),
        )
    });
    let own = match own {
        Ok(windows) => windows,
        Err(error) => {
            tracing::warn!(%error, "{}", session.localizer().text(LOG_OWN_WINDOWS_LOOKUP_FAILED));
            return;
        }
    };
    for window in own
        .into_iter()
        .filter(super::placement::open_windows::is_tessera_window)
        .filter(|window| WindowId::new(window.id) != moved)
    {
        if let Err(error) = dispatch(
            session,
            Command::MoveWindowToWorkspace {
                window: WindowId::new(window.id),
                workspace: CoreWorkspaceId::new(area),
            },
        ) {
            tracing::warn!(
                code = %error.message_id(),
                "{}",
                error.render(session.localizer())
            );
        }
    }
}

/// Never activate a new grant on a failed write. Mixed edits keep only the intersection, which
/// the next save writes to the file.
pub(super) fn retain_revocations(
    session: &mut App,
    mode: tessera_settings::McpMode,
    tools: &[String],
) {
    keep_revocations(session, mode, tools);
    session.store.save_what_differs(session.clock.now());
}

fn keep_revocations(session: &mut App, mode: tessera_settings::McpMode, tools: &[String]) {
    use tessera_settings::McpMode;
    let config = session.config();
    let old = config.mcp_allowed_tools();
    let effective = if mode == McpMode::ReadOnly {
        mode
    } else {
        config.mcp_mode()
    };
    let mut kept = if tools.is_empty() {
        old.clone()
    } else {
        tools
            .iter()
            .filter(|name| old.is_empty() || old.contains(name))
            .cloned()
            .collect()
    };
    let offered = session.extensions().mcp_tools();
    // Reject the invalid list independently of the mode revocation.
    if kept
        .iter()
        .any(|name| !old.contains(name) && !offered.iter().any(|tool| tool.name == *name))
    {
        let _ = session.store.edit_prefs(|p| p.mcp_mode = effective);
        return;
    }
    let disjoint = !tools.is_empty() && kept.is_empty();
    if disjoint {
        kept = old.clone();
    }
    let _ = session.store.edit_prefs(|p| {
        p.mcp_mode = effective;
        p.mcp_allowed_tools = kept;
        if disjoint {
            p.mcp_enabled = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use tessera_ui::preferences::{McpToolRow, PreferencesChange};

    use crate::wiring::preferences::apply_change;
    use crate::wiring::session_helpers::session_with_config;

    /// A stored name no extension contributes grants nothing; it stays while another tool is
    /// edited and can be taken out, and no second one can be added.
    #[test]
    fn a_stored_unknown_name_does_not_refuse_the_edit_of_another_tool() {
        let allow = |names: &[&str]| PreferencesChange::SetMcpPermissions {
            mode: tessera_settings::McpMode::Control,
            tools: names.iter().map(|name| (*name).to_owned()).collect(),
        };
        let (_dir, mut session) = session_with_config("mcp-allowed-tools: [removed_tool]\n");
        session.extensions = crate::Extensions::none().with_mcp_tools([McpToolRow {
            name: "list_windows".to_owned(),
            mutates: false,
        }]);
        apply_change(&mut session, allow(&["removed_tool", "list_windows"])).unwrap();
        assert_eq!(
            session.config().mcp_allowed_tools(),
            ["removed_tool", "list_windows"]
        );
        apply_change(&mut session, allow(&["list_windows"])).unwrap();
        apply_change(&mut session, allow(&["list_windows", "removed_tool"])).unwrap_err();
        assert_eq!(session.config().mcp_allowed_tools(), ["list_windows"]);
    }

    /// Only a tool the extensions of the build contribute can be allowed; the
    /// core build contributes none, so it refuses every name and keeps the file.
    #[test]
    fn only_a_contributed_mcp_tool_can_be_allowed() {
        let allow = |name: &str| PreferencesChange::SetMcpPermissions {
            mode: tessera_settings::McpMode::Control,
            tools: vec![name.to_owned()],
        };
        let (_dir, mut session) = session_with_config("");
        session.extensions = crate::Extensions::none();
        let error = apply_change(&mut session, allow("list_windows")).unwrap_err();
        assert_eq!(error.message_id(), crate::message_ids::PREFERENCES_CHANGE);
        assert!(session.config().mcp_allowed_tools().is_empty());

        session.extensions = crate::Extensions::none().with_mcp_tools([McpToolRow {
            name: "list_windows".to_owned(),
            mutates: false,
        }]);
        apply_change(&mut session, allow("list_windows")).unwrap();
        assert_eq!(session.config().mcp_allowed_tools(), ["list_windows"]);
        apply_change(&mut session, allow("focus_window")).unwrap_err();
    }

    #[test]
    fn mcp_unknown_tool_cannot_prevent_read_only_revocation() {
        let (_dir, mut session) = session_with_config("mcp-mode: control\n");
        let change = PreferencesChange::SetMcpPermissions {
            mode: tessera_settings::McpMode::ReadOnly,
            tools: vec!["unknown".into()],
        };
        apply_change(&mut session, change).unwrap_err();
        assert_eq!(
            session.config().mcp_mode(),
            tessera_settings::McpMode::ReadOnly
        );
        assert!(session.config().mcp_allowed_tools().is_empty());
    }

    #[test]
    fn mcp_failed_save_revokes_control_immediately() {
        let (dir, mut session) = session_with_config("mcp-mode: control\n");
        session.extensions = crate::Extensions::none().with_mcp_tools([McpToolRow {
            name: "focus_window".into(),
            mutates: true,
        }]);
        let path = dir.path().join("tessera.yml");
        std::fs::rename(&path, dir.path().join("original")).unwrap();
        std::fs::create_dir(&path).unwrap();
        let change = PreferencesChange::SetMcpPermissions {
            mode: tessera_settings::McpMode::ReadOnly,
            tools: vec![],
        };
        apply_change(&mut session, change.clone()).unwrap_err();
        assert_eq!(
            session.config().mcp_mode(),
            tessera_settings::McpMode::ReadOnly
        );
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(dir.path().join("original"), &path).unwrap();
        apply_change(&mut session, change).unwrap();
        assert!(
            !std::fs::read_to_string(path)
                .unwrap()
                .contains("mcp-mode: control")
        );
    }

    #[test]
    fn mcp_permissions_failed_write_preserves_both_values() {
        let (dir, mut session) =
            session_with_config("mcp-mode: read-only\nmcp-allowed-tools: [old]\n");
        let path = dir.path().join("tessera.yml");
        let original = std::fs::read(&path).unwrap();
        let backup = dir.path().join("original");
        std::fs::rename(&path, &backup).unwrap();
        std::fs::create_dir(&path).unwrap();
        let change = PreferencesChange::SetMcpPermissions {
            mode: tessera_settings::McpMode::Control,
            tools: vec![],
        };
        apply_change(&mut session, change.clone()).unwrap_err();
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(backup, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(
            session.config().mcp_mode(),
            tessera_settings::McpMode::ReadOnly
        );
        assert_eq!(session.config().mcp_allowed_tools(), ["old"]);
        apply_change(&mut session, change).unwrap();
        assert!(session.config().mcp_allowed_tools().is_empty());
    }
}
