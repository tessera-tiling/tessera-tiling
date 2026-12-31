// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the Areas page's "Move to monitor" action (`PreferencesChange::MoveWindowToMonitor`)
//! moves a real window to a second real (virtual) display and the AX frame lands there.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs `TESSERA_VDISPLAY_BIN=<helper>` (scripts: `preferences_preview/vdisplay.m`), a logged-in
//! session and Accessibility trust for this process; otherwise it exits 3.
//! With the argument `windows_return` it runs the return of a window with its display instead, with
//! `system_notice_answers_live` the answers of a system notice, and with `swap_offer_live` a swap
//! that the application offers and the person accepts.

use tessera_app::{StartupMode, platform};

#[cfg(target_os = "macos")]
#[path = "smoke_shared/macos_move.rs"]
mod macos_move;

#[cfg(not(target_os = "macos"))]
mod macos_move {
    pub(super) fn precondition(original: bool) -> Option<&'static str> {
        if original || super::selected().as_deref() == Some("limit_gap_live") {
            Some("needs macOS")
        } else if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
            Some("needs TESSERA_DISPOSABLE_DESKTOP=1")
        } else {
            None
        }
    }

    pub(super) fn run() -> Option<String> {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_move",
            "macOS",
            "needs macOS",
        );
        None
    }
}
#[path = "smoke_shared/notice.rs"]
mod notice_live;

/// The scenario the command line names: the first argument that is no option.
fn selected() -> Option<String> {
    std::env::args().skip(1).find(|arg| !arg.starts_with('-'))
}

fn main() {
    use tessera_ui_test_support::report::{Outcome, Report};
    const CASE: &str = "smoke_macos_live_move";
    let started = std::time::Instant::now();
    let selected = selected();
    // Each scenario reports under its own name, so that a pass says which one ran.
    let (case, needs) = match selected.as_deref() {
        Some(name @ ("system_notice_answers_live" | "swap_offer_live")) => {
            (name, "a session of the Smoke bundle")
        }
        Some(
            name @ ("windows_return"
            | "limit_gap_live"
            | "put_windows_back_live"
            | "notice_card_focus_live"
            | "notice_buttons_live"),
        ) => (name, "second display"),
        // The default scenario moves windows: a misspelled name must not start it.
        Some(name) => {
            eprintln!("smoke_macos_live_move: unknown scenario {name}; nothing was run");
            std::process::exit(2);
        }
        None => (CASE, "second display"),
    };
    let Some(mut report) =
        Report::from_env("tessera-app::smoke_macos_live_move", &[case]).expect("open test report")
    else {
        if let Some(reason) = run(case, None, started) {
            tessera_ui_test_support::test_support::test_env::exit_unrun(case, needs, &reason);
        }
        return;
    };
    let original = !matches!(
        selected.as_deref(),
        Some(
            "notice_card_focus_live"
                | "notice_buttons_live"
                | "put_windows_back_live"
                | "limit_gap_live"
                | "system_notice_answers_live"
                | "swap_offer_live"
        )
    );
    if let Some(reason) = macos_move::precondition(original) {
        report
            .case(case, Outcome::Unrun(reason), started.elapsed())
            .expect("write test report");
        let _ = run(case, None, started);
        return;
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(case, Some(&mut report), started)
    })) {
        Ok(reason) => {
            let outcome = reason.as_deref().map_or(Outcome::Passed, Outcome::Unrun);
            report
                .case(case, outcome, started.elapsed())
                .expect("write test report");
            if let Some(reason) = reason {
                tessera_ui_test_support::test_support::test_env::exit_unrun(case, needs, &reason);
            }
        }
        Err(panic) => {
            let reason = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("test panicked");
            report
                .case(case, Outcome::Failed(reason), started.elapsed())
                .expect("write test report");
            std::panic::resume_unwind(panic);
        }
    }
}

fn run(
    case: &str,
    mut report: Option<&mut tessera_ui_test_support::report::Report>,
    started: std::time::Instant,
) -> Option<String> {
    let on_unavailable = || {
        if let Some(report) = &mut report {
            report
                .case(
                    case,
                    tessera_ui_test_support::report::Outcome::Unrun(
                        "cannot observe the active witness window",
                    ),
                    started.elapsed(),
                )
                .expect("write test report");
        }
    };
    match selected().as_deref() {
        Some("notice_card_focus_live") => {
            notice_live::run(true, on_unavailable);
            None
        }
        Some("notice_buttons_live") => {
            notice_live::run(false, on_unavailable);
            None
        }
        _ => macos_move::run(),
    }
}
