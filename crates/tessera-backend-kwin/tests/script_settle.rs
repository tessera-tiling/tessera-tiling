// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs `tests/js/settle.js` (main.js against a fake KWin) under `node`. Node is required:
//! a missing interpreter fails the test instead of passing without running the script.

#![cfg(target_os = "linux")]

use std::path::PathBuf;

use crate::node_script;

fn run(name: &str) {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/js")
        .join(name);
    let mut node = node_script::harness(&script);
    let output = node
        .command
        .output()
        .unwrap_or_else(|e| panic!("`node` is required to run tests/js/{name}: {e}"));
    assert!(
        output.status.success(),
        "{name} failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn main_js_answers_a_move_with_its_frame_and_a_resize_without_waiting() {
    run("settle.js");
}

/// Focus, workspace, move-to-workspace and sticky answer with the state read back.
#[test]
fn main_js_answers_state_operations_with_the_state_it_reads_back() {
    run("observe.js");
}

/// Windows that exist at load report their frames, a closed window is forgotten, a refusal
/// meant for a superseded session leaves the current one alone, and a session lost to a dead
/// `Poll` or a refusal says `Hello` again with no window event.
#[test]
fn main_js_follows_window_and_session_lifecycles() {
    run("lifecycle.js");
}

/// Shared output contract: `tests/support/script_behavior.rs`.
#[test]
fn main_js_reports_output_geometry_and_window_associations() {
    run("geometry.js");
}
