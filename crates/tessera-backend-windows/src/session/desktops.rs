// SPDX-License-Identifier: GPL-3.0-or-later
//! Virtual-desktop bookkeeping: stable workspace ids for the desktop GUIDs windows name.

use std::collections::HashSet;

use tessera_core::WorkspaceId;

use super::WindowsUser32Session;
use crate::client::Win32Client;
use crate::types::{DesktopGuid, Hwnd, Win32WindowRecord};

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    /// The workspace id the core gives the desktop `guid`, allocated on first sight.
    pub fn get_or_register_desktop(&self, guid: DesktopGuid) -> WorkspaceId {
        self.desktops.borrow_mut().id_for(guid)
    }

    /// Forgets the desktops no window names any more (the user closed them), except the one the
    /// user is on, which may be empty. The others keep their ids; an id is never given twice.
    pub(super) fn retain_desktops(&self, live: &HashSet<DesktopGuid>, active: WorkspaceId) {
        self.desktops
            .borrow_mut()
            .retain(|guid, ws| live.contains(guid) || ws == active);
    }

    /// Desktops still alive, by ascending id; desktop 1 before any window named one.
    pub(super) fn known_workspaces(&self) -> Vec<WorkspaceId> {
        let mut known = self.desktops.borrow().live();
        if known.is_empty() {
            known.push(WorkspaceId::FIRST);
        }
        known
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
