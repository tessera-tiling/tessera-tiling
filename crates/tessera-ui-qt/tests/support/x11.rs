// SPDX-License-Identifier: GPL-3.0-or-later
//! What the X11 test binary shares: the checks every module makes before it opens a window on the
//! private X server, and the X tools it reads that window with.

use crate::support;
use std::process::Command;

/// Why the X11 tests cannot run here, if they cannot: the xcb platform on the private X server of
/// the `x11` live session, the QML modules the window needs and the tools it reads the window
/// with.
pub fn unrun_reason(modules: &[&str], tools: &[&str]) -> Option<support::unrun::Unrun> {
    use support::unrun::Unrun::{Profile, Tool};
    // No live-session harness at all is a missing prerequisite (exit 3); a harness of another
    // profile is the profile matrix working as designed (a plain skip).
    let harness = std::env::var_os("TESSERA_TEST_ENV").is_some();
    let absent = |reason: &str| {
        Some(if harness {
            Profile(reason.to_owned())
        } else {
            Tool(reason.to_owned())
        })
    };
    if std::env::var("QT_QPA_PLATFORM").as_deref() != Ok("xcb") {
        return absent("set QT_QPA_PLATFORM=xcb");
    }
    // Only the private display the live-session harness started: never the user's session.
    if !support::on_private_x11() {
        return absent(
            "run it through the live-session harness with DISPLAY the private server (the window must not open on the user's display)",
        );
    }
    for module in modules {
        if !support::module_installed(module) {
            return Some(Tool(format!("the QML module {module} is not installed")));
        }
    }
    for tool in tools {
        if Command::new(tool).arg("-version").output().is_err() {
            return Some(Tool(format!("{tool} is not installed")));
        }
    }
    None
}

/// Runs `xdotool`: the real pointer and keyboard of the private X server.
pub fn xdotool(args: &[&str]) {
    let status = Command::new("xdotool")
        .args(args)
        .status()
        .expect("xdotool runs");
    assert!(status.success(), "xdotool {args:?}: {status}");
}

/// The value of the X property `property` of the window `id`, from `xprop`.
pub fn xprop(id: u64, property: &str) -> String {
    let output = Command::new("xprop")
        .args(["-id", &id.to_string(), property])
        .output()
        .expect("xprop runs");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// `(width, height)` of the X window `id`, from `xwininfo`.
pub fn geometry(id: u64) -> (u32, u32) {
    let output = Command::new("xwininfo")
        .args(["-id", &id.to_string()])
        .output()
        .expect("xwininfo runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(key))
            .and_then(|rest| rest.trim().parse::<u32>().ok())
            .unwrap_or_else(|| panic!("xwininfo shows no `{key}` for {id:#x}: {text}"))
    };
    (value("Width:"), value("Height:"))
}
