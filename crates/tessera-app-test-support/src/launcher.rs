// SPDX-License-Identifier: GPL-3.0-or-later
//! A state-based `Launcher` fake and the contract every launcher keeps.

use std::cell::RefCell;
use std::collections::HashMap;

use pretty_assertions::assert_eq;
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};

/// Knows a fixed set of applications and records every launch it is asked for.
#[derive(Default)]
pub struct FakeLauncher {
    apps: HashMap<AppKey, LaunchHandle>,
    failure: Option<LaunchError>,
    resolved: RefCell<Vec<AppKey>>,
    launched: RefCell<Vec<LaunchHandle>>,
}

impl FakeLauncher {
    #[must_use]
    pub fn with_app(mut self, app: AppKey, handle: LaunchHandle) -> Self {
        self.apps.insert(app, handle);
        self
    }

    /// Every launch fails with `error`.
    #[must_use]
    pub fn failing_with(mut self, error: LaunchError) -> Self {
        self.failure = Some(error);
        self
    }

    pub fn resolved(&self) -> Vec<AppKey> {
        self.resolved.borrow().clone()
    }

    pub fn launched(&self) -> Vec<LaunchHandle> {
        self.launched.borrow().clone()
    }
}

impl Launcher for FakeLauncher {
    fn resolve(&self, app: &AppKey) -> Resolution {
        self.resolved.borrow_mut().push(app.clone());
        if app.field == IdentityField::ProcessName {
            return Resolution::NotFound;
        }
        self.apps
            .get(app)
            .cloned()
            .map_or(Resolution::NotFound, Resolution::Launchable)
    }

    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
        self.launched.borrow_mut().push(handle.clone());
        self.failure.clone().map_or(Ok(()), Err)
    }
}

/// `installed` must name an application `launcher` can start. A launcher may learn that an
/// application is missing only when it launches it, so a missing one is not part of the contract.
pub fn assert_launcher_contract(launcher: &dyn Launcher, installed: &AppKey) {
    let resolved = launcher.resolve(installed);
    assert!(
        matches!(resolved, Resolution::Launchable(_)),
        "{installed:?} resolved to {resolved:?}"
    );
    assert_eq!(launcher.resolve(installed), resolved, "resolve is stable");
    let process_only = AppKey {
        field: IdentityField::ProcessName,
        value: installed.value.clone(),
    };
    assert_eq!(launcher.resolve(&process_only), Resolution::NotFound);
}

/// One desktop executable and one packaged application on the disposable Windows image.
#[cfg(windows)]
pub fn windows_system_session() -> tessera_core::saved_session::SavedSession {
    use tessera_core::{
        model::OutputKey,
        saved_session::{
            SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName, SlotPlacement,
            WindowStateFlags,
        },
    };
    SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: SessionName::new("system").unwrap(),
        saved_at_unix: 1,
        entries: ["mstsc.exe", "Microsoft.Paint_8wekyb3d8bbwe!App"]
            .into_iter()
            .map(|value| SessionEntry {
                app: AppKey {
                    field: IdentityField::AppUserModelId,
                    value: value.into(),
                },
                output: OutputKey::new("primary"),
                workspace: None,
                title_pattern: None,
                slot: SlotPlacement::Floating { frame: None },
                state: WindowStateFlags::default(),
            })
            .collect(),
    }
}
