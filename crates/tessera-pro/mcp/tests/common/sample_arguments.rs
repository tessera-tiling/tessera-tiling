// SPDX-License-Identifier: Elastic-2.0
//! Arguments that each tool of the registry accepts. The tests of `tessera-pro` read this file too.

use serde_json::{Value, json};

/// Valid arguments for each tool (`{}` for the argument-less ones).
pub fn sample_arguments(tool: &str) -> Value {
    match tool {
        "select_layout" => json!({"layout": "tall"}),
        "select_custom_layout" => json!({"key": "spiral"}),
        "set_main_ratio" => json!({"ratio": 0.5}),
        "adjust_main_pane" => json!({"direction": "expand"}),
        "focus_direction" | "swap_direction" => json!({"direction": "left"}),
        "swap_windows" => json!({"left": 1, "right": 2}),
        "move_window_to_output" => json!({"window": 1, "output": 1}),
        "throw_focused_to_workspace" => json!({"workspace": "left"}),
        "set_tiling" => json!({"enabled": true}),
        "focus_window" => json!({"window": 1}),
        "set_window_floating" => json!({"window": 1, "floating": true}),
        "set_window_sticky" => json!({"window": 1, "sticky": true}),
        "move_window_to_workspace" => json!({"window": 1, "workspace": 0}),
        "save_preset" | "apply_preset" => json!({"name": "coding"}),
        "set_main_pane_count" => json!({"count": 2}),
        "focus_same_app" => json!({"forward": true}),
        "apply_batch" => json!({"commands": [{"tool": "focus_main", "arguments": {}}]}),
        _ => json!({}),
    }
}
