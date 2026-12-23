// SPDX-License-Identifier: Elastic-2.0
//! macOS process-level hardening for the layout worker sidecar: the Seatbelt profile.
//!
//! The worker only needs stdin, stdout and stderr, which the daemon opened before it
//! started. [`apply`] enters a Seatbelt profile with `sandbox_init`: `(deny default)` with no
//! allowance, so from then on the process cannot open files, create sockets, look up Mach
//! services, `fork` or `exec`, and the descriptors it already holds keep working. The profile
//! is permanent; it cannot be left.
//!
//! `sandbox_init` is public (`<sandbox.h>`) but deprecated since macOS 10.8 and has no
//! replacement for a process that is not an App Sandbox bundle: the App Sandbox itself
//! needs a signed bundle with entitlements, which a sidecar located by `PATH` is not. The
//! built-in named profiles (`kSBXProfilePureComputation` and the others, `SANDBOX_NAMED`)
//! are not usable: on macOS 27.3 the process is killed with SIGKILL when it asks for one
//! (observed with `sandbox-exec -n no-write` and `sandbox_init("pure-computation", 1, ..)`),
//! so the profile is passed as SBPL text (`flags` 0), which the same call accepts.
//! Seatbelt has no counterpart of the resource-limit and signal denials that the Linux
//! seccomp filter adds, so those stay the client's (`env_clear`, wall-clock kill) and
//! QuickJS's (heap and stack limits).
//!
//! Degradation: when the call fails the worker answers `SandboxUnavailable` to every request
//! instead of evaluating a script, as on Linux.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::ptr;

use super::{HardeningError, HardeningReport};

/// Seatbelt profile text: everything is denied, so only the descriptors already open work.
const DENY_ALL: &str = "(version 1)(deny default)";

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, errorbuf: *mut *mut c_char) -> c_int;
    fn sandbox_free_error(errorbuf: *mut c_char);
}

/// Confines the whole process; call it on the main thread before reading any frame.
///
/// # Errors
///
/// [`HardeningError::SandboxInit`] when the system does not enter the profile; the process
/// is then unconfined and must not evaluate scripts.
pub(super) fn apply() -> Result<HardeningReport, HardeningError> {
    let profile = CString::new(DENY_ALL).expect("a constant without NUL");
    let mut error: *mut c_char = ptr::null_mut();
    // SAFETY: `profile` is a valid NUL-terminated string and `error` a valid out-pointer.
    let status = unsafe { sandbox_init(profile.as_ptr(), 0, &raw mut error) };
    if status == 0 {
        return Ok(HardeningReport {
            seatbelt_profile: DENY_ALL,
        });
    }
    let message = if error.is_null() {
        format!("status {status}")
    } else {
        // SAFETY: on failure `error` points to a NUL-terminated message that
        // `sandbox_free_error` releases once.
        let text = unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `error` came from `sandbox_init` and is freed exactly once, after the copy.
        unsafe { sandbox_free_error(error) };
        text
    };
    Err(HardeningError::SandboxInit(message))
}
