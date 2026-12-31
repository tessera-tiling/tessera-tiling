// SPDX-License-Identifier: Elastic-2.0
//! macOS, live: a restore launches the application a saved session names and places its window.
//! `harness = false`: AppKit display reads answer only on the process main thread, so the
//! scenario shared with the libtest suite runs from this `main`. The session moves windows of other
//! programs, so every scenario needs `TESSERA_DISPOSABLE_DESKTOP=1`.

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

fn main() -> std::process::ExitCode {
    tessera_backend_test_support::runner::run_cases(
        "tessera-pro",
        "smoke_macos_live_restore",
        &[(scenario(), case)],
    )
}

/// The scenario that a variable or, without one, the argument names. Nothing starts without a name:
/// each scenario can move windows of a person.
fn scenario() -> &'static str {
    const DESK: [&str; 5] = [
        "desk_live::first_start",
        "desk_live::reorganize",
        "desk_live::other_program",
        "desk_live::custom_layout",
        "desk_live::profile",
    ];
    if let Ok(asked) = std::env::var("TESSERA_DESK_LIVE") {
        return DESK
            .into_iter()
            .find(|name| name.strip_prefix("desk_live::") == Some(asked.as_str()))
            .unwrap_or_else(|| {
                eprintln!("TESSERA_DESK_LIVE names no case: {asked}; nothing was run");
                std::process::exit(2);
            });
    }
    if std::env::var_os("TESSERA_AGENT_LIVE").is_some() {
        "agent_live"
    } else if std::env::var_os("TESSERA_WORKING_FIRST").is_some() {
        "working_set_live"
    } else {
        let others = ["agent_live", "working_set_live", "window_sessions_live"];
        let cases = [&DESK[..], &others].concat();
        tessera_backend_test_support::runner::named_case("smoke_macos_live_restore", &cases)
    }
}

#[cfg(target_os = "macos")]
fn case() {
    use tessera_backend_macos::client::AxClient;
    use tessera_backend_test_support::live_session::{exit_unrun, needs_disposable_desktop};
    let name = scenario();
    needs_disposable_desktop(name);
    if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
        exit_unrun(
            name,
            "Accessibility",
            "this process has no Accessibility trust",
        );
    }
    match name {
        "agent_live" => agent_live::run(),
        "working_set_live" => {
            if let Err(reason) = working_set::run() {
                exit_unrun(name, "isolated working set fixtures", &reason);
            }
        }
        "window_sessions_live" => {
            window_sessions_live::restore_launches_the_saved_application_and_places_its_window();
        }
        desk => desk_live::run(desk.trim_start_matches("desk_live::")),
    }
}

#[cfg(not(target_os = "macos"))]
fn case() {
    tessera_backend_test_support::live_session::exit_unrun(scenario(), "macOS", "needs macOS");
}
