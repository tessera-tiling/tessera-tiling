// SPDX-License-Identifier: GPL-3.0-or-later
//! Decisions for the platform login-item and registry autostart providers.

use super::{AUTOSTART_ARG, AutostartError, AutostartState, CONTROLLER_PROGRAM};

/// Registration and approval facts reported by the login-item service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmAppServiceStatus {
    NotFound,
    Enabled,
    NotRegistered,
    RequiresApproval,
}

impl SmAppServiceStatus {
    /// A previous version's plist remains authoritative until it is disabled.
    pub fn with_legacy_plist(self, exists: impl FnOnce() -> bool) -> Self {
        if self == Self::NotRegistered && exists() {
            Self::NotFound
        } else {
            self
        }
    }

    /// The observed state, or no state when the provider must read a plist.
    pub fn state(self) -> Option<AutostartState> {
        Some(match self {
            Self::Enabled => AutostartState::Enabled,
            Self::NotRegistered => AutostartState::Disabled,
            Self::RequiresApproval => AutostartState::Unavailable {
                reason: AutostartError::ApprovalRequired,
            },
            Self::NotFound => return None,
        })
    }

    pub fn register_instead_of_writing_plist(self) -> bool {
        matches!(self, Self::Enabled | Self::NotRegistered)
    }

    pub fn unregister_instead_of_removing_plist(self) -> bool {
        self != Self::NotFound
    }

    /// An item waiting for approval remains registered. Toggle must let the user opt out.
    pub fn requires_approval(self) -> bool {
        self == Self::RequiresApproval
    }

    pub fn verify_registration(
        self,
        label: &str,
        enabled: bool,
    ) -> Result<AutostartState, AutostartError> {
        match (enabled, self) {
            (true, Self::Enabled) => Ok(AutostartState::Enabled),
            (true, Self::RequiresApproval) => Err(AutostartError::ApprovalRequired),
            (false, Self::NotRegistered | Self::NotFound) => Ok(AutostartState::Disabled),
            _ => Err(AutostartError::VerificationFailed(label.to_owned())),
        }
    }
}

/// Failure reported by a native login-item registration or removal call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginItemFailure {
    AlreadyRegistered,
    JobNotFound,
    LaunchDenied,
    Other,
}

impl LoginItemFailure {
    /// A failure that leaves the requested state already in place counts as success.
    pub fn resolve(
        self,
        registering: bool,
        describe: impl FnOnce() -> String,
    ) -> Result<(), AutostartError> {
        match (registering, self) {
            (true, Self::AlreadyRegistered) | (false, Self::JobNotFound) => Ok(()),
            (_, Self::LaunchDenied) => Err(AutostartError::PermissionDenied(describe())),
            _ => Err(AutostartError::IoFailure(describe())),
        }
    }
}

/// Windows accepts old Run paths with the Tessera name, without regard to case.
#[must_use]
pub fn is_managed_windows_run_value(value: &str) -> bool {
    let value = value.trim();
    value.ends_with(AUTOSTART_ARG)
        && value.starts_with('"')
        && value
            .as_bytes()
            .windows(CONTROLLER_PROGRAM.len())
            .any(|part| part.eq_ignore_ascii_case(CONTROLLER_PROGRAM.as_bytes()))
}

/// Uses a Run readback only when absent or managed. Refuses a foreign entry without editing it.
pub fn windows_run_enabled(value: Option<&str>, name: &str) -> Result<bool, AutostartError> {
    match value {
        None => Ok(false),
        Some(value) if is_managed_windows_run_value(value) => Ok(true),
        Some(_) => Err(AutostartError::VerificationFailed(name.to_owned())),
    }
}

/// A successful Run write must read back exactly, and deletion must read back absent.
pub fn verify_windows_run(
    expected: Option<&str>,
    readback: Option<&str>,
    name: &str,
) -> Result<AutostartState, AutostartError> {
    if readback != expected {
        return Err(AutostartError::VerificationFailed(name.to_owned()));
    }
    Ok(if expected.is_some() {
        AutostartState::Enabled
    } else {
        AutostartState::Disabled
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_legacy_entry_keeps_the_plist_route_without_overriding_native_registration() {
        use SmAppServiceStatus::{Enabled, NotFound, NotRegistered};
        assert_eq!(NotRegistered.with_legacy_plist(|| true), NotFound);
        assert_eq!(NotRegistered.with_legacy_plist(|| false), NotRegistered);
        assert_eq!(
            Enabled.with_legacy_plist(|| panic!("the plist is not needed")),
            Enabled
        );
    }

    #[test]
    fn only_the_failure_that_confirms_the_requested_registration_is_success() {
        use LoginItemFailure::{AlreadyRegistered, JobNotFound, LaunchDenied, Other};
        assert_eq!(
            AlreadyRegistered.resolve(true, || panic!("no error to word")),
            Ok(())
        );
        assert_eq!(
            JobNotFound.resolve(false, || panic!("no error to word")),
            Ok(())
        );
        assert_eq!(
            JobNotFound.resolve(true, || "missing".into()),
            Err(AutostartError::IoFailure("missing".into()))
        );
        assert_eq!(
            AlreadyRegistered.resolve(false, || "present".into()),
            Err(AutostartError::IoFailure("present".into()))
        );
        assert_eq!(
            LaunchDenied.resolve(true, || "denied".into()),
            Err(AutostartError::PermissionDenied("denied".into()))
        );
        assert!(matches!(
            Other.resolve(true, String::new),
            Err(AutostartError::IoFailure(_))
        ));
    }

    #[test]
    fn a_run_write_must_read_back_exactly_and_a_delete_must_read_back_absent() {
        let expected = r#""C:\Tessera.exe" --autostart"#;
        let other = r#""D:\Tessera.exe" --autostart"#;
        assert_eq!(windows_run_enabled(Some(expected), "Tessera"), Ok(true));
        assert_eq!(windows_run_enabled(None, "Tessera"), Ok(false));
        assert!(windows_run_enabled(Some(r#""C:\Other.exe" --autostart"#), "Tessera").is_err());
        assert_eq!(
            verify_windows_run(Some(expected), Some(expected), "Tessera"),
            Ok(AutostartState::Enabled)
        );
        assert!(verify_windows_run(Some(expected), Some(other), "Tessera").is_err());
        assert!(verify_windows_run(None, Some(expected), "Tessera").is_err());
        assert_eq!(
            verify_windows_run(None, None, "Tessera"),
            Ok(AutostartState::Disabled)
        );
    }
}
