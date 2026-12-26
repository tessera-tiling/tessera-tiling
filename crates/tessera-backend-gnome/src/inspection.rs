// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace reads and read-only inspection of a GNOME Shell session.
//!
//! The facets answer from the extension at the moment they are asked (nothing is cached), and
//! every decision about the answer (manageable, floating, redaction, grouping) is a pure function
//! over what the extension said, unit-tested without a Shell.

use tessera_backend::{
    BackendError, EnvironmentDebugInfo, InspectionRequest, MonitorDebugInfo, RawInspectedWindow,
    RawInspectionSource, WindowDebugInfo,
};
use tessera_core::model::{OutputId as CoreOutputId, WorkspaceId as CoreWorkspace};
use tessera_core::observed::{Observed, ParentRelation, Unobserved, Window, WindowMembership};
use tessera_core::rules::{WindowKind, WindowRuleSet, WindowTraits};

use crate::error::read_error;
use crate::protocol::GnomeInspectedWindowDto;
use crate::reads::InspectionRead;
use crate::session::lock_client;

/// Converts one DTO into a [`RawInspectedWindow`]; `None` when its frame cannot be reported
/// (the dump names the windows it can describe, a window it cannot is never invented).
fn raw_window(
    window: &GnomeInspectedWindowDto,
    active: CoreWorkspace,
) -> Option<RawInspectedWindow> {
    let id = window.id;
    let frame = window.frame.to_rect()?;
    let class = window.wm_class.clone().unwrap_or_default();
    let instance = window.wm_instance.clone().unwrap_or_default();
    let parent = ParentRelation::from(window.parent);
    let workspace = window.workspace.map(CoreWorkspace::new);
    let (state, _) = window.state.observe_on(
        workspace
            .as_ref()
            .map_or(Observed::Unknown(Unobserved::Unread), |workspace| {
                Observed::Known(std::slice::from_ref(workspace))
            }),
        active,
    );
    let kind = match window.window_type.core_role() {
        Some(_) if window.window_type.window_type().is_tileable() => {
            if parent.is_transient() {
                WindowKind::Dialog
            } else {
                WindowKind::Standard
            }
        }
        Some(role) if role.is_floating() => WindowKind::Dialog,
        Some(role) if role.is_system_surface() => WindowKind::SystemSurface,
        Some(_) | None => WindowKind::SystemSurface,
    };
    let traits = WindowTraits {
        modal: state.modal.is_known_true(),
        fixed_size: state.fixed_size.is_known_true(),
        off_screen: false,
    };
    let mut snapshot = Window::new(
        tessera_core::layout::WindowId::new(window.id),
        CoreOutputId::new(0),
        CoreWorkspace::new(window.workspace.unwrap_or(0)),
    );
    snapshot.observed.frame = Some(frame);
    snapshot.observed.client = Some(frame);
    snapshot.observed.identity.instance = instance.as_str().into();
    snapshot.observed.identity.class = class.as_str().into();
    snapshot.observed.identity.class_field = tessera_core::IdentityField::AppId;
    snapshot.observed.minimized = state.iconic;
    snapshot.observed.off_space = state.off_space;
    if state.sticky.is_known_true() {
        snapshot.observed.membership = WindowMembership::All;
    }
    snapshot.observed.fullscreen = state.fullscreen;
    snapshot.observed.maximized = state.maximized;
    snapshot.observed.parent = parent;
    snapshot.observed.modal = state.modal;
    snapshot.observed.fixed_size = state.fixed_size;
    Some(RawInspectedWindow {
        id,
        title: window.title.clone().unwrap_or_default(),
        app_name: if class.is_empty() {
            instance.clone()
        } else {
            class
        },
        application_instance: instance,
        frame,
        frame_extents: None,
        pid: window.pid,
        snapshot,
        kind,
        traits,
    })
}

/// The windows of `read` as [`RawInspectedWindow`] values, in the order the Shell listed them.
fn raw_windows_of(read: &InspectionRead) -> Vec<RawInspectedWindow> {
    read.windows
        .iter()
        .filter_map(|window| {
            let raw = raw_window(window, read.workspaces.active);
            if raw.is_none() {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::GNOME_WAYLAND_SLUG,
                    &format_args!(
                        "inspection skips a window it cannot describe window={}",
                        window.id
                    ),
                );
            }
            raw
        })
        .collect()
}

/// The shell, the workspaces and the monitors of `read`.
fn describe_environment(read: &InspectionRead) -> EnvironmentDebugInfo {
    let names = &read.workspaces.workspaces;
    EnvironmentDebugInfo {
        window_manager: read.shell.clone(),
        current_desktop: Some(read.workspaces.active.raw()),
        desktop_count: u32::try_from(names.len()).unwrap_or(u32::MAX),
        desktop_names: if names.iter().any(|entry| entry.name.is_some()) {
            names
                .iter()
                .map(|entry| entry.name.clone().unwrap_or_default())
                .collect()
        } else {
            Vec::new()
        },
        details: Vec::new(),
        active_window: read.focused_window,
        monitors: read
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
    }
}

struct ClientInspection<'a>(&'a std::sync::Mutex<crate::client::GnomeIpcClient>);

impl RawInspectionSource for ClientInspection<'_> {
    fn raw_windows(&self) -> Result<Vec<RawInspectedWindow>, BackendError> {
        let read = lock_client(self.0)
            .fetch_inspection()
            .map_err(|error| read_error("inspection", error))?;
        Ok(raw_windows_of(&read))
    }

    fn raw_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        let read = lock_client(self.0)
            .fetch_inspection()
            .map_err(|error| read_error("inspection", error))?;
        Ok(describe_environment(&read))
    }
}

pub(crate) fn inspect_windows_with(
    client: &std::sync::Mutex<crate::client::GnomeIpcClient>,
    request: InspectionRequest,
    rules: &WindowRuleSet,
) -> Result<Vec<WindowDebugInfo>, BackendError> {
    ClientInspection(client).evaluate_windows(request, rules)
}

pub(crate) fn inspect_environment_with(
    client: &std::sync::Mutex<crate::client::GnomeIpcClient>,
) -> Result<EnvironmentDebugInfo, BackendError> {
    ClientInspection(client).raw_environment()
}
