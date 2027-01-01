// SPDX-License-Identifier: GPL-3.0-or-later
//! A window of another process in front of the window a test opened, on X11 with a window manager.

use std::process::Command;
use std::time::Duration;

use tessera_ui_test_support::OwnWindows;
use tessera_ui_test_support::test_support::test_env;

use super::wait_until_within;

/// The application in front. Dropping it stops its process.
pub struct OtherApplication {
    pid: u32,
    _windows: OwnWindows,
}

impl OtherApplication {
    /// Opens it for `test` and waits until the window manager gives it the activation. Without
    /// `xterm` or `xdotool` the test did not run.
    pub fn in_front(test: &str) -> Self {
        for tool in ["xdotool", "xterm"] {
            if !test_env::tool_installed(tool) {
                test_env::unrun(test, tool, "needs a window of another application");
            }
        }
        let mut windows = OwnWindows::default();
        let pid = windows
            .focus_witness()
            .expect("the other application starts");
        let other = Self {
            pid,
            _windows: windows,
        };
        assert!(
            wait_until_within(Duration::from_secs(20), || other.is_active()),
            "the window manager never activated the other application"
        );
        other
    }

    /// Whether the X server names a window of its process as the active one.
    pub fn is_active(&self) -> bool {
        let active = Command::new("xdotool")
            .args(["getactivewindow", "getwindowpid"])
            .output()
            .expect("xdotool runs");
        String::from_utf8_lossy(&active.stdout).trim() == self.pid.to_string()
    }
}
