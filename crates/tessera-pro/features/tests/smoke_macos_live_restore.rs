// SPDX-License-Identifier: Elastic-2.0
//! macOS, live: a restore launches the application a saved session names and places its window.
//! `harness = false`: AppKit display reads answer only on the process main thread, so the
//! scenario shared with the libtest suite runs from this `main`.

#[cfg(target_os = "macos")]
#[path = "session_launcher/agent_live.rs"]
mod agent_live;
#[cfg(target_os = "macos")]
#[path = "session_launcher/desk_live.rs"]
mod desk_live;
#[cfg(target_os = "macos")]
#[path = "session_launcher/desktop_parts.rs"]
mod desktop_parts;
#[cfg(target_os = "macos")]
#[path = "session_launcher/window_sessions_live.rs"]
mod window_sessions_live;

#[cfg(target_os = "macos")]
#[path = "session_launcher/working_set.rs"]
mod working_set;

const CASE: &str = "smoke_macos_live_restore";

#[cfg(target_os = "macos")]
fn main() {
    use tessera_ui_test_support::report::{Outcome, Report};

    let started = std::time::Instant::now();
    let Some(mut report) = Report::from_env("tessera-pro::smoke_macos_live_restore", &[CASE])
        .expect("open test report")
    else {
        if let Err(reason) = run() {
            tessera_backend_test_support::live_session::exit_unrun(
                "working_set::working_set_live",
                "isolated working set fixtures",
                &reason,
            );
        }
        return;
    };
    if std::env::var_os("TESSERA_DESK_LIVE").is_some() {
        use tessera_backend_macos::client::AxClient;
        if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
            report
                .case(
                    CASE,
                    Outcome::Unrun("this process has no Accessibility trust"),
                    started.elapsed(),
                )
                .expect("write test report");
            let _ = run();
            return;
        }
    }
    match std::panic::catch_unwind(run) {
        Ok(Ok(())) => report
            .case(CASE, Outcome::Passed, started.elapsed())
            .expect("write test report"),
        Ok(Err(reason)) => {
            report
                .case(CASE, Outcome::Unrun(&reason), started.elapsed())
                .expect("write test report");
            tessera_backend_test_support::live_session::exit_unrun(
                "working_set::working_set_live",
                "isolated working set fixtures",
                &reason,
            );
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

#[cfg(target_os = "macos")]
fn run() -> Result<(), String> {
    if let Ok(case) = std::env::var("TESSERA_DESK_LIVE") {
        desk_live::run(&case);
        return Ok(());
    }
    if std::env::var_os("TESSERA_AGENT_LIVE").is_some() {
        use tessera_backend_macos::client::AxClient;
        if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
            tessera_backend_test_support::live_session::exit_unrun(
                "agent_live",
                "Accessibility",
                "this process has no Accessibility trust",
            );
        }
        agent_live::run();
        println!("test agent_live ... ok\ntest result: ok. 1 passed; 0 failed");
        return Ok(());
    }
    if std::env::var_os("TESSERA_WORKING_FIRST").is_some() {
        working_set::run()?;
        println!("test working_set_live ... ok\ntest result: ok. 1 passed; 0 failed");
        return Ok(());
    }
    window_sessions_live::restore_launches_the_saved_application_and_places_its_window();
    println!(
        "test window_sessions_live_launches_the_saved_application_and_places_its_window ... ok"
    );
    println!("test result: ok. 1 passed; 0 failed");
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    if let Some(mut report) = tessera_ui_test_support::report::Report::from_env(
        "tessera-pro::smoke_macos_live_restore",
        &[CASE],
    )
    .expect("open test report")
    {
        report
            .case(
                CASE,
                tessera_ui_test_support::report::Outcome::Unrun("needs macOS"),
                std::time::Duration::ZERO,
            )
            .expect("write test report");
    }
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_restore",
        "macOS",
        "needs macOS",
    );
}
