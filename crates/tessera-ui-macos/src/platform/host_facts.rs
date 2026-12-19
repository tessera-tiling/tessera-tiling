// SPDX-License-Identifier: GPL-3.0-or-later
//! What the diagnostics report about the macOS host process: the OS version, the
//! architecture, the Accessibility grant, the bundle and how it is signed.
//!
//! Only public APIs: `NSProcessInfo`, `AXIsProcessTrusted` and the `codesign` tool.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::path::{Path, PathBuf};

/// How the running code is signed, as the `codesign` tool reports it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Signing {
    /// No signature at all.
    Unsigned,
    /// The ad-hoc signature (`codesign --sign -`): no identity, so the Accessibility grant
    /// does not survive a rebuilt binary.
    AdHoc,
    /// Signed with a Developer ID certificate (what a notarized release carries).
    DeveloperId,
    /// Signed by another certificate identity (development, distribution).
    Identity,
    /// `codesign` is missing or printed something this build does not know.
    Unknown,
}

impl Signing {
    /// The stable spelling the report prints.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unsigned => "unsigned",
            Self::AdHoc => "adhoc",
            Self::DeveloperId => "developer-id",
            Self::Identity => "identity",
            Self::Unknown => "unknown",
        }
    }
}

/// The host facts of the running process.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostFacts {
    /// `major.minor.patch` of macOS.
    pub os_version: String,
    /// The build id of macOS (`25A5316i`), when the system string carries one.
    pub os_build: Option<String>,
    /// The architecture this binary was built for (`arm64`, `x86_64`).
    pub arch: &'static str,
    /// Whether Rosetta translates this process (an `x86_64` binary on Apple silicon).
    pub translated: bool,
    /// Whether Stage Manager is on (`com.apple.WindowManager` `GloballyEnabled`): `AXWindows`
    /// then lists windows of every stage group, and the strip at the side is not tileable.
    pub stage_manager: bool,
    /// `AXIsProcessTrusted`: whether the Accessibility permission is granted.
    pub accessibility_trusted: bool,
    /// The `.app` directory the executable runs from; `None` for an unbundled binary.
    pub bundle_path: Option<PathBuf>,
    pub signing: Signing,
}

/// The `.app` directory that holds `executable`, if any.
pub fn bundle_of(executable: &Path) -> Option<PathBuf> {
    executable
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .map(Path::to_path_buf)
}

/// Reads `codesign -dv` output (it goes to standard error) into a [`Signing`].
pub fn signing_from_codesign(output: &str) -> Signing {
    if output.contains("code object is not signed at all") {
        Signing::Unsigned
    } else if output.contains("Signature=adhoc") {
        Signing::AdHoc
    } else if output.contains("Authority=Developer ID Application") {
        Signing::DeveloperId
    } else if output.contains("Authority=") {
        Signing::Identity
    } else {
        Signing::Unknown
    }
}

/// `defaults read com.apple.WindowManager GloballyEnabled` prints `1` when Stage Manager is on;
/// a missing key (the default) or any other text is off.
pub fn stage_manager_from_defaults(output: &str) -> bool {
    output.trim() == "1"
}

#[cfg(target_os = "macos")]
fn stage_manager() -> bool {
    std::process::Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.WindowManager", "GloballyEnabled"])
        .output()
        .is_ok_and(|output| {
            output.status.success()
                && stage_manager_from_defaults(&String::from_utf8_lossy(&output.stdout))
        })
}

/// `sysctl.proc_translated` is 1 for a process Rosetta translates, absent otherwise.
#[cfg(target_os = "macos")]
fn translated() -> bool {
    std::process::Command::new("/usr/sbin/sysctl")
        .args(["-in", "sysctl.proc_translated"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "1")
}

#[cfg(target_os = "macos")]
fn signing_of(path: &Path) -> Signing {
    std::process::Command::new("/usr/bin/codesign")
        .arg("-dv")
        .arg("--verbose=2")
        .arg(path)
        .output()
        .map_or(Signing::Unknown, |output| {
            signing_from_codesign(&String::from_utf8_lossy(&output.stderr))
        })
}

/// Reads the host facts of the running process, with OS version data supplied by the backend.
#[cfg(target_os = "macos")]
pub fn host_facts(os_version: String, os_build: Option<String>) -> HostFacts {
    let executable = std::env::current_exe().ok();
    let bundle_path = executable.as_deref().and_then(bundle_of);
    // The bundle carries the signature the system checks; a bare binary has its own.
    let signed = bundle_path.clone().or(executable);
    HostFacts {
        os_version,
        os_build,
        arch: match std::env::consts::ARCH {
            "aarch64" => "arm64",
            other => other,
        },
        translated: translated(),
        stage_manager: stage_manager(),
        accessibility_trusted: crate::accessibility_trusted(),
        bundle_path,
        signing: signed.as_deref().map_or(Signing::Unknown, signing_of),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_is_the_app_directory_above_the_executable() {
        let executable = Path::new("/Applications/Tessera.app/Contents/MacOS/tessera");
        assert_eq!(
            bundle_of(executable),
            Some(PathBuf::from("/Applications/Tessera.app"))
        );
        assert_eq!(bundle_of(Path::new("/usr/local/bin/tessera")), None);
    }

    #[test]
    fn codesign_output_is_classified() {
        assert_eq!(
            signing_from_codesign("Identifier=a\nSignature=adhoc\nTeamIdentifier=not set\n"),
            Signing::AdHoc
        );
        assert_eq!(
            signing_from_codesign(
                "Authority=Developer ID Application: X (ABC)\nTeamIdentifier=ABC\n"
            ),
            Signing::DeveloperId
        );
        assert_eq!(
            signing_from_codesign("tessera: code object is not signed at all\n"),
            Signing::Unsigned
        );
        assert_eq!(signing_from_codesign(""), Signing::Unknown);
    }
}

#[cfg(test)]
mod stage_manager_tests {
    use super::stage_manager_from_defaults;

    #[test]
    fn stage_manager_is_on_only_when_the_default_reads_one() {
        assert!(stage_manager_from_defaults("1\n"));
        assert!(!stage_manager_from_defaults("0\n"));
        assert!(!stage_manager_from_defaults(""));
    }
}
