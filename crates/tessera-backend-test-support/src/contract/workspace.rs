// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace cases: enumeration, activation, moves, sticky, stacking.

use super::{ContractFixture, ContractSubject};
use tessera_backend::facets::{
    WindowInfo, WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::BackendError;
use tessera_backend::{WindowId, WindowWorkspaceMoveOutcome, WorkspaceActivationOutcome};
use tessera_core::WorkspaceId;
use tessera_core::observed::{Observed, WindowMembership};

use super::fakes::FacetDriver;
use super::session::{ProbeError, settle, settled_window};
/// Opaque background color used by the shared workspace contract.
pub const OPAQUE_BACKGROUND: [u8; 3] = [0x1c, 0x1c, 0x1f];

/// The workspace list must be non-empty, unique, contain the active workspace, and be the list
/// and the active workspace the platform holds.
pub(super) fn workspace_list_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(enumeration) = subject.workspace_enumeration else {
        return vec!["workspace.operation-missing".to_owned()];
    };
    let listed = match enumeration.workspaces() {
        Ok(listed) => listed,
        Err(error) => return vec![format!("workspace.list-failed: {error}")],
    };
    let mut found = Vec::new();
    if listed.is_empty() {
        found.push("workspace.no-workspaces".to_owned());
    }
    let mut unique = listed.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != listed.len() {
        found.push("workspace.duplicate-workspaces".to_owned());
    }
    let active = enumeration.active();
    match &active {
        Ok(active) if listed.contains(active) => {}
        other => found.push(format!("workspace.active-not-listed: {other:?}")),
    }
    match (&fixture.native.workspaces, fixture.native.active_workspace) {
        (Some(native), Some(native_active)) => {
            if *native != listed {
                found.push(format!(
                    "workspace.list-misreported: native {native:?}, listed {listed:?}"
                ));
            }
            if let Ok(active) = active
                && active != native_active
            {
                found.push(format!(
                    "workspace.active-misreported: native {native_active:?}, read {active:?}"
                ));
            }
        }
        _ => found.push("workspace.list-not-judged: no native workspaces".to_owned()),
    }
    found
}

/// The workspaces and the active one as the session reports them now: through its next
/// inventory, or else through the enumeration facet.
fn workspace_view(
    subject: &ContractSubject<'_>,
) -> Result<(Vec<WorkspaceId>, WorkspaceId), ProbeError> {
    if let Some(driver) = subject.driver {
        // Changing the workspace produces events; draining them is what a caller
        // does between two inventories.
        let _ = driver.events();
        let snapshot = driver.snapshot().map_err(|source| ProbeError::Inventory {
            rule: "workspace",
            source,
        })?;
        return Ok((snapshot.workspaces, snapshot.workspace));
    }
    let enumeration = subject
        .workspace_enumeration
        .ok_or(ProbeError::OperationMissing)?;
    let listed = enumeration
        .workspaces()
        .map_err(ProbeError::WorkspaceList)?;
    let active = enumeration.active().map_err(ProbeError::WorkspaceList)?;
    Ok((listed, active))
}

/// Every reported switch must become observable, and an unknown workspace is
/// never switched to.
pub(super) fn workspace_activate_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(activation) = subject.workspace_activation else {
        return vec!["workspace.operation-missing".to_owned()];
    };
    let listed = match workspace_view(subject) {
        Ok((listed, _)) => listed,
        Err(error) => return vec![error.to_string()],
    };
    let active = || workspace_view(subject).map(|(_, active)| active);
    let mut found = Vec::new();
    for workspace in &listed {
        match activation.activate(*workspace) {
            Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => {}
            Ok(_) | Err(_) => {
                found.push(format!(
                    "workspace.activate-not-observed: {}: request failed",
                    workspace.raw()
                ));
                continue;
            }
        }
        if !settle(subject.timeline(), || active() == Ok(*workspace)) {
            found.push(format!(
                "workspace.activate-not-observed: {}: {:?}",
                workspace.raw(),
                active()
            ));
        }
    }
    let before = active();
    if matches!(
        activation.activate(fixture.unknown_workspace),
        Ok(OperationResult::Applied { .. })
    ) {
        found.push("workspace.activate-unknown-accepted".to_owned());
    }
    if active() == Ok(fixture.unknown_workspace) && before != Ok(fixture.unknown_workspace) {
        found.push("workspace.activate-unknown-applied".to_owned());
    }
    found
}

