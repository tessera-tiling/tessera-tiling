// SPDX-License-Identifier: GPL-3.0-or-later
//! A real input-source switch: the chord of a text key resolves through the layout in force, so
//! switching the layout moves its key code and the Carbon registration follows. The switch is the
//! OS's own (Text Input Sources API through a short Swift script); the selected source and
//! enabled sources are restored when the test ends.
//!
//! Needs a real login session and changes the input source for a few seconds, so it is ignored by
//! default (`TESSERA_DISPOSABLE_DESKTOP=1` and `TESSERA_INPUT_SOURCE_LIVE=1`) and runs on the shared runner's main thread: the layout is readable on the
//! main thread only.

#[path = "input_source_restore.rs"]
mod input_source_restore;

use input_source_restore::{SourceSnapshot, restore_plan};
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

const DVORAK: &str = "com.apple.keylayout.Dvorak";
const US: &str = "com.apple.keylayout.US";

/// Runs a Text Input Sources script and checks the result.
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
    print(idOf(TISCopyCurrentKeyboardInputSource().takeRetainedValue()))
case "enabled":
    guard let list = TISCreateInputSourceList(nil, true)?.takeRetainedValue() as? [TISInputSource] else { exit(3) }
    for s in list {
        guard let raw = TISGetInputSourceProperty(s, kTISPropertyInputSourceIsEnabled) else { continue }
        if CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(raw).takeUnretainedValue()) { print(idOf(s)) }
    }
case "enable-select", "select":
    guard let s = source(args[2]) else { print("absent"); exit(3) }
    if args[1] == "enable-select" && TISEnableInputSource(s) != noErr { exit(4) }
    guard TISSelectInputSource(s) == noErr else { exit(5) }
    print("selected")
case "enable":
    guard let s = source(args[2]), TISEnableInputSource(s) == noErr else { exit(4) }
case "disable":
    guard let s = source(args[2]), TISDisableInputSource(s) == noErr else { exit(6) }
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

fn enabled_sources() -> Vec<String> {
    let mut enabled: Vec<String> = tis(&["enabled"]).lines().map(str::to_owned).collect();
    enabled.sort();
    enabled.dedup();
    enabled
}

struct Restore {
    snapshot: SourceSnapshot,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let result = std::panic::catch_unwind(|| {
            let current = enabled_sources();
            let (selected, enable, disable) = restore_plan(&self.snapshot, &current);
            for id in enable {
                tis(&["enable", id]);
            }
            tis(&["select", selected]);
            turn_run_loop();
            for id in disable {
                tis(&["disable", id]);
            }
            let after = enabled_sources();
            let selected_after = tis(&["current"]);
            println!("input sources after: enabled={after:?}, selected={selected_after:?}");
            assert_eq!(
                after, self.snapshot.enabled,
                "enabled input sources were not restored"
            );
            assert_eq!(
                selected_after, self.snapshot.selected,
                "selected input source was not restored"
            );
        });
        if let Err(error) = result {
            if std::thread::panicking() {
                eprintln!("input-source restoration failed during unwind");
            } else {
                std::panic::resume_unwind(error);
            }
        }
    }
}

fn a_text_chord_follows_the_input_source_in_force() {
    let client = SystemAxClient::new();
    let previous = tis(&["current"]);
    let enabled = enabled_sources();
    assert!(
        enabled.contains(&previous),
        "selected input source is not enabled: {previous}"
    );
    println!("input sources before: enabled={enabled:?}, selected={previous:?}");
    let changed = if previous == DVORAK { US } else { DVORAK };
    let restore = Restore {
        snapshot: SourceSnapshot {
            selected: previous.clone(),
            enabled,
        },
    };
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

    let action = if restore
        .snapshot
        .enabled
        .iter()
        .any(|source| source == changed)
    {
        "select"
    } else {
        "enable-select"
    };
    assert_eq!(tis(&[action, changed]), "selected");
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
        "the key code of the same chord moves with the layout ({previous} -> {changed})"
    );
    // The new code registers for real, and releases.
    drop(
        client
            .register_hotkey(after.0, after.1, Arc::new(|| {}))
            .expect("the OS takes the chord under the new layout"),
    );
    println!(
        "macos_input_source_live: ok ({previous} -> {changed}: {} -> {})",
        before.0, after.0
    );
}

pub fn run() {
    tessera_backend_test_support::live_session::needs_disposable_desktop("macos_input_source_live");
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
