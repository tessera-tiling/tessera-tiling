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

/// [`unrun`] for a program built without Qt, where nothing else writes the test report.
#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
pub fn unrun_without_qt(name: &str, reason: &str) -> ExitCode {
    #[cfg(target_os = "linux")]
    if !std::env::args().any(|argument| argument == "--list") {
        use tessera_ui_test_support::report::{Outcome, Report};
        let report = Report::from_env(&format!("tessera-ui-qt::{name}"), &[name]);
        if let Some(mut report) = report.expect("open test report") {
            report
                .case(name, Outcome::Unrun(reason), std::time::Duration::ZERO)
                .expect("write test report");
        }
    }
    unrun(name, reason)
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
