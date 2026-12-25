// SPDX-License-Identifier: GPL-3.0-or-later
//! The extension policy: the operations, limits and window types the shell extension is generated with.

use super::*;

/// The GNOME types of the core roles whose window type the tiler may tile
/// ([`tessera_core::rules::WindowType::is_tileable`]).
pub(super) fn snapshot_window_types() -> Vec<WireWindowType> {
    WindowRole::ALL
        .into_iter()
        .map(WireWindowType::from_core_role)
        .filter(|wire| wire.window_type().is_tileable())
        .collect()
}

/// The policy Rust owns and `extension.js` enforces on its side of the socket. The extension
/// runs inside the Shell and cannot import Rust, so it carries this value as the `POLICY` constant
/// between its generated markers, and `tests/js_ops.rs` fails when its behaviour differs from
/// it. Print the current block with
/// `cargo test -p tessera-backend-gnome --test gnome_behavior -- --ignored --nocapture print_extension_policy`.
#[must_use]
pub fn extension_policy() -> serde_json::Value {
    policy().to_value()
}

/// The `POLICY` block `extension/policy.js` carries, as `export const POLICY = {...};`.
#[must_use]
pub fn extension_policy_module() -> String {
    policy().render_module()
}

pub(super) fn policy() -> tessera_backend_bridge::ExtensionPolicy {
    let names = |operations: &[BackendOperation]| -> Vec<&'static str> {
        operations.iter().map(|op| op.as_str()).collect()
    };
    let implemented: Vec<BackendOperation> =
        crate::client::implemented_operations().iter().collect();
    use tessera_core::actions::keys::{BaseModifier, accelerator_key, named_key_spellings};

    let modifier_names: std::collections::BTreeMap<_, _> = [
        ("primary", "control"),
        ("control", "control"),
        ("ctrl", "control"),
        ("ctl", "control"),
        ("alt", "option"),
        ("mod1", "option"),
        ("shift", "shift"),
        ("super", "super"),
        ("mod4", "super"),
    ]
    .into_iter()
    .map(|(alias, name)| {
        (
            alias,
            BaseModifier::from_alias(name)
                .expect("known modifier")
                .name(),
        )
    })
    .collect();
    let protected_modifiers = [
        BaseModifier::Control,
        BaseModifier::Alt,
        BaseModifier::Super,
    ]
    .map(BaseModifier::name);
    let key_names: std::collections::BTreeMap<_, _> = named_key_spellings()
        .filter_map(|name| {
            accelerator_key(name).map(|canonical| (name, canonical.to_ascii_lowercase()))
        })
        .collect();
    let mut hotkeys = crate::hotkeys::extension_rule();
    hotkeys["modifier_names"] = serde_json::json!(modifier_names);
    hotkeys["protected_modifiers"] = serde_json::json!(protected_modifiers);
    hotkeys["key_names"] = serde_json::json!(key_names);
    let snapshot_window_types = snapshot_window_types();
    let non_text_keysyms: std::collections::BTreeSet<String> = hotkeys["non_text_keysyms"]
        .as_array()
        .expect("GNOME hotkey policy has a non-text keysym list")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(|name| {
            key_names
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_owned())
        })
        .collect();
    hotkeys["non_text_keysyms"] = serde_json::json!(non_text_keysyms);
    let mut announced = names(&implemented);
    announced.push(tessera_backend_bridge::POINTER_RESIZE_EVENT);
    tessera_backend_bridge::ExtensionPolicy::new(PROTOCOL_VERSION, announced)
        .with("extension_uuid", EXTENSION_UUID)
        .with("socket_name", crate::connector::SOCKET_NAME)
        .with(
            "reasons",
            serde_json::json!({
                "controller_busy": REASON_CONTROLLER_BUSY,
                "invalid_token": REASON_INVALID_TOKEN,
                "foreign_peer": REASON_FOREIGN_PEER,
                "observer_read_only": REASON_OBSERVER_READ_ONLY,
                "unknown_role": REASON_UNKNOWN_ROLE,
                "handshake_required": REASON_HANDSHAKE_REQUIRED,
                "extension_disabled": REASON_EXTENSION_DISABLED,
                "stale_epoch": REASON_STALE_EPOCH,
                "window_not_found": REASON_WINDOW_NOT_FOUND,
                "workspace_not_found": REASON_WORKSPACE_NOT_FOUND,
                "pointer_unavailable": REASON_POINTER_UNAVAILABLE,
                "hotkeys_malformed": REASON_HOTKEYS_MALFORMED,
                "hotkeys_unavailable": REASON_HOTKEYS_UNAVAILABLE,
                "indicator_unavailable": REASON_INDICATOR_UNAVAILABLE,
                "indicator_malformed": REASON_INDICATOR_MALFORMED,
                "indicator_failed": REASON_INDICATOR_FAILED,
            }),
        )
        .with(
            "operations",
            serde_json::json!({
                "with_hotkeys": names(&crate::client::HOTKEY_OPERATIONS),
                "with_indicator": [crate::indicator::INDICATOR_OPERATION],
                "observer": names(&OBSERVER_OPERATIONS),
                "observer_commands": OBSERVER_COMMANDS,
            }),
        )
        .with(
            "limits",
            serde_json::json!({
                "max_queued_bytes": tessera_backend_bridge::MAX_FRAME_BYTES,
                "max_connections": tessera_backend::limits::MAX_EXTENSION_CONNECTIONS,
                "handshake_deadline_s": tessera_backend::limits::EXTENSION_HANDSHAKE_DEADLINE_S,
                "idle_deadline_s": tessera_backend::limits::EXTENSION_IDLE_DEADLINE_S,
                "primary_output_fallback_index": tessera_backend::facets::PRIMARY_OUTPUT_FALLBACK_INDEX,
                "rate_burst": tessera_backend::RATE_BURST,
                "rate_per_second": tessera_backend::RATE_PER_SECOND,
                "bytes_burst": tessera_backend::BYTES_BURST,
                "bytes_per_second": tessera_backend::BYTES_PER_SECOND,
                "unlimited_window_extent": tessera_backend::limits::UNLIMITED_WINDOW_EXTENT,
            }),
        )
        .with("card_application_id", tessera_core::shell::CARD_APPLICATION_ID)
        .with("system_peer_executables", tessera_core::shell::SYSTEM_EXECUTABLES)
        .with("snapshot_window_types", snapshot_window_types)
        .with("hotkeys", hotkeys)
        .with(
            "indicator",
            serde_json::json!({
                "attention_icon": {
                    "false": tessera_backend::limits::INDICATOR_ATTENTION_ICON[0],
                    "true": tessera_backend::limits::INDICATOR_ATTENTION_ICON[1],
                },
                "max_items": tessera_backend::limits::MAX_INDICATOR_ITEMS,
                "max_depth": tessera_backend::limits::MAX_INDICATOR_DEPTH,
                "max_text": tessera_backend::limits::MAX_INDICATOR_TEXT,
                "image_width": tessera_backend::limits::INDICATOR_IMAGE_WIDTH,
                "dimmed_opacity": tessera_backend::limits::INDICATOR_ORGANIZING_OPACITY[0],
                "organizing_opacity": {
                    "false": tessera_backend::limits::INDICATOR_ORGANIZING_OPACITY[0],
                    "true": tessera_backend::limits::INDICATOR_ORGANIZING_OPACITY[1],
                },
                "fallback_icon": tessera_backend::limits::INDICATOR_FALLBACK_ICON,
                "hint_opacity": tessera_backend::limits::INDICATOR_HINT_OPACITY,
                "hint_padding_px": tessera_backend::limits::INDICATOR_HINT_PADDING_PX,
                "kinds": crate::indicator::INDICATOR_KINDS,
                "image_height": tessera_backend::limits::INDICATOR_IMAGE_HEIGHT,
                "image_bytes": tessera_backend::limits::INDICATOR_IMAGE_BYTES,
            }),
        )
}
