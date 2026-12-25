// SPDX-License-Identifier: GPL-3.0-or-later
//! The decoded setting keys.

use tessera_core::window_limit::{
    SMALL_WINDOW_SIZE_DEFAULT, SMALL_WINDOW_SIZE_MAX, SMALL_WINDOW_SIZE_MIN,
    WINDOW_MAX_COUNT_DEFAULT,
};

use super::decimal;
use crate::schema::{ConfigKey, KeyKind, ValueType};

pub(super) const SETTINGS: &[ConfigKey] = &[
    // --- Decoded Settings (WireConfig / KNOWN_KEYS fields) ---
    ConfigKey {
        key: "window-max-count",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some(decimal_text!(WINDOW_MAX_COUNT_DEFAULT)),
        doc: "Maximum number of windows on each monitor of a workspace; 0 means unlimited.",
    },
    ConfigKey {
        key: "tiling-enabled",
        kind: KeyKind::Setting,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether automatic window tiling management is active.",
    },
    ConfigKey {
        key: "layouts",
        kind: KeyKind::Layout,
        value: ValueType::List,
        default: Some("[\"tall\", \"wide\", \"maximized\", \"column\"]"),
        doc: "Ordered list of layout algorithm keys cycled through by the user.",
    },
    ConfigKey {
        key: "window-margins",
        kind: KeyKind::Setting,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether tiled windows maintain outer margin spacing between them.",
    },
    ConfigKey {
        key: "smart-window-margins",
        kind: KeyKind::Setting,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether window margins only apply when more than one window is visible.",
    },
    ConfigKey {
        key: "window-margin-size",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Gap between tiled windows in pixels when window-margins is enabled.",
    },
    ConfigKey {
        key: "window-minimum-width",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Minimum width for tiled windows in pixels; 0 disables the limit.",
    },
    ConfigKey {
        key: "window-minimum-height",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Minimum height for tiled windows in pixels; 0 disables the limit.",
    },
    ConfigKey {
        key: "floating",
        kind: KeyKind::Setting,
        value: ValueType::List,
        default: Some("[]"),
        doc: "Applications or window title patterns that float instead of tiling.",
    },
    ConfigKey {
        key: "floating-is-blacklist",
        kind: KeyKind::Setting,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether the floating rules list acts as a blacklist (true) or whitelist (false).",
    },
    ConfigKey {
        key: "float-small-windows",
        kind: KeyKind::Setting,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether windows smaller than small-window-size float automatically. The size judged is the one a window has on its own, never the tile Tessera gave it.",
    },
    ConfigKey {
        key: "small-window-size",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(SMALL_WINDOW_SIZE_MIN as u64),
            max: Some(SMALL_WINDOW_SIZE_MAX as u64),
        },
        default: Some(decimal_text!(SMALL_WINDOW_SIZE_DEFAULT)),
        doc: "Size threshold in pixels for float-small-windows; 0 reads as the default 500.",
    },
    ConfigKey {
        key: "screen-padding-top",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Padding in pixels between the top screen edge and the tiling area.",
    },
    ConfigKey {
        key: "screen-padding-right",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Padding in pixels between the right screen edge and the tiling area.",
    },
    ConfigKey {
        key: "screen-padding-bottom",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Padding in pixels between the bottom screen edge and the tiling area.",
    },
    ConfigKey {
        key: "screen-padding-left",
        kind: KeyKind::Setting,
        value: ValueType::UnsignedInt {
            min: Some(0),
            max: Some(u32::MAX as u64),
        },
        default: Some("0"),
        doc: "Padding in pixels between the left screen edge and the tiling area.",
    },
];
