// SPDX-License-Identifier: Elastic-2.0
//! Builds the command that starts the sidecar.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

/// Builds the command that starts the sidecar.
///
/// The sidecar evaluates untrusted scripts, so it must not inherit the
/// daemon's environment: it can carry session addresses, tokens and API
/// credentials that the untrusted code has no business seeing. On every
/// platform the child therefore starts with an empty environment plus `PATH`,
/// which is what resolves a sidecar given by bare name. `PATH` is the only
/// inherited value, so it cannot carry a secret. The caller reads it from the
/// process environment and hands it down as `path`. `log_file`, when given, goes
/// down as the `--log-file` argument (argv survives the scrub) so the sidecar
/// knows where to write its log.
///
/// Linux confines the sidecar with Landlock + seccomp and macOS with the Seatbelt
/// deny-all profile; Windows has no sandbox yet, a gap recorded in the support
/// manifest.
pub fn worker_command(program: &Path, path: Option<&OsStr>, log_file: Option<&Path>) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.env_clear();
    if let Some(log_file) = log_file {
        command.arg("--log-file").arg(log_file);
    }
    if let Some(path) = path {
        command.env("PATH", path);
    }
    command
}
