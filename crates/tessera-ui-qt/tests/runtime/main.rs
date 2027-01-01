// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt tests that start Qt through `QtRuntime` itself, the object the composition root holds
//! (the tray's "open this page", the preferences reload), in one binary: the runtime is the
//! process's one Qt application, so the tests share it. The other Qt tests build their window
//! state themselves and live in `tests/qt_ui`.
//!
//! The binary is opt-in and exits 3 when a prerequisite is missing.

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod accent;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod count;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod hud_click;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod language;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod notice_click;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod reload;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod row_ring;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod sheet_accessibility;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../support/runtime.rs"]
mod support;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod tray_open_page;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod undo;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod undo_input;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    if let Some(reason) = support::unrun_reason() {
        if std::env::var_os("TESSERA_TEST_REPORT").is_some() {
            let tests: Vec<(&str, fn())> = if std::env::var("TESSERA_TEST_ENV")
                .is_ok_and(|env| env.starts_with("kwin-wayland:"))
            {
                [
                    undo::TESTS,
                    undo_input::TESTS,
                    count::TESTS,
                    hud_click::TESTS,
                    notice_click::TESTS,
                    sheet_accessibility::TESTS,
                ]
                .concat()
            } else {
                [
                    reload::TESTS,
                    tray_open_page::TESTS,
                    language::TESTS,
                    accent::TESTS,
                    row_ring::TESTS,
                ]
                .concat()
            };
            support::report_unrun_with_skips("runtime", &tests, &[], reason.reason());
        }
        return reason.report("runtime");
    }
    // `undo` opens the session of the desktop, which only this live session has. It starts a Qt
    // runtime of its own, and a process has one.
    if std::env::var("TESSERA_TEST_ENV").is_ok_and(|env| env.starts_with("kwin-wayland:")) {
        // This program holds the Qt provider itself, and the session loads every installed UI
        // plugin: a second copy of the provider in one process makes Qt abort.
        // SAFETY: on the main thread before Qt starts; no other thread runs yet.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("TESSERA_UI_PLUGIN_DIR", "/nonexistent");
            std::env::set_var("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1");
        }
        // Each of these tests starts Qt itself, so each needs a process of its own, as Nextest
        // gives it.
        let live: Vec<(&str, fn())> = [
            undo::TESTS,
            undo_input::TESTS,
            count::TESTS,
            hud_click::TESTS,
            notice_click::TESTS,
            sheet_accessibility::TESTS,
        ]
        .concat();
        return support::run_with_skips("runtime", &live, &[], None);
    }
    if reload::qt_failed() {
        support::report_unrun_with_skips(
            "runtime",
            &[
                reload::TESTS,
                tray_open_page::TESTS,
                language::TESTS,
                accent::TESTS,
                row_ring::TESTS,
            ]
            .concat(),
            &[],
            "Qt could not start on the offscreen platform",
        );
        return support::unrun::unrun("runtime", "Qt could not start on the offscreen platform");
    }
    // The reload tests expect no window open yet; the tray tests open one.
    let all: Vec<(&str, fn())> = [
        reload::TESTS,
        tray_open_page::TESTS,
        language::TESTS,
        accent::TESTS,
        row_ring::TESTS,
    ]
    .concat();
    support::run_with_skips("runtime", &all, &[], None)
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun_without_qt(
        "runtime",
        "Qt is unavailable or the runtime tests are not supported on this platform",
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "../support/unrun_binary.rs"]
mod unrun;
