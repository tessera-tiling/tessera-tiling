// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt tests over the real session of a KDE Plasma desktop, the `kwin-wayland` live session: the
//! runtime runs its own loop and KWin moves the windows of the test. The other Qt binaries use
//! the offscreen platform or a private X server and open no session.

#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../support/runtime.rs"]
#[allow(dead_code, unused_imports, unused_macros)]
mod support;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod undo;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    // A list of the tests needs no session.
    if !std::env::args().any(|arg| arg == "--list") {
        if !tessera_app_test_support::test_env::require_profile("plasma", &["kwin-wayland"]) {
            return std::process::ExitCode::SUCCESS;
        }
        if let Some(reason) = support::unrun_reason() {
            return reason.report("plasma");
        }
    }
    support::run(undo::TESTS, None)
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun(
        "plasma",
        "Qt is unavailable or the live tests are not supported on this platform",
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "../support/unrun_binary.rs"]
mod unrun;
