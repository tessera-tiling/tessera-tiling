// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows a live test opens for itself, and closes, on the desktop of a person or of a test, so
//! that it never needs an application or a document of the user.

use std::process::{Child, Command};

/// One application with a window per argument, from a script: it needs no bundle, and a regular
/// activation policy lists it beside every other application. The windows are larger than the
/// size under which Tessera floats a window. An argument is a title, or a title, a minimum width and
/// a minimum height of the whole window with tabs between them. It ends by itself after ten minutes,
/// longer than any case runs, because nothing else closes the windows after the test was killed.
#[cfg(target_os = "macos")]
const SCRIPT: &str = "function run(argv) {
    ObjC.import('Cocoa');
    var app = $.NSApplication.sharedApplication;
    if (!app.setActivationPolicy($.NSApplicationActivationPolicyRegular)) {
        throw new Error('AppKit refused the regular activation policy');
    }
    app.finishLaunching;
    var windows = argv.map(function (argument, i) {
        var part = argument.split('\\t');
        var window = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
            $.NSMakeRect(100 + 30 * i, 100 + 30 * i, 640, 560), 15, 2, false);
        window.title = part[0];
        if (part.length === 3) window.minSize = $.NSMakeSize(Number(part[1]), Number(part[2]));
        window.makeKeyAndOrderFront(null);
        return window;
    });
    app.activateIgnoringOtherApps(true);
    app.performSelectorWithObjectAfterDelay('terminate:', null, 600);
    app.run;
}";

/// Turns the main run loop until AppKit lists the test-owned process or the deadline expires.
#[cfg(target_os = "macos")]
pub fn wait_for_mac_app(pid: u32, deadline: std::time::Instant) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSDate, NSRunLoop};

    assert!(
        MainThreadMarker::new().is_some(),
        "the AppKit run loop must run on the main thread"
    );
    let workspace = NSWorkspace::sharedWorkspace();
    while std::time::Instant::now() < deadline {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
        if workspace
            .runningApplications()
            .iter()
            .any(|app| app.processIdentifier() == pid as i32)
        {
            return true;
        }
    }
    false
}

/// The process AppKit currently considers frontmost.
#[cfg(target_os = "macos")]
pub fn mac_front_pid() -> Option<u32> {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| u32::try_from(app.processIdentifier()).ok())
}

/// Requests activation of a test-owned process.
#[cfg(target_os = "macos")]
pub fn activate_mac_app(pid: u32) -> bool {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
        .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::empty()))
}

#[cfg(target_os = "macos")]
pub fn prepare_focus_witness(pid: u32) -> bool {
    if !wait_for_mac_app(
        pid,
        std::time::Instant::now() + std::time::Duration::from_secs(10),
    ) {
        return false;
    }
    activate_mac_app(pid);
    true
}

#[cfg(not(target_os = "macos"))]
pub fn prepare_focus_witness(_: u32) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn focus_witness_ready(pid: u32) -> bool {
    if mac_front_pid() == Some(pid) {
        return true;
    }
    wait_for_mac_app(
        pid,
        std::time::Instant::now() + std::time::Duration::from_millis(100),
    );
    false
}

#[cfg(not(target_os = "macos"))]
pub fn focus_witness_ready(_: u32) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn wait_focus_witness(pid: u32) {
    wait_for_mac_app(
        pid,
        std::time::Instant::now() + std::time::Duration::from_millis(100),
    );
}

#[cfg(not(target_os = "macos"))]
pub fn wait_focus_witness(_: u32) {
    std::thread::sleep(std::time::Duration::from_millis(50));
}

#[cfg(target_os = "macos")]
pub fn report_focus_witness(pid: u32) {
    eprintln!("witness {pid} frontmost after wait: {:?}", mac_front_pid());
}