/// Every reported move must show in the inventory, and an unknown workspace is
/// never moved to.
pub(super) fn workspace_move_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(moving) = subject.window_workspace_move else {
        return vec!["workspace.operation-missing".to_owned()];
    };
    let listed = match workspace_view(subject) {
        Ok((listed, _)) => listed,
        Err(error) => return vec![error.to_string()],
    };
    let mut found = Vec::new();
    for workspace in &listed {
        match moving.move_window_to(fixture.window, *workspace) {
            Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => {}
            Ok(_) | Err(_) => {
                found.push(format!("workspace.move-failed: {}", workspace.raw()));
                continue;
            }
        }
        if let Some(driver) = subject.driver {
            let shown = |info: &WindowInfo| info.membership == WindowMembership::One(*workspace);
            match settled_window(
                subject.timeline(),
                driver,
                fixture.window,
                "workspace",
                shown,
            ) {
                Ok(Some(info)) if shown(&info) => {}
                Ok(seen) => found.push(format!(
                    "workspace.move-not-observed: {}: {:?}",
                    workspace.raw(),
                    seen.map(|info| info.membership)
                )),
                Err(error) => found.push(error.to_string()),
            }
        } else {
            // Without the inventory there is nothing to observe the move in: a delivered
            // request is not an applied change.
            found.push(format!(
                "workspace.move-not-observed: {}: no session to read back",
                workspace.raw()
            ));
        }
    }
    if matches!(
        moving.move_window_to(fixture.window, fixture.unknown_workspace),
        Ok(OperationResult::Applied { .. })
    ) {
        found.push("workspace.move-unknown-accepted".to_owned());
    }
    found
}

/// Pinning the window and unpinning it again must both show in the inventory.
pub(super) fn sticky_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    let Some(sticky) = subject.window_sticky else {
        return vec!["workspace.operation-missing".to_owned()];
    };
    let mut found = Vec::new();
    for pinned in [true, false] {
        match sticky.set_window_sticky(fixture.window, pinned) {
            Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => {}
            other => {
                found.push(format!("workspace.sticky-error: {pinned}: {other:?}"));
                continue;
            }
        }
        if let Some(driver) = subject.driver {
            let shown = |info: &WindowInfo| {
                info.state.sticky == Observed::Known(pinned)
                    && info.membership.is_sticky() == pinned
            };
            match settled_window(
                subject.timeline(),
                driver,
                fixture.window,
                "workspace",
                shown,
            ) {
                Ok(Some(info)) if shown(&info) => {}
                Ok(seen) => found.push(format!(
                    "workspace.sticky-not-observed: {pinned}: {:?}",
                    seen.map(|info| (info.state.sticky, info.membership))
                )),
                Err(error) => found.push(error.to_string()),
            }
        } else {
            // Without the inventory there is nothing to observe the pin in: a delivered
            // request is not an applied change.
            found.push(format!(
                "workspace.sticky-not-observed: {pinned}: no session to read back"
            ));
        }
    }
    found
}

/// Keeping the window above the others must be answered as done or pending, never as
/// unsupported or refused, by a session that offers the facet.
pub(super) fn above_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    let Some(above) = subject.window_above else {
        return vec!["stacking.operation-missing".to_owned()];
    };
    match above.keep_window_above(fixture.window) {
        Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => {}
        other => return vec![format!("stacking.above-error: {other:?}")],
    }
    // A delivered request proves nothing: the platform itself must show the window above, within
    // the settle deadline a `Partial` answer leaves it.
    if settle(subject.timeline(), || {
        matches!(above.window_is_above(fixture.window), Ok(Some(true)))
    }) {
        return Vec::new();
    }
    vec![format!(
        "stacking.above-not-observed: {:?}",
        above.window_is_above(fixture.window)
    )]
}

/// Setting the background must be answered as done or delivered-but-unobserved, never as
/// unsupported or refused, by a session that offers the facet; a request answered as done
/// must show the colour it asked for.
pub(super) fn background_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(background) = subject.window_background else {
        return vec!["stacking.background-operation-missing".to_owned()];
    };
    match background.set_opaque_background(fixture.window, OPAQUE_BACKGROUND) {
        Ok(OperationResult::Partial { .. }) => Vec::new(),
        Ok(OperationResult::Applied { .. }) => {
            match background.window_background_rgb(fixture.window) {
                Ok(Some(rgb)) if rgb == OPAQUE_BACKGROUND => Vec::new(),
                other => vec![format!("stacking.background-not-observed: {other:?}")],
            }
        }
        other => vec![format!("stacking.background-error: {other:?}")],
    }
}

impl WorkspaceEnumeration for FacetDriver {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        Ok(vec![self.snapshot.workspace])
    }

    fn active(&self) -> Result<WorkspaceId, BackendError> {
        Ok(self.snapshot.workspace)
    }
}

impl WorkspaceActivation for FacetDriver {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: WorkspaceActivationOutcome::Executed { workspace },
            at: self.now(),
        })
    }
}

impl WindowWorkspaceMove for FacetDriver {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: WindowWorkspaceMoveOutcome::Executed { window, workspace },
            at: self.now(),
        })
    }
}
