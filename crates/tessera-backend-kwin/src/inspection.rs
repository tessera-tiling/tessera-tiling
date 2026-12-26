// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only inspection of a KWin Wayland session, built from the script's latest snapshot.
//!
//! `WindowDebugInfo::pid` comes from the session driver's pid chain
//! ([`crate::KwinPlatform::window_pid`]); titles and application ids come from the same
//! snapshot's metadata.

use tessera_backend::facets::{Snapshot, WindowInfo};
use tessera_backend::inspection::{RawInspectedWindow, evaluate_inspected_window};
use tessera_backend::{
    BackendError, EnvironmentDebugInfo, InspectionRequest, MonitorDebugInfo, WindowDebugInfo,
};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{WindowKind, WindowRuleSet, WindowTraits};

use crate::client::KWinIpcClient;
use crate::error::snapshot_error;

/// Name reported for the KWin window manager in inspection data.
pub const WINDOW_MANAGER_NAME: &str = "KWin";

fn describe_window(
    client: &KWinIpcClient,
    info: &WindowInfo,
    rules: &WindowRuleSet,
    request: InspectionRequest,
) -> Option<WindowDebugInfo> {
    let metadata = client.window_metadata(info.window).unwrap_or_default();
    let state = info.state;
    let mut snapshot = Window::new(
        WindowId::new(info.window.raw()),
        OutputId::new(0),
        info.membership.workspace_or(WorkspaceId::new(0)),
    );
    snapshot.observed.frame = Some(info.frame);
    snapshot.observed.client = Some(info.frame);
    snapshot.observed.identity.instance = metadata.instance.as_str().into();
    snapshot.observed.identity.class = metadata.class.as_str().into();
    snapshot.observed.identity.class_field = tessera_core::IdentityField::AppId;
    snapshot.observed.minimized = state.iconic;
    snapshot.observed.off_space = state.off_space;
    snapshot.observed.membership = info.membership.clone();
    snapshot.observed.fullscreen = state.fullscreen;
    snapshot.observed.maximized = state.maximized;
    snapshot.observed.parent = metadata.parent;
    snapshot.observed.modal = state.modal;
    snapshot.observed.fixed_size = state.fixed_size;
    let raw = RawInspectedWindow {
        id: info.window.raw(),
        title: metadata.title,
        app_name: if metadata.class.is_empty() {
            metadata.instance.clone()
        } else {
            metadata.class
        },
        application_instance: metadata.instance,
        frame: info.frame,
        frame_extents: info.extents,
        pid: client.window_pid(info.window),
        snapshot,
        kind: match metadata.window_types.first().and_then(|kind| kind.kind()) {
            Some(WindowKind::Standard) if metadata.parent.is_transient() => WindowKind::Dialog,
            Some(kind) => kind,
            None => WindowKind::SystemSurface,
        },
        traits: WindowTraits {
            modal: state.modal.is_known_true(),
            fixed_size: state.fixed_size.is_known_true(),
            off_screen: false,
        },
    };
    evaluate_inspected_window(raw, request, rules)
}

fn describe_windows(
    client: &KWinIpcClient,
    snapshot: &Snapshot,
    request: InspectionRequest,
    rules: &WindowRuleSet,
) -> Vec<WindowDebugInfo> {
    snapshot
        .windows
        .iter()
        .filter_map(|info| describe_window(client, info, rules, request))
        .collect()
}

pub(crate) fn inspect_windows(
    client: &KWinIpcClient,
    request: InspectionRequest,
    rules: &WindowRuleSet,
) -> Result<Vec<WindowDebugInfo>, BackendError> {
    let snapshot = client.fetch_snapshot().map_err(snapshot_error)?;
    Ok(describe_windows(client, &snapshot, request, rules))
}

pub(crate) fn inspect_environment(
    client: &KWinIpcClient,
) -> Result<EnvironmentDebugInfo, BackendError> {
    let snapshot = client.fetch_snapshot().map_err(snapshot_error)?;
    let named = snapshot.workspace_names.iter().any(|name| !name.is_empty());
    Ok(EnvironmentDebugInfo {
        window_manager: Some(WINDOW_MANAGER_NAME.to_owned()),
        current_desktop: Some(snapshot.workspace.raw()),
        desktop_count: u32::try_from(snapshot.workspaces.len()).unwrap_or(u32::MAX),
        desktop_names: if named {
            snapshot.workspace_names.clone()
        } else {
            Vec::new()
        },
        details: Vec::new(),
        active_window: snapshot.active_window.map(|window| window.raw()),
        monitors: snapshot
            .outputs
            .iter()
            .filter_map(|output| {
                Some(MonitorDebugInfo {
                    name: output.connector.clone()?,
                    primary: output.primary,
                    frame: output.frame?,
                })
            })
            .collect(),
    })
}