#[cfg(not(target_os = "macos"))]
pub fn report_focus_witness(_: u32) {}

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
            .args(titles)
            .stderr(std::process::Stdio::piped());
        self.start(&mut command)
    }

    /// Reports the state of the owned fixture. Reads stderr only after the child exits.
    #[cfg(target_os = "macos")]
    pub fn mac_status(&mut self, pid: u32) -> String {
        use std::io::Read;

        let child = self
            .0
            .iter_mut()
            .find(|child| child.id() == pid)
            .expect("owned pid");
        match child.try_wait() {
            Ok(None) => "running".to_owned(),
            Ok(Some(status)) => {
                let mut stderr = String::new();
                match child
                    .stderr
                    .as_mut()
                    .expect("piped fixture stderr")
                    .read_to_string(&mut stderr)
                {
                    Ok(_) => format!("{status}; stderr={stderr:?}"),
                    Err(error) => format!("{status}; could not read stderr: {error}"),
                }
            }
            Err(error) => format!("could not read status: {error}"),
        }
    }

    /// Opens a normal window whose owner can be identified in the session inventory.
    #[cfg(target_os = "macos")]
    pub fn focus_witness(&mut self) -> std::io::Result<u32> {
        Ok(self.open(&["Focus check"]))
    }

    #[cfg(windows)]
    pub fn focus_witness(&mut self) -> std::io::Result<u32> {
        self.try_start(Command::new("powershell.exe").args([
            "-NoProfile",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; \
             $f = New-Object System.Windows.Forms.Form; $f.Text = 'Focus check'; \
             $f.Add_Shown({ $f.Activate() }); [System.Windows.Forms.Application]::Run($f)",
        ]))
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    pub fn focus_witness(&mut self) -> std::io::Result<u32> {
        // Plasma has no Text Editor of GNOME, but an X display for `xterm`.
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && let Ok(pid) = self.try_start(Command::new("gnome-text-editor").arg("--standalone"))
        {
            return Ok(pid);
        }
        self.try_start(Command::new("xterm").args(["-T", "Focus check"]))
    }

    /// Starts `command` as a child, never through a launcher, so that the process id is this
    /// test's own.
    pub fn start(&mut self, command: &mut Command) -> u32 {
        self.try_start(command)
            .expect("the application of the test starts")
    }

    fn try_start(&mut self, command: &mut Command) -> std::io::Result<u32> {
        let child = command.spawn()?;
        let pid = child.id();
        self.0.push(child);
        Ok(pid)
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

/// The settings of every session that a test opens beside the windows of a person, whatever else its
/// file holds: only the windows with these titles are tiled, a monitor that comes back moves no
/// window, and no command takes a global shortcut.
#[must_use]
pub fn beside_a_person(titles: &[&str]) -> String {
    guarded("*", titles)
}

/// [`beside_a_person`] for the applications that the pattern `app` matches.
fn guarded(app: &str, titles: &[&str]) -> String {
    use std::fmt::Write;
    use tessera_core::actions::{action_ids, ids::TOGGLE_STICKY};

    assert!(
        !app.is_empty() && !titles.is_empty() && titles.iter().all(|title| !title.is_empty()),
        "a live fixture needs an application id and window titles"
    );
    let patterns: Vec<_> = titles
        .iter()
        .map(|title| tessera_core::rules::exact_title_pattern(title))
        .collect();
    let app = serde_json::to_string(app).expect("application id is JSON");
    let patterns = serde_json::to_string(&patterns).expect("window titles are JSON");
    let mut settings = format!(
        "return-windows-with-monitor: false\nfloating-is-blacklist: false\nfloating:\n  - id: {app}\n    window-titles: {patterns}\n"
    );
    // The configuration takes no shortcut for `toggle-sticky`.
    for action in action_ids().iter().filter(|id| *id != TOGGLE_STICKY) {
        let _ = writeln!(settings, "{action}: false");
    }
    settings
}

/// A configuration whose session tiles only the named windows of `app_id`, with the settings of
/// [`beside_a_person`].
#[must_use]
pub fn tiles_only_titles(app_id: &str, titles: &[&str]) -> String {
    let app = tessera_core::rules::literal_class_pattern(app_id);
    format!("layouts:\n  - tall\n{}", guarded(&app, titles))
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
