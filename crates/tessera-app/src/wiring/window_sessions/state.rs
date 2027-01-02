// SPDX-License-Identifier: GPL-3.0-or-later
//! The window-session restore state: the sessions context, the restore in
//! progress, if any, and the report of the last one that ended.
use super::*;

/// Where sessions are saved, what launches missing applications, the restore in
/// progress, if any, and the report of the last one that ended.
pub(in crate::wiring) struct WindowSessions {
    pub(super) dir: Option<PathBuf>,
    pub(super) launcher: Rc<dyn Launcher>,
    pub(super) active: Option<ActiveRestore>,
    pub(super) last: Option<LastRestore>,
    /// Why the window system denied the latest frame request of a window.
    pub(in crate::wiring) denied: BTreeMap<WindowId, tessera_backend::DiagnosticCode>,
    pub(in crate::wiring) bindings: Vec<String>,
    pub(in crate::wiring) card: bool,
    pub(super) dismiss: Option<Instant>,
}

/// The last restore that ended: its session, the application of each entry and its report.
pub(in crate::wiring) struct LastRestore {
    pub(super) name: SessionName,
    pub(super) apps: Vec<String>,
    pub(super) report: RestoreReport,
}

impl WindowSessions {
    pub(in crate::wiring) fn new(dir: Option<PathBuf>, launcher: Rc<dyn Launcher>) -> Self {
        Self {
            dir,
            launcher,
            active: None,
            last: None,
            denied: BTreeMap::new(),
            bindings: Vec::new(),
            card: false,
            dismiss: None,
        }
    }
}

pub(in crate::wiring) struct ActiveRestore {
    pub(super) saved: SavedSession,
    pub(super) name: SessionName,
    pub(super) started: Instant,
    pub(super) quiet_since: Instant,
    pub(super) launcher: Rc<dyn Launcher>,
    pub(super) launch: bool,
    pub(super) launched: bool,
    pub(super) app_ids: BTreeMap<WindowId, Option<String>>,
    pub(super) run: RestoreRun,
    /// The entries being placed.
    pub(super) placing: BTreeMap<usize, PlacingEntry>,
}

impl ActiveRestore {
    pub(super) fn forget_areas(&mut self) {
        for entry in self.placing.values_mut() {
            entry.forget_area();
        }
    }
}
