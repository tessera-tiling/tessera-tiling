// SPDX-License-Identifier: GPL-3.0-or-later
//! A real input-source switch: the chord of a text key resolves through the layout in force, so
//! switching the layout moves its key code and the Carbon registration follows. The switch is the
//! OS's own (Text Input Sources API through a short Swift script); the previous source is
//! selected again and the added one removed when the test ends.
//!
//! Needs a real login session and changes the input source for a few seconds, so it is ignored by
//! default (`TESSERA_INPUT_SOURCE_LIVE=1`) and runs on the shared runner's main thread: the layout is readable on the
//! main thread only.

use std::process::Command;
use std::sync::Arc;

use tessera_backend::facets::{KeyChord, Modifiers};
use tessera_backend_macos::AxClient;
use tessera_backend_macos::client::SystemAxClient;
use tessera_backend_macos::hotkeys::carbon_chord;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const std::ffi::c_void;
    fn CFRunLoopRunInMode(mode: *const std::ffi::c_void, seconds: f64, handled: u8) -> i32;
}

/// Turns the main run loop for a moment: the current layout only changes while it turns.
fn turn_run_loop() {
    // SAFETY: the default mode constant is immutable; this runs on the main thread.
    unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.1, 0) };
}

const OTHER: &str = "com.apple.keylayout.Dvorak";

/// Runs a TIS script: `select <id>` enables and selects a source, `current` prints the selected id.
fn tis(args: &[&str]) -> String {
    let script = r#"
import Carbon
import Foundation
func source(_ id: String) -> TISInputSource? {
    let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
    let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource]
    return list?.first
}
func idOf(_ s: TISInputSource) -> String {
    let raw = TISGetInputSourceProperty(s, kTISPropertyInputSourceID)!
    return Unmanaged<CFString>.fromOpaque(raw).takeUnretainedValue() as String
}
let args = CommandLine.arguments
switch args[1] {
case "current":
    print(idOf(TISCopyCurrentKeyboardLayoutInputSource().takeRetainedValue()))
case "select":
    guard let s = source(args[2]) else { print("absent"); exit(3) }
    TISEnableInputSource(s)
    TISSelectInputSource(s)
    print("selected")
case "disable":
    if let s = source(args[2]) { TISDisableInputSource(s) }
default: exit(2)
}
"#;
    let file = std::env::temp_dir().join(format!("tessera-tis-{}.swift", std::process::id()));
    std::fs::write(&file, script).expect("script written");
    let out = Command::new("swift")
        .arg(&file)
        .args(args)
        .output()
        .expect("swift runs");
    let _ = std::fs::remove_file(&file);
    assert!(
        out.status.success(),
        "tis {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Puts the previous source back and drops the one this test added, however the test ends.
struct Restore(String);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = std::panic::catch_unwind(|| {
            tis(&["select", &self.0]);
            tis(&["disable", OTHER]);
        });
    }
}

fn a_text_chord_follows_the_input_source_in_force() {
    let client = SystemAxClient::new();
    let previous = tis(&["current"]);
    let _restore = Restore(previous.clone());
    let chord = KeyChord {
        key: "q".to_owned(),
        modifiers: Modifiers {
            control: true,
            alt: true,
            shift: true,
            super_key: true,
        },
    };
    let layout_before = client
        .keyboard_layout()
        .expect("a keyboard layout is in force");
    let before =
        carbon_chord(&chord, Some(&layout_before)).expect("q resolves in the first layout");

    assert_eq!(tis(&["select", OTHER]), "selected");
    let layout_after = {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let layout = client
                .keyboard_layout()
                .expect("a keyboard layout is in force");
            if carbon_chord(&chord, Some(&layout)).is_ok_and(|c| c != before)
                || std::time::Instant::now() >= end
            {
                break layout;
            }
            turn_run_loop();
        }
    };
    let after = carbon_chord(&chord, Some(&layout_after)).expect("q resolves in the new layout");
    assert_ne!(
        after.0, before.0,
        "the key code of the same chord moves with the layout ({previous} -> {OTHER})"
    );
    // The new code registers for real, and releases.
    drop(
        client
            .register_hotkey(after.0, after.1, Arc::new(|| {}))
            .expect("the OS takes the chord under the new layout"),
    );
    println!(
        "macos_input_source_live: ok ({previous} -> {OTHER}: {} -> {})",
        before.0, after.0
    );
}

pub fn run() {
    if std::env::var_os("TESSERA_INPUT_SOURCE_LIVE").is_none() {
        println!(
            "macos_input_source_live: ignored (switches the input source); set TESSERA_INPUT_SOURCE_LIVE=1"
        );
        tessera_backend_test_support::live_session::mark_unrun(
            "TESSERA_INPUT_SOURCE_LIVE is not set",
        );
        return;
    }
    a_text_chord_follows_the_input_source_in_force();
}
