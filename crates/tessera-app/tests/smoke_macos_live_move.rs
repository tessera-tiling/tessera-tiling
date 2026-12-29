// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the Areas page's "Move to monitor" action (`PreferencesChange::MoveWindowToMonitor`)
//! moves a real window to a second real (virtual) display and the AX frame lands there.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs `TESSERA_VDISPLAY_BIN=<helper>` (scripts: `preferences_preview/vdisplay.m`), a logged-in
//! session and Accessibility trust for this process; otherwise it exits 3.
//! With the argument `windows_return` it runs the return of a window with its display instead.

use tessera_app::{StartupMode, platform};

#[cfg(target_os = "macos")]
#[path = "smoke_shared/macos_move.rs"]
mod macos_move;
#[path = "smoke_shared/notice.rs"]
mod notice_live;

fn main() {
    use tessera_ui_test_support::report::{Outcome, Report};
    const CASE: &str = "smoke_macos_live_move";
    let started = std::time::Instant::now();
    let Some(mut report) =
        Report::from_env("tessera-app::smoke_macos_live_move", &[CASE]).expect("open test report")
    else {
        return run(None, started);
    };
    let selected = std::env::args().nth(1);
    let original = !matches!(
        selected.as_deref(),
        Some("notice_card_focus_live" | "notice_buttons_live")
    );
    #[cfg(not(target_os = "macos"))]
    if !original && std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        report
            .case(
                CASE,
                Outcome::Unrun("needs TESSERA_DISPOSABLE_DESKTOP=1"),
                started.elapsed(),
            )
            .expect("write test report");
        return run(None, started);
    }
    #[cfg(not(target_os = "macos"))]
    if original {
        report
            .case(CASE, Outcome::Unrun("needs macOS"), started.elapsed())
            .expect("write test report");
        return run(None, started);
    }
    if original {
        #[cfg(target_os = "macos")]
        let reason = macos_move::precondition();
        #[cfg(not(target_os = "macos"))]
        let reason: Option<&str> = None;
        if let Some(reason) = reason {
            report
                .case(CASE, Outcome::Unrun(reason), started.elapsed())
                .expect("write test report");
            return run(None, started);
        }
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(Some(&mut report), started)
    })) {
        Ok(()) => {
            let outcome = if original && selected.as_deref() != Some("windows_return") {
                Outcome::Unrun("move result is not asserted")
            } else {
                Outcome::Passed
            };
            report
                .case(CASE, outcome, started.elapsed())
                .expect("write test report");
        }
        Err(panic) => {
            let reason = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("test panicked");
            report
                .case(CASE, Outcome::Failed(reason), started.elapsed())
                .expect("write test report");
            std::panic::resume_unwind(panic);
        }
    }
}

fn run(
    mut report: Option<&mut tessera_ui_test_support::report::Report>,
    started: std::time::Instant,
) {
    let on_unavailable = || {
        if let Some(report) = &mut report {
            report
                .case(
                    "smoke_macos_live_move",
                    tessera_ui_test_support::report::Outcome::Unrun(
                        "cannot observe the active witness window",
                    ),
                    started.elapsed(),
                )
                .expect("write test report");
        }
    };
    match std::env::args().nth(1).as_deref() {
        Some("notice_card_focus_live") => notice_live::run(true, on_unavailable),
        Some("notice_buttons_live") => notice_live::run(false, on_unavailable),
        _ => original_scenario(),
    }
}

#[cfg(target_os = "macos")]
fn original_scenario() {
    macos_move::run();
}

#[cfg(not(target_os = "macos"))]
fn original_scenario() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_move",
        "macOS",
        "needs macOS",
    );
}
