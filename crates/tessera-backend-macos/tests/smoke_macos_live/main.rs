// SPDX-License-Identifier: GPL-3.0-or-later
//! The live smokes that need `NSScreen`, `NSWindow` or the Accessibility client on the process main
//! thread (`harness = false`: libtest runs tests off it), run one after another by the shared
//! runner. Nothing starts without the full name of one case. Each case keeps its own opt-in
//! (`--ignored`, `TESSERA_FULLSCREEN_LIVE=1`) and prints why it did not run; they are Tier 4 and
//! `cargo test` only builds this binary.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod client_limits;
#[cfg(target_os = "macos")]
#[path = "../common/mod.rs"]
mod common;
#[cfg(target_os = "macos")]
mod macos_active_window_live;
#[cfg(target_os = "macos")]
mod macos_client_limits;
#[cfg(target_os = "macos")]
mod macos_displays_live;
#[cfg(target_os = "macos")]
mod macos_fullscreen_live;
#[cfg(target_os = "macos")]
mod macos_input_source_live;
#[cfg(target_os = "macos")]
mod macos_reconcile_probe;
#[cfg(target_os = "macos")]
mod macos_screen_windows_live;
#[cfg(target_os = "macos")]
mod probe_limits;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use tessera_backend_test_support::runner::{Case, named_case, run_cases};

    let cases: [Case; 7] = [
        ("macos_active_window_live", macos_active_window_live::run),
        ("macos_client_limits", macos_client_limits::run),
        ("macos_displays_live", macos_displays_live::run),
        ("macos_fullscreen_live", macos_fullscreen_live::run),
        ("macos_input_source_live", macos_input_source_live::run),
        ("macos_reconcile_probe", macos_reconcile_probe::run),
        ("macos_screen_windows_live", macos_screen_windows_live::run),
    ];
    // Ends the process unless the command line names one case in full.
    let _ = named_case("macos_live", &cases.map(|(name, _)| name));
    run_cases("tessera-backend-macos", "macos_live", &cases)
}

#[cfg(not(target_os = "macos"))]
fn main() {
    tessera_backend_test_support::live_session::unrun(
        "macos_live",
        "macOS",
        "the live cases need macOS",
    );
}
