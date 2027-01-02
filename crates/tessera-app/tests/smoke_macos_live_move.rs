// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the Areas page's "Move to monitor" action (`PreferencesChange::MoveWindowToMonitor`)
//! moves a real window to a second real (virtual) display and the AX frame lands there.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs `TESSERA_VDISPLAY_BIN=<helper>` (scripts: `preferences_preview/vdisplay.m`), a logged-in
//! session and Accessibility trust for this process; otherwise it exits 3.
//! It starts only the scenario that its argument names (`CASES`), here `move_window_to_monitor_live`.
//! With the argument `windows_return` it runs the return of a window with its display instead, with
//! `system_notice_answers_live` the answers of a system notice, with `swap_offer_live` a swap that
//! the application offers in a system notice, and with `swap_card_live` one that it offers on its card.

use tessera_app::{StartupMode, platform};

#[cfg(target_os = "macos")]
#[path = "smoke_shared/macos_move.rs"]
mod macos_move;

#[cfg(not(target_os = "macos"))]
mod macos_move {
    pub(super) fn precondition(original: bool) -> Option<&'static str> {
        if original || super::selected() == "limit_gap_live" {
            Some("needs macOS")
        } else if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
            Some("needs TESSERA_DISPOSABLE_DESKTOP=1")
        } else {
            None
        }
    }

    pub(super) fn run() -> Option<String> {
        tessera_ui_test_support::test_support::test_env::unrun(super::MOVE, "macOS", "needs macOS");
        None
    }
}
#[path = "smoke_shared/notice.rs"]
mod notice_live;

const MOVE: &str = "move_window_to_monitor_live";
/// The scenarios; each one reports under its own name.
const CASES: [&str; 9] = [
    MOVE,
    "windows_return",
    "limit_gap_live",
    "put_windows_back_live",
    "notice_card_focus_live",
    "notice_buttons_live",
    "system_notice_answers_live",
    "swap_offer_live",
    "swap_card_live",
];

/// The scenario the command line names. Without a name of [`CASES`] the program ends here.
fn selected() -> &'static str {
    tessera_backend_test_support::runner::named_case("smoke_macos_live_move", &CASES)
}

fn main() {
    use tessera_ui_test_support::report::{Outcome, Report};
    let started = std::time::Instant::now();
    let case = selected();
    let needs = match case {
        "system_notice_answers_live" | "swap_offer_live" | "swap_card_live" => {
            "a session of the Smoke bundle"
        }
        _ => "second display",
    };
    let Some(mut report) =
        Report::from_env("tessera-app::smoke_macos_live_move", &[case]).expect("open test report")
    else {
        if let Some(reason) = run(case, None, started) {
            tessera_ui_test_support::test_support::test_env::exit_unrun(case, needs, &reason);
        }
        return;
    };
    let original = matches!(case, MOVE | "windows_return");
    if let Some(reason) = macos_move::precondition(original) {
        report
            .case(case, Outcome::Unrun(reason), started.elapsed())
            .expect("write test report");
        let _ = run(case, None, started);
        return;
    }
    report.begin_case(case);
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
    match selected() {
        "notice_card_focus_live" => {
            notice_live::run(true, on_unavailable);
            None
        }
        "notice_buttons_live" => {
            notice_live::run(false, on_unavailable);
            None
        }
        _ => macos_move::run(),
    }
}
