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

fn main() -> std::process::ExitCode {
    tessera_backend_test_support::runner::run_cases("tessera-pro", CASE, &[(CASE, case)])
}

#[cfg(target_os = "macos")]
fn case() {
    use tessera_backend_macos::client::AxClient;
    use tessera_backend_test_support::live_session::exit_unrun;
    if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
        exit_unrun(
            CASE,
            "Accessibility",
            "this process has no Accessibility trust",
        );
    }
    if let Err(reason) = run() {
        exit_unrun(
            "working_set::working_set_live",
            "isolated working set fixtures",
            &reason,
        );
    }
}

#[cfg(target_os = "macos")]
fn run() -> Result<(), String> {
    if let Ok(case) = std::env::var("TESSERA_DESK_LIVE") {
        desk_live::run(&case);
        return Ok(());
    }
    if std::env::var_os("TESSERA_AGENT_LIVE").is_some() {
        agent_live::run();
        println!("test agent_live ... ok");
        return Ok(());
    }
    if std::env::var_os("TESSERA_WORKING_FIRST").is_some() {
        working_set::run()?;
        println!("test working_set_live ... ok");
        return Ok(());
    }
    window_sessions_live::restore_launches_the_saved_application_and_places_its_window();
    println!(
        "test window_sessions_live_launches_the_saved_application_and_places_its_window ... ok"
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn case() {
    tessera_backend_test_support::live_session::exit_unrun(CASE, "macOS", "needs macOS");
}
