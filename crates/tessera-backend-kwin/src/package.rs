// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script package this build ships, rendered from protocol constants and core policy.
//!
//! Every value the script compares with comes from `protocol.rs` or `tessera-core`; the bytes
//! the daemon compares with an installed script (`integrity`) carry the same version, bus names,
//! operations and restoration rule. Writing the package into a user's KWin data directory remains
//! the consent flow of `tessera-app`.

use std::sync::OnceLock;

use serde_json::json;
use tessera_backend::facets::{DecorationRefusal, Decorations};
use tessera_backend_bridge::{ExtensionPolicy, SCRIPT_PRELUDE};

use crate::protocol::{
    BUS_NAME, CommandKind, DENIED_CLIENT_SIDE, DENIED_FULLSCREEN, DENIED_UNKNOWN_WINDOW,
    DENIED_UNKNOWN_WORKSPACE, DENIED_WINDOW_FIXED, INTERFACE, LIVENESS_MS, OBJECT_PATH,
    PROTOCOL_VERSION, REGISTER_HOTKEYS, SCRIPT_PLUGIN_ID, UNREGISTER_HOTKEYS,
};
use tessera_backend::timing::hello_backoff_schedule;

/// The script logic: everything but the wire constants.
const BODY: &str = include_str!("../script/body.js");

/// The main script, relative to the package's `contents/` directory (KPackage resolves it there).
pub const MAIN_SCRIPT: &str = "code/main.js";

fn constants() -> String {
    let decoration_reached_by_state = Decorations::reached_by_state();
    let decoration_write_refusal_by_state = Decorations::write_refusal_by_state().map(|request| {
        request
            .map(|fullscreen| fullscreen.map(|decorated| decorated.map(DecorationRefusal::as_str)))
    });
    let operations: Vec<_> = CommandKind::ALL
        .into_iter()
        .map(CommandKind::wire_name)
        .chain([
            REGISTER_HOTKEYS,
            UNREGISTER_HOTKEYS,
            tessera_backend_bridge::POINTER_RESIZE_EVENT,
        ])
        .collect();
    let policy = ExtensionPolicy::new(PROTOCOL_VERSION, operations)
        .with("script_plugin_id", SCRIPT_PLUGIN_ID)
        .with("service", BUS_NAME)
        .with("object_path", OBJECT_PATH)
        .with("interface", INTERFACE)
        .with("denied_fullscreen", DENIED_FULLSCREEN)
        .with("denied_client_side", DENIED_CLIENT_SIDE)
        .with("denied_window_fixed", DENIED_WINDOW_FIXED)
        .with("denied_unknown_window", DENIED_UNKNOWN_WINDOW)
        .with("denied_unknown_workspace", DENIED_UNKNOWN_WORKSPACE)
        .with("liveness_ms", LIVENESS_MS)
        .with("hello_backoff_ms", hello_backoff_ms())
        .with(
            "unlimited_window_extent",
            tessera_backend::limits::UNLIMITED_WINDOW_EXTENT,
        )
        .with("decoration_reached_by_state", decoration_reached_by_state)
        .with(
            "decoration_write_refusal_by_state",
            decoration_write_refusal_by_state,
        );
    format!(
        "// Generated from protocol constants and tessera-backend decoration policy; logic follows from body.js.\n{}\n",
        policy.render_constants()
    )
}

/// The retry schedule of the script's `Hello`, in milliseconds.
fn hello_backoff_ms() -> Vec<u128> {
    hello_backoff_schedule()
        .iter()
        .map(std::time::Duration::as_millis)
        .collect()
}

/// The `main.js` of the package: the generated constants, the shared DTO helpers, then the
/// script logic.
pub fn main_js() -> &'static [u8] {
    static MAIN_JS: OnceLock<Vec<u8>> = OnceLock::new();
    MAIN_JS.get_or_init(|| {
        let mut script = constants();
        script.push_str(SCRIPT_PRELUDE);
        script.push('\n');
        script.push_str(tessera_backend::PRIMARY_OUTPUT_SCRIPT);
        script.push('\n');
        script.push_str(BODY);
        script.into_bytes()
    })
}

/// The `metadata.json` of the package KWin 6 loads.
pub fn metadata_json() -> Vec<u8> {
    let metadata = json!({
        "KPlugin": {
            "Name": "Tessera Wayland Integration",
            "Description": "Opt-in KWin script providing versioned window management IPC for Tessera.",
            "Id": SCRIPT_PLUGIN_ID,
            "Version": env!("CARGO_PKG_VERSION"),
            "Authors": [{ "Name": "Tessera Team" }],
            "License": "GPL-2.0-or-later",
        },
        "KPackageStructure": "KWin/Script",
        "X-Plasma-API": "javascript",
        "X-Plasma-MainScript": MAIN_SCRIPT,
        "protocol-version": PROTOCOL_VERSION,
    });
    serde_json::to_vec_pretty(&metadata).expect("metadata serializes")
}

#[cfg(test)]
mod tests {
    use super::main_js;

    #[test]
    fn generated_script_receives_shared_runtime_timings() {
        use crate::protocol::LIVENESS_MS;

        let script = std::str::from_utf8(main_js()).expect("generated script is UTF-8");
        assert!(script.contains(&format!("const LIVENESS_MS = {LIVENESS_MS};")));
        assert!(script.contains("const HELLO_BACKOFF_MS = [5000,10000,20000,40000,60000];"));
        assert!(script.contains("const WATCH_MS = LIVENESS_MS;"));
        assert!(script.contains(
            "const DECORATION_REACHED_BY_STATE = [[[true,true],[true,false]],[[false,false],[true,true]]];"
        ));
        assert!(script.contains(
            r#"const DECORATION_WRITE_REFUSAL_BY_STATE = [[[null,null],["fullscreen","fullscreen"]],[["client-side",null],["fullscreen","fullscreen"]]];"#
        ));
    }
}
