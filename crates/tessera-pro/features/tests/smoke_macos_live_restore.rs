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

#[cfg(target_os = "macos")]
fn main() {
    if let Ok(case) = std::env::var("TESSERA_DESK_LIVE") {
        return desk_live::run(&case);
    }
    if std::env::var_os("TESSERA_AGENT_LIVE").is_some() {
        agent_live::run();
        println!("test agent_live ... ok\ntest result: ok. 1 passed; 0 failed");
        return;
    }
    if std::env::var_os("TESSERA_WORKING_FIRST").is_some() {
        working_set::run();
        println!("test working_set_live ... ok\ntest result: ok. 1 passed; 0 failed");
        return;
    }
    window_sessions_live::restore_launches_the_saved_application_and_places_its_window();
    println!(
        "test window_sessions_live_launches_the_saved_application_and_places_its_window ... ok"
    );
    println!("test result: ok. 1 passed; 0 failed");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_restore",
        "macOS",
        "needs macOS",
    );
}
