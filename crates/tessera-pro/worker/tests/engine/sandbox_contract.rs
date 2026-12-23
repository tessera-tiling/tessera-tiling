// SPDX-License-Identifier: Elastic-2.0
//! The QuickJS sandbox exposes no ambient host globals (process, filesystem,
//! network or module loaders) to layout scripts.

#![cfg(feature = "sidecar")]

use tessera_protocol::request::{Frame, JsWindow};
use tessera_worker::engine::LayoutEngine;

use crate::request::make_eval_request;

#[test]
fn sandbox_strictly_denies_host_process_filesystem_network_and_module_globals() {
    let mut engine = LayoutEngine::new();

    // Verify all common host ambient globals are strictly undefined
    let probe_script = r#"
        function layout() {
            return {
                getFrameAssignments: function(windows, screen, state) {
                    var exposed = [];
                    if (typeof process !== "undefined") exposed.push("process");
                    if (typeof require !== "undefined") exposed.push("require");
                    if (typeof fetch !== "undefined") exposed.push("fetch");
                    if (typeof XMLHttpRequest !== "undefined") exposed.push("XMLHttpRequest");
                    if (typeof WebSocket !== "undefined") exposed.push("WebSocket");
                    if (typeof Deno !== "undefined") exposed.push("Deno");
                    if (typeof Bun !== "undefined") exposed.push("Bun");
                    if (typeof std !== "undefined") exposed.push("std");
                    if (typeof os !== "undefined") exposed.push("os");
                    if (typeof fs !== "undefined") exposed.push("fs");
                    if (typeof scriptArgs !== "undefined") exposed.push("scriptArgs");

                    if (exposed.length > 0) {
                        throw new Error("ambient_host_leak: " + exposed.join(","));
                    }

                    var out = {};
                    out[windows[0].id] = { x: 0, y: 0, width: 100, height: 100 };
                    return out;
                }
            };
        }
    "#;

    let req = make_eval_request(
        probe_script,
        vec![JsWindow::new(
            "1",
            Frame::new(0.0, 0.0, 100.0, 100.0),
            false,
        )],
        Frame::new(0.0, 0.0, 3840.0, 2160.0),
        None,
        1_000,
    );

    let response = engine.evaluate(&req);
    assert!(
        response.error.is_none(),
        "host globals must not be exposed: {:?}",
        response.error
    );
    assert!(response.assignments.is_some());
}
