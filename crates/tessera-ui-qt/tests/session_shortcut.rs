// SPDX-License-Identifier: GPL-3.0-or-later
//! Offscreen session shortcut rows, isolated from the other contributed sections.
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "qt_ui/pages/recorded_row.rs"]
mod recorded_row;
#[cfg(all(target_os = "linux", tessera_qt_available))]
pub mod support;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    support::run_binary("session_shortcut", recorded_row::TESTS)
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "support/unrun_binary.rs"]
mod unrun;
#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun("session_shortcut", "Qt is unavailable")
}
