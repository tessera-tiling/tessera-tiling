// SPDX-License-Identifier: Elastic-2.0
//! The OS sandbox around the layout sidecar and the environment it receives.
//!
//! One binary for the area. The modules are gated by the platform that can
//! run them, so each item here carries the gate of the modules that use it.

/// The JSON of an `evaluate` request for one 10x10 window `1` on a 100x100
/// screen, for tests that talk to the sidecar below the typed client.
#[cfg(all(any(target_os = "linux", target_os = "macos"), feature = "sidecar"))]
fn raw_evaluate_request(source: &str, timeout_ms: u64) -> serde_json::Value {
    use serde_json::json;
    use tessera_protocol::PROTOCOL_VERSION;

    json!({
        "protocol_version": PROTOCOL_VERSION,
        "operation": { "kind": "evaluate" },
        "source": source,
        "windows": [{
            "id": "1",
            "frame": { "x": 0, "y": 0, "width": 10, "height": 10 },
            "isFocused": false
        }],
        "screen_frame": { "x": 0, "y": 0, "width": 100, "height": 100 },
        "state": null,
        "extended_frames": null,
        "timeout_ms": timeout_ms
    })
}

/// A layout that assigns the whole screen to window `1`: a response carrying
/// that assignment proves the script ran.
#[cfg(all(any(target_os = "linux", target_os = "macos"), feature = "sidecar"))]
const FULL_SCREEN_LAYOUT: &str = "function layout() { return { getFrameAssignments: function (windows, screen) { \
    var assignments = {}; \
    assignments[windows[0].id] = { x: 0, y: 0, width: screen.width, height: screen.height }; \
    return assignments; } }; }";

mod binary_hardening;
mod environment;
mod macos;
mod process_sandbox;
