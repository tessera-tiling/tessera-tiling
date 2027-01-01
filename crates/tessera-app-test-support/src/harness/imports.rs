// SPDX-License-Identifier: GPL-3.0-or-later
//! What a built program takes from the frameworks of macOS.

use std::path::Path;
use std::process::Command;

/// The functions and values for which macOS wants the Screen Recording permission, by the start of
/// their name.
const SCREEN_RECORDING: [&str; 7] = [
    "_CGDisplayCreateImage",
    "_CGDisplayStream",
    "_CGPreflightScreenCaptureAccess",
    "_CGRequestScreenCaptureAccess",
    "_CGWindowListCreateImage",
    // Without the permission the titles of other programs are missing.
    "_kCGWindowName",
    "_CGSHWCaptureWindowList",
];

/// The lines of `imports`, as `nm -um` prints them, that need the Screen Recording permission.
pub fn screen_recording(imports: &str) -> Vec<&str> {
    imports
        .lines()
        .filter(|line| {
            line.contains("(from ScreenCaptureKit)")
                || line
                    .split_whitespace()
                    .any(|word| SCREEN_RECORDING.iter().any(|name| word.starts_with(name)))
        })
        .collect()
}

/// Fails when `program` can ask for Screen Recording.
pub fn assert_never_asks_for_screen_recording(program: &Path) {
    let output = Command::new("nm")
        .arg("-um")
        .arg(program)
        .output()
        .expect("nm of the command line tools");
    assert!(output.status.success(), "{output:?}");
    let imports = String::from_utf8_lossy(&output.stdout);
    // The program asks for Accessibility, so a list without this name was not read.
    assert!(
        imports.contains("_AXIsProcessTrusted"),
        "the imports of {} are not listed",
        program.display()
    );
    assert_eq!(screen_recording(&imports), Vec::<&str>::new());
}
