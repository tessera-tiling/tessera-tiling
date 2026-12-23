// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows a live test on macOS or Windows opens for itself on the desktop of a person, so that it
//! never needs an application or a document of the user.

use std::process::Child;
#[cfg(any(target_os = "macos", windows))]
use std::process::Command;

/// One application with a window per argument, from a script: it needs no bundle, and a regular
/// activation policy lists it beside every other application. The windows are larger than the
/// size under which Tessera floats a window.
#[cfg(target_os = "macos")]
const SCRIPT: &str = "function run(argv) {
    ObjC.import('Cocoa');
    var app = $.NSApplication.sharedApplication;
    app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
    var windows = argv.map(function (title, i) {
        var window = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
            $.NSMakeRect(100 + 30 * i, 100 + 30 * i, 640, 560), 15, 2, false);
        window.title = title;
        window.makeKeyAndOrderFront(null);
        return window;
    });
    app.activateIgnoringOtherApps(true);
    app.run;
}";

/// The applications a test started. Dropping it stops them and no other process.
#[derive(Default)]
pub struct OwnWindows(Vec<Child>);

impl OwnWindows {
    /// Starts an application of this test with one window per title, and returns its process id:
    /// the only name by which the test may look its windows up.
    #[cfg(target_os = "macos")]
    pub fn open(&mut self, titles: &[&str]) -> u32 {
        let mut command = Command::new("osascript");
        command
            .args(["-l", "JavaScript", "-e", SCRIPT])
            .args(titles);
        self.start(&mut command)
    }

    /// Starts `command` as a child, never through a launcher, so that the process id is this
    /// test's own.
    #[cfg(any(target_os = "macos", windows))]
    pub fn start(&mut self, command: &mut Command) -> u32 {
        let child = command.spawn().expect("the application of the test starts");
        let pid = child.id();
        self.0.push(child);
        pid
    }
}

impl Drop for OwnWindows {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A configuration whose session tiles the windows of application `app_id` alone: every window
/// of the user floats and stays where it is.
#[must_use]
pub fn tiles_only(app_id: &str) -> String {
    format!("layouts:\n  - tall\nfloating-is-blacklist: false\nfloating:\n  - id: {app_id}\n")
}

#[cfg(all(test, target_os = "macos"))]
mod live_test_window {
    use super::*;

    #[test]
    fn the_clean_up_stops_the_processes_of_the_test_and_no_other() {
        let sleep = || {
            let mut command = Command::new("sleep");
            command.arg("60");
            command
        };
        let mut user = sleep().spawn().expect("a process of the user");
        let mut own = OwnWindows::default();
        let mine = own.start(&mut sleep());
        drop(own);

        let survived = user.try_wait().expect("status").is_none();
        let _ = user.kill();
        let _ = user.wait();
        assert!(survived, "the clean-up stopped a process of the user");
        let gone = Command::new("kill")
            .args(["-0", &mine.to_string()])
            .output();
        assert!(
            !gone.expect("kill runs").status.success(),
            "{mine} still runs"
        );
    }
}
