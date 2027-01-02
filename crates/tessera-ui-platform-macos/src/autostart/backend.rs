// SPDX-License-Identifier: GPL-3.0-or-later
//! Autostart behind [`crate::autostart::agent::MacOsAutostartBackend`].
//!
//! A bundled app on macOS 13+ registers itself through `SMAppService.mainApp`; anything else
//! (unbundled binary, macOS 12) reports `NotFound`, so the provider keeps using the
//! LaunchAgent plist that [`FilesystemLaunchAgentBackend`] reads and writes.

use std::path::Path;

use tessera_ui::AutostartError;
use tessera_ui::autostart::startup::SmAppServiceStatus;

use crate::autostart::agent::{
    FilesystemLaunchAgentBackend, MacOsAutostartBackend, launch_agent_label,
};

#[cfg(target_os = "macos")]
mod imp {
    use objc2_foundation::{NSBundle, NSOperatingSystemVersion, NSProcessInfo};
    use objc2_service_management::{
        SMAppService, SMAppServiceStatus as Native, kSMErrorAlreadyRegistered, kSMErrorJobNotFound,
        kSMErrorLaunchDeniedByUser,
    };
    use tessera_ui::AutostartError;

    use tessera_ui::autostart::startup::{LoginItemFailure, SmAppServiceStatus};

    fn registration_failure(code: isize) -> LoginItemFailure {
        if code == kSMErrorAlreadyRegistered as isize {
            LoginItemFailure::AlreadyRegistered
        } else if code == kSMErrorJobNotFound as isize {
            LoginItemFailure::JobNotFound
        } else if code == kSMErrorLaunchDeniedByUser as isize {
            LoginItemFailure::LaunchDenied
        } else {
            LoginItemFailure::Other
        }
    }

    fn usable() -> bool {
        const MACOS_13: NSOperatingSystemVersion = NSOperatingSystemVersion {
            majorVersion: 13,
            minorVersion: 0,
            patchVersion: 0,
        };
        // `SMAppService` is absent before macOS 13 and needs a bundle identifier.
        NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(MACOS_13)
            && NSBundle::mainBundle().bundleIdentifier().is_some()
    }

    pub fn bundle_identifier() -> Option<String> {
        NSBundle::mainBundle()
            .bundleIdentifier()
            .map(|id| id.to_string())
    }

    pub fn status() -> SmAppServiceStatus {
        if !usable() {
            return SmAppServiceStatus::NotFound;
        }
        // SAFETY: `mainAppService` and `status` take no pointers and have no preconditions on
        // macOS 13+, which `usable` verified.
        match unsafe { SMAppService::mainAppService().status() } {
            // A bundle that was never registered reads `notFound` on macOS 27 (probed), not
            // `notRegistered`; `usable` already ruled out the unbundled and pre-13 cases.
            Native::NotRegistered | Native::NotFound => SmAppServiceStatus::NotRegistered,
            Native::Enabled => SmAppServiceStatus::Enabled,
            Native::RequiresApproval => SmAppServiceStatus::RequiresApproval,
            _ => SmAppServiceStatus::NotFound,
        }
    }

    pub fn register() -> Result<(), AutostartError> {
        // SAFETY: only reached when `status` is not `NotFound`, i.e. macOS 13+ and bundled.
        unsafe { SMAppService::mainAppService().registerAndReturnError() }.or_else(|error| {
            registration_failure(error.code())
                .resolve(true, || error.localizedDescription().to_string())
        })
    }

    pub fn unregister() -> Result<(), AutostartError> {
        // SAFETY: as for `register`.
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }.or_else(|error| {
            registration_failure(error.code())
                .resolve(false, || error.localizedDescription().to_string())
        })
    }

    pub fn open_login_items() -> Result<(), AutostartError> {
        if !usable() {
            return Err(AutostartError::Unsupported("SMAppService"));
        }
        // SAFETY: a class method with no arguments, on macOS 13+ (`usable`).
        unsafe { SMAppService::openSystemSettingsLoginItems() };
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use tessera_ui::AutostartError;
    use tessera_ui::autostart::startup::SmAppServiceStatus;

    pub fn bundle_identifier() -> Option<String> {
        None
    }

    pub fn status() -> SmAppServiceStatus {
        SmAppServiceStatus::NotFound
    }

    pub fn register() -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }

    pub fn unregister() -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }

    pub fn open_login_items() -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("SMAppService"))
    }
}

/// The LaunchAgent label of the running process: the main bundle's identifier, so a test
/// bundle and the installed app never share a plist; the shipped label without a bundle.
pub fn running_launch_agent_label() -> String {
    launch_agent_label(imp::bundle_identifier().as_deref()).to_owned()
}

/// `SMAppService` autostart with the LaunchAgent plist as fallback.
#[derive(Clone, Debug)]
pub struct NativeAutostartBackend {
    plist: FilesystemLaunchAgentBackend,
}

impl NativeAutostartBackend {
    /// Creates a backend whose fallback plist is `<home>/Library/LaunchAgents/<label>.plist`.
    pub fn from_home(home: impl AsRef<Path>, label: &str) -> Self {
        Self {
            plist: FilesystemLaunchAgentBackend::from_home(home, label),
        }
    }
}

impl MacOsAutostartBackend for NativeAutostartBackend {
    fn sm_app_service_status(&self) -> SmAppServiceStatus {
        imp::status()
            .with_legacy_plist(|| self.plist.read_plist().is_ok_and(|plist| plist.is_some()))
    }

    fn sm_register(&self) -> Result<(), AutostartError> {
        imp::register()
    }

    fn sm_unregister(&self) -> Result<(), AutostartError> {
        imp::unregister()
    }

    fn label(&self) -> &str {
        self.plist.label()
    }

    fn read_plist(&self) -> Result<Option<String>, AutostartError> {
        self.plist.read_plist()
    }

    fn write_plist_atomic(&self, contents: &str) -> Result<(), AutostartError> {
        self.plist.write_plist_atomic(contents)
    }

    fn remove_plist(&self) -> Result<(), AutostartError> {
        self.plist.remove_plist()
    }

    fn sm_open_login_items(&self) -> Result<(), AutostartError> {
        imp::open_login_items()
    }
}
