// SPDX-License-Identifier: GPL-3.0-or-later
//! Virtual-desktop bookkeeping: stable workspace ids for the desktop GUIDs windows name.

use std::collections::{BTreeMap, HashSet};

use tessera_core::WorkspaceId;

use super::WindowsUser32Session;
use crate::client::Win32Client;
use crate::types::{DesktopGuid, Hwnd, Win32WindowRecord};

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    /// The workspace id the core gives the desktop `guid`, allocated on first sight.
    pub fn get_or_register_desktop(&self, guid: DesktopGuid) -> WorkspaceId {
        let workspace = self.desktops.borrow_mut().id_for(guid);
        self.live_desktops.borrow_mut().insert(workspace, guid);
        workspace
    }

    /// Gives the desktops the ids they had in an earlier session, in place of those this session
    /// gave them. A key that is no GUID names no desktop.
    pub(super) fn restore_desktops(
        &self,
        known: &BTreeMap<String, WorkspaceId>,
        next: WorkspaceId,
    ) {
        let known = known
            .iter()
            .filter_map(|(key, id)| Some((DesktopGuid::from_text(key)?, *id)));
        self.desktops.borrow_mut().restore(known, next);
        self.live_desktops.borrow_mut().clear();
        self.snapshot_cache.clear();
        // No window names the desktop the user is on yet: it must not pass for a known one.
        self.active_workspace.set(next);
    }

    /// Lists the desktops of `live` and the one the user is on, which may be empty. A desktop no
    /// window names leaves the list: the system does not say whether it is closed or empty. It
    /// keeps its id for when a window names it again.
    pub(super) fn retain_desktops(&self, live: &HashSet<DesktopGuid>, active: WorkspaceId) {
        let mut found: Vec<_> = live.iter().copied().collect();
        found.sort_unstable();
        for guid in found {
            self.get_or_register_desktop(guid);
        }
        self.live_desktops
            .borrow_mut()
            .retain(|ws, guid| live.contains(guid) || *ws == active);
    }

    /// Desktops still alive, by ascending id; a new one before any window named one.
    pub(super) fn known_workspaces(&self) -> Vec<WorkspaceId> {
        let live = self.live_desktops.borrow();
        if live.is_empty() {
            return vec![self.active_workspace.get()];
        }
        live.keys().copied().collect()
    }

    /// The GUID of each desktop [`Self::known_workspaces`] lists; none before any window named one.
    pub(super) fn workspace_keys(&self) -> Vec<String> {
        let live = self.live_desktops.borrow();
        live.values().map(ToString::to_string).collect()
    }

    /// The system names no desktop; the app shows its localized numbered label (as on macOS).
    pub(super) fn workspace_names(workspaces: &[WorkspaceId]) -> Vec<String> {
        vec![String::new(); workspaces.len()]
    }
}

/// The virtual desktop the user is on, as the enumerated windows tell it: the foreground
/// window's when it names one, else the first listed window's. Pinned windows name none.
pub(super) fn active_desktop(
    foreground: Option<Hwnd>,
    windows: &[Win32WindowRecord],
) -> Option<DesktopGuid> {
    foreground
        .and_then(|fg| windows.iter().find(|w| w.hwnd == fg))
        .and_then(|w| w.desktop_id.known().copied().flatten())
        .or_else(|| {
            windows
                .iter()
                .find_map(|w| w.desktop_id.known().copied().flatten())
        })
}
