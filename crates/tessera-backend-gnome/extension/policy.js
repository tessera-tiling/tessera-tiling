// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * The policy Tessera's Rust side owns, as this extension enforces it on its side of the socket. Every
 * module reads it from here; nothing else in the extension states a protocol version, a refusal reason,
 * an operation name or a limit.
 */

// BEGIN GENERATED POLICY: the value of `protocol::extension_policy()` (tessera-backend-gnome), the policy
// Rust owns and the extension enforces on its side of the socket. Never edited by hand: `tests/js_ops.rs`
// fails when the extension behaves differently from Rust, and prints the command that regenerates the block.
export const POLICY = {
  "card_application_id": "app.tesseratiling.Tessera.Card",
  "extension_uuid": "tessera-integration@tesseratiling.app",
  "geometry": {
    "unmaximize_before_move": true
  },
  "hotkeys": {
    "key_names": {
      "apostrophe": "apostrophe",
      "backslash": "backslash",
      "backspace": "backspace",
      "bracketleft": "bracketleft",
      "bracketright": "bracketright",
      "comma": "comma",
      "delete": "delete",
      "down": "down",
      "end": "end",
      "enter": "return",
      "equal": "equal",
      "esc": "escape",
      "escape": "escape",
      "grave": "grave",
      "home": "home",
      "insert": "insert",
      "left": "left",
      "minus": "minus",
      "next": "page_down",
      "page_down": "page_down",
      "page_up": "page_up",
      "pagedown": "page_down",
      "pageup": "page_up",
      "period": "period",
      "prior": "page_up",
      "quote": "apostrophe",
      "return": "return",
      "right": "right",
      "semicolon": "semicolon",
      "slash": "slash",
      "space": "space",
      "tab": "tab",
      "up": "up"
    },
    "max_function_key": 35,
    "max_grabs": 256,
    "max_hotkeys": 256,
    "modes": 3,
    "modifier_names": {
      "alt": "option",
      "control": "control",
      "ctl": "control",
      "ctrl": "control",
      "mod1": "option",
      "mod4": "command",
      "primary": "control",
      "shift": "shift",
      "super": "command"
    },
    "non_text_keysyms": [
      "backspace",
      "delete",
      "down",
      "end",
      "escape",
      "home",
      "insert",
      "iso_left_tab",
      "kp_enter",
      "left",
      "menu",
      "page_down",
      "page_up",
      "pause",
      "print",
      "return",
      "right",
      "scroll_lock",
      "tab",
      "up"
    ],
    "non_text_prefix": "xf86",
    "protected_modifiers": [
      "control",
      "option",
      "command"
    ],
    "refusals": {
      "grabbed": "grabbed",
      "occupied": "occupied",
      "unmodified_text_key": "unmodified_text_key"
    }
  },
  "indicator": {
    "attention_icon": {
      "false": null,
      "true": "dialog-warning-symbolic"
    },
    "fallback_icon": "view-grid-symbolic",
    "hint_opacity": 178,
    "hint_padding_px": 24,
    "image_bytes": 2280,
    "image_height": 19,
    "image_width": 30,
    "kinds": [
      "action",
      "check",
      "radio",
      "separator",
      "header",
      "submenu"
    ],
    "max_depth": 2,
    "max_items": 64,
    "max_text": 256,
    "organizing_opacity": {
      "false": 110,
      "true": 255
    }
  },
  "limits": {
    "bytes_burst": 2097152.0,
    "bytes_per_second": 1048576.0,
    "handshake_deadline_s": 8,
    "idle_deadline_s": 600,
    "max_connections": 8,
    "max_frame_bytes": 1048576,
    "max_queued_bytes": 1048576,
    "max_windows_per_page": 256,
    "primary_output_fallback_index": 0,
    "rate_burst": 256.0,
    "rate_per_second": 128.0,
    "unlimited_window_extent": 16384
  },
  "operations": {
    "announced": [
      "window_enumerate",
      "window_observe",
      "window_geometry_read",
      "window_move",
      "window_resize",
      "window_unmaximize",
      "window_minimize",
      "window_maximize",
      "window_fullscreen",
      "window_focus_read",
      "window_focus_request",
      "workspace_enumerate",
      "workspace_observe",
      "workspace_activate",
      "window_workspace_move",
      "window_sticky",
      "output_enumerate",
      "output_geometry_read",
      "output_observe",
      "window_inspect",
      "pointer_read",
      "window_resize_started"
    ],
    "observer": [
      "window_enumerate",
      "window_observe",
      "window_geometry_read",
      "window_focus_read",
      "workspace_enumerate",
      "workspace_observe",
      "window_inspect",
      "output_enumerate",
      "output_geometry_read",
      "output_observe"
    ],
    "observer_commands": [
      "request_snapshot_page",
      "request_workspaces",
      "request_inspection"
    ],
    "with_hotkeys": [
      "global_hotkey_register",
      "global_hotkey_unregister"
    ],
    "with_indicator": [
      "indicator_publish"
    ]
  },
  "panel_application_id": "app.tesseratiling.Tessera.Shortcuts",
  "protocol_version": 9,
  "reasons": {
    "controller_busy": "Controller already attached",
    "extension_disabled": "Extension disabled",
    "foreign_peer": "Peer is not the Tessera executable",
    "handshake_required": "Handshake required",
    "hotkeys_malformed": "Malformed hotkeys",
    "hotkeys_unavailable": "Hotkeys unavailable",
    "indicator_failed": "Indicator failed",
    "indicator_malformed": "Malformed indicator",
    "indicator_unavailable": "Indicator unavailable",
    "invalid_token": "Invalid session token",
    "observer_read_only": "Observer is read-only",
    "pointer_unavailable": "Pointer unavailable",
    "stale_epoch": "Stale epoch",
    "unknown_role": "Unknown role",
    "window_not_found": "Window not found",
    "workspace_not_found": "Workspace not found"
  },
  "snapshot_window_types": [
    "normal"
  ],
  "socket_name": "tessera-gnome.sock",
  "system_peer_executables": [
    "/usr/bin/tessera",
    "/usr/local/bin/tessera"
  ]
};
// END GENERATED POLICY
