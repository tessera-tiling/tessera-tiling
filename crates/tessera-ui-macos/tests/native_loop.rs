// SPDX-License-Identifier: GPL-3.0-or-later
//! The tests that own the `NSApplication` run loop (`AppKitRuntimeAdapter::run`, the status item
//! loop), run one after another on the process main thread (`harness = false`). Needs a logged-in
//! macOS session.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
#[path = "common/mod.rs"]
mod common;

#[cfg(target_os = "macos")]
#[path = "appkit/appkit_loop_readable.rs"]
mod appkit_loop_readable;

#[cfg(target_os = "macos")]
#[path = "appkit/appkit_loop_timer.rs"]
mod appkit_loop_timer;

#[cfg(target_os = "macos")]
#[path = "status_item/menu_session.rs"]
mod menu_session;

#[cfg(target_os = "macos")]
#[path = "status_item/native_status_item.rs"]
mod native_status_item;

#[cfg(target_os = "macos")]
#[path = "status_item/native_status_item_backends.rs"]
mod native_status_item_backends;

#[cfg(target_os = "macos")]
#[path = "undo/undo_live.rs"]
mod undo_live;

#[cfg(target_os = "macos")]
#[path = "status_item/wake_trigger.rs"]
mod wake_trigger;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    // A regular test program would get a Dock tile, and no case here checks the Dock.
    tessera_ui_macos::set_shown_window_policy(
        objc2_app_kit::NSApplicationActivationPolicy::Accessory,
    );
    common::run_cases(
        "native_loop",
        &["appkit_loop_readable", "appkit_loop_timer", "wake_trigger"],
        &[
            ("appkit_loop_readable", appkit_loop_readable::run),
            ("appkit_loop_timer", appkit_loop_timer::run),
            ("native_status_item", native_status_item::run),
            (
                "native_status_item_backends",
                native_status_item_backends::run,
            ),
            ("appkit_tray_reorganizes_now", menu_session::reorganizes_now),
            (
                "appkit_tray_shows_the_shortcuts",
                menu_session::shows_the_shortcuts,
            ),
            (
                "appkit_stopped_session_restarts",
                menu_session::stopped_session_restarts,
            ),
            (
                "appkit_permission_is_followed",
                menu_session::follows_the_permission,
            ),
            ("undo_live", undo_live::run),
            ("macos_two_undo_keys", undo_live::two_undo_keys),
            ("wake_trigger", wake_trigger::run),
        ],
    )
}
#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    fn case() {
        tessera_backend_test_support::live_session::unrun(
            "native_loop",
            "macOS",
            "the AppKit runners need macOS",
        );
    }
    tessera_backend_test_support::runner::run_cases(
        "tessera-ui-macos",
        "native_loop",
        &[("native_loop", case)],
    )
}
