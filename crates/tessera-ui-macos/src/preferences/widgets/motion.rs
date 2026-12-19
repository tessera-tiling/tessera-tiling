// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Whether the system asks to cut motion down, which the HUD card reads.

use objc2_app_kit::NSWorkspace;

/// Whether the user asked the system to cut motion down: the HUD card then appears without
/// its fade.
pub fn reduce_motion() -> bool {
    if let Some(forced) = FORCED.get() {
        return forced;
    }
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

thread_local! {
    static FORCED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// The Reduce motion override of this thread, a port a harness sets: forces `reduce_motion()`
/// on or off, or hands it back to the system with
/// `None`.
pub fn set_reduce_motion_for_test(forced: Option<bool>) {
    FORCED.set(forced);
}
