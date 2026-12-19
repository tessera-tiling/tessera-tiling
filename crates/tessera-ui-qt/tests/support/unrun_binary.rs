// SPDX-License-Identifier: GPL-3.0-or-later
//! Prerequisite diagnostics for explicitly selected Qt test binaries, including non-Qt stubs.

use std::process::ExitCode;

/// Reports missing native prerequisites, including on hosts that cannot build Qt.
pub fn report_reason(name: &str, reason: &str) {
    #[cfg(target_os = "linux")]
    tessera_ui_test_support::test_support::test_env::skip(name, reason);
    #[cfg(not(target_os = "linux"))]
    eprintln!("{name}: {reason}");
}

/// An explicitly selected binary cannot run without its prerequisites.
pub fn unrun(name: &str, reason: &str) -> ExitCode {
    // Listing (`--list`, nextest discovery) names no test, so a host without Qt lists none.
    if std::env::args().any(|argument| argument == "--list") {
        return ExitCode::SUCCESS;
    }
    report_reason(name, reason);
    ExitCode::from(3)
}
