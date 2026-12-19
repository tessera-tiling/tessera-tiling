// SPDX-License-Identifier: GPL-3.0-or-later
//! Autostart behind [`crate::autostart::agent::MacOsAutostartBackend`].
//!
//! A bundled app on macOS 13+ registers itself through `SMAppService.mainApp`; anything else
//! (unbundled binary, macOS 12) reports `NotFound`, so the provider keeps using the
//! LaunchAgent plist that [`FilesystemLaunchAgentBackend`] reads and writes.

use std::path::Path;

use tessera_ui::AutostartError;

use crate::autostart::agent::{
    FilesystemLaunchAgentBackend, MacOsAutostartBackend, SmAppServiceStatus, launch_agent_label,
};

/// The status the provider sees: a LaunchAgent plist written by an earlier version keeps the
/// plist route (`NotFound`) until it is disabled, so its owner still reads "enabled".
fn status_with_plist(native: SmAppServiceStatus, plist_exists: bool) -> SmAppServiceStatus {
    match native {
        SmAppServiceStatus::NotRegistered if plist_exists => SmAppServiceStatus::NotFound,
        other => other,
    }
}

/// What an `SMAppService` error means for the requested operation: an already-settled state is
/// success, a user denial is `PermissionDenied` (the provider's approval path, not an I/O fault),
/// anything else is a failure carrying the system's description.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn sm_outcome(
    op: crate::autostart::agent::SmAppServiceOp,
    code: isize,
    description: &str,
) -> Result<(), AutostartError> {
    if crate::autostart::agent::sm_error_is_settled(op, code) {
        Ok(())
    } else if code == crate::autostart::agent::SM_ERROR_LAUNCH_DENIED {
        Err(AutostartError::PermissionDenied(description.to_owned()))
    } else {
        Err(AutostartError::IoFailure(description.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use crate::autostart::agent::SmAppServiceOp;
    use tessera_ui::AutostartError;

    use super::{sm_outcome, status_with_plist};
    use crate::autostart::agent::{SM_ERROR_LAUNCH_DENIED, SmAppServiceStatus};

    #[test]
    fn a_legacy_plist_keeps_the_plist_route_until_it_is_disabled() {
        use SmAppServiceStatus::{Enabled, NotFound, NotRegistered};
        assert_eq!(status_with_plist(NotRegistered, true), NotFound);
        assert_eq!(status_with_plist(NotRegistered, false), NotRegistered);
        assert_eq!(status_with_plist(Enabled, true), Enabled);
    }

    #[test]
    fn settled_codes_are_success() {
        assert!(sm_outcome(SmAppServiceOp::Register, 12, "x").is_ok());
        assert!(sm_outcome(SmAppServiceOp::Unregister, 6, "x").is_ok());
    }

    #[test]
    fn user_denial_is_permission_denied_not_io_failure() {
        for op in [SmAppServiceOp::Register, SmAppServiceOp::Unregister] {
            assert!(matches!(
                sm_outcome(op, SM_ERROR_LAUNCH_DENIED, "denied"),
                Err(AutostartError::PermissionDenied(d)) if d == "denied"
            ));
        }
    }

    #[test]
    fn other_codes_stay_io_failures() {
        assert!(matches!(
            sm_outcome(SmAppServiceOp::Register, 6, "x"),
            Err(AutostartError::IoFailure(_))
        ));
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_foundation::{NSBundle, NSOperatingSystemVersion, NSProcessInfo};
    use objc2_service_management::{
        SMAppService, SMAppServiceStatus as Native, kSMErrorAlreadyRegistered, kSMErrorJobNotFound,
        kSMErrorLaunchDeniedByUser,
    };
    use tessera_ui::AutostartError;

    use crate::autostart::agent::{
        SM_ERROR_ALREADY_REGISTERED, SM_ERROR_JOB_NOT_FOUND, SM_ERROR_LAUNCH_DENIED,
        SmAppServiceOp, SmAppServiceStatus,
    };

    use super::sm_outcome;

    // The pure classifier carries literals so Linux tests can run it; pin them to the
    // native constants here, where they exist.
    const _: () = assert!(kSMErrorAlreadyRegistered as isize == SM_ERROR_ALREADY_REGISTERED);
    const _: () = assert!(kSMErrorJobNotFound as isize == SM_ERROR_JOB_NOT_FOUND);
    const _: () = assert!(kSMErrorLaunchDeniedByUser as isize == SM_ERROR_LAUNCH_DENIED);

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
            sm_outcome(
                SmAppServiceOp::Register,
                error.code(),
                &error.localizedDescription().to_string(),
            )
        })
    }

    pub fn unregister() -> Result<(), AutostartError> {
        // SAFETY: as for `register`.
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }.or_else(|error| {
            sm_outcome(
                SmAppServiceOp::Unregister,
                error.code(),
                &error.localizedDescription().to_string(),
            )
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
    use crate::autostart::agent::SmAppServiceStatus;
    use tessera_ui::AutostartError;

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
        let native = imp::status();
        let plist_exists = native == SmAppServiceStatus::NotRegistered
            && self.plist.read_plist().is_ok_and(|plist| plist.is_some());
        status_with_plist(native, plist_exists)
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
