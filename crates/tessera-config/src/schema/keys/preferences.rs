// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed preference keys.

use tessera_settings::{
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS, ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT,
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY, CENTERED_MAX_WIDTH_PERCENT_BOUNDS,
    CENTERED_MAX_WIDTH_PERCENT_DEFAULT, CENTERED_MAX_WIDTH_PERCENT_KEY, HUD_DURATION_KEY,
    HUD_DURATION_MS_DEFAULT, HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN, OVERFLOW_POLICY_KEYS,
    WINDOW_RESIZE_STEP_KEY, WINDOW_RESIZE_STEP_MAX, WINDOW_RESIZE_STEP_MIN,
};

use super::decimal;
use crate::schema::{ConfigKey, KeyKind, ValueType};

/// The stored spelling of every overflow policy, as the schema lists the variants.
const OVERFLOW_POLICY_SPELLINGS: [&str; OVERFLOW_POLICY_KEYS.len()] = {
    let mut spellings = [""; OVERFLOW_POLICY_KEYS.len()];
    let mut index = 0;
    while index < spellings.len() {
        spellings[index] = OVERFLOW_POLICY_KEYS[index].1;
        index += 1;
    }
    spellings
};

pub(super) const PREFERENCES: &[ConfigKey] = &[
    // --- Preferences (PREFERENCE_KEYS) ---
    ConfigKey {
        key: HUD_DURATION_KEY,
        kind: KeyKind::Preference,
        value: ValueType::UnsignedInt {
            min: Some(HUD_DURATION_MS_MIN as u64),
            max: Some(HUD_DURATION_MS_MAX as u64),
        },
        default: Some(decimal_text!(HUD_DURATION_MS_DEFAULT)),
        doc: "How long the HUD stays on screen, in milliseconds. A value outside the limits is reported and read as 1200.",
    },
    ConfigKey {
        key: CENTERED_MAX_WIDTH_PERCENT_KEY,
        kind: KeyKind::Preference,
        value: ValueType::UnsignedInt {
            min: Some(CENTERED_MAX_WIDTH_PERCENT_BOUNDS.0 as u64),
            max: Some(CENTERED_MAX_WIDTH_PERCENT_BOUNDS.1 as u64),
        },
        default: Some(decimal_text!(CENTERED_MAX_WIDTH_PERCENT_DEFAULT)),
        doc: "Widest share of the area, in percent, that a lone window takes in the centered layout.",
    },
    ConfigKey {
        key: ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY,
        kind: KeyKind::Preference,
        value: ValueType::UnsignedInt {
            min: Some(ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS.0 as u64),
            max: Some(ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS.1 as u64),
        },
        default: Some(decimal_text!(ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT)),
        doc: "Narrowest column, in millimetres, that the adaptive-columns layout makes.",
    },
    ConfigKey {
        key: WINDOW_RESIZE_STEP_KEY,
        kind: KeyKind::Preference,
        value: ValueType::Float {
            min: Some(WINDOW_RESIZE_STEP_MIN),
            max: Some(WINDOW_RESIZE_STEP_MAX),
        },
        default: Some("5.0"),
        doc: "Percentage step for keyboard window resize operations.",
    },
    ConfigKey {
        key: "notify-new-version",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Check the public release list once a day and announce newer versions on this machine.",
    },
    ConfigKey {
        key: "mouse-follows-focus",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether the mouse cursor moves to the center of the newly focused window.",
    },
    ConfigKey {
        key: "focus-follows-mouse",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether moving the mouse over a window shifts active focus to it.",
    },
    ConfigKey {
        key: "mouse-swaps-windows",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether dragging a window onto another swaps their positions in the layout.",
    },
    ConfigKey {
        key: "mouse-resizes-windows",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether dragging window borders resizes tiled window panes.",
    },
    ConfigKey {
        key: "enables-layout-hud",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether the layout HUD overlay appears when cycling or selecting layouts.",
    },
    ConfigKey {
        key: "enables-layout-hud-on-space-change",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether the layout HUD overlay appears when switching workspaces.",
    },
    ConfigKey {
        key: "enables-window-count-hud",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether the layout HUD overlay shows the count of managed windows.",
    },
    ConfigKey {
        key: "debug-layout-info",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether verbose layout geometry information is logged.",
    },
    ConfigKey {
        key: "restore-layouts-on-launch",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether last-used layout assignments per output are restored at startup.",
    },
    ConfigKey {
        key: "independent-layouts-per-output",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether each output has a layout of its own; false shows one layout on every output.",
    },
    ConfigKey {
        key: "layout-suggestions",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether a layout is suggested, never applied, for an output whose shape suits one.",
    },
    ConfigKey {
        key: "active-layout",
        kind: KeyKind::Preference,
        value: ValueType::Str,
        default: None,
        doc: "Layout in use, for example wide. Tessera saves it, so that the next start resumes on it and the layouts cycle keeps its order. Empty or absent means the first layout of the cycle. A layout outside the cycle is used as it is. A key this build does not know is reported, kept in the file, and read as the first layout of the cycle. A value that is not text is reported, kept, and read as empty.",
    },
    ConfigKey {
        key: "new-windows-to-main",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether newly opened windows are inserted into the main pane.",
    },
    ConfigKey {
        key: "follow-space-thrown-windows",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether workspace focus follows windows sent to another workspace.",
    },
    ConfigKey {
        key: "follow-monitor-thrown-windows",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether focus follows a window moved to another monitor.",
    },
    ConfigKey {
        key: "return-windows-with-monitor",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether windows return to their places when a monitor returns.",
    },
    ConfigKey {
        key: "disable-padding-on-builtin-display",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether screen padding is skipped on the internal laptop screen.",
    },
    ConfigKey {
        key: "hide-menu-bar-icon",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether the Tessera icon in the system tray or menu bar is hidden.",
    },
    ConfigKey {
        key: "ignore-menu-bar",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether panels and docks are ignored, so that tiled windows can use their space.",
    },
    ConfigKey {
        key: "language",
        kind: KeyKind::Preference,
        value: ValueType::Str,
        default: Some("auto"),
        doc: "Interface language. TESSERA_LANG wins over this setting. auto takes the first of the system's preferred languages that Tessera has, or English. An unknown value is reported, kept, and read as auto.",
    },
    ConfigKey {
        key: "ui-style",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["auto", "gtk", "adwaita", "qt", "appkit", "winui", "iced"]),
        default: Some("auto"),
        doc: "Look of the interface. auto lets the session choose the best available provider; any other value names a provider. TESSERA_UI wins over this setting. An unknown or unavailable value is reported and read as auto. A change applies at the next start.",
    },
    ConfigKey {
        key: "theme",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["auto", "light", "dark"]),
        default: Some("auto"),
        doc: "Light or dark appearance: auto follows the system; an unknown value is reported, kept, and read as auto.",
    },
    ConfigKey {
        key: "accent-follow",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether Preferences paints the system accent (true) or the colour of accent-color (false).",
    },
    ConfigKey {
        key: "accent-color",
        kind: KeyKind::Preference,
        value: ValueType::Str,
        default: None,
        doc: "User accent for Preferences as #rrggbb; empty means the system accent. Used only while accent-follow is false; an invalid value is reported, kept, and read as empty.",
    },
    ConfigKey {
        key: "notification-style",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["system", "hud"]),
        default: Some("system"),
        doc: "Notification mechanism for user feedback (system or hud).",
    },
    ConfigKey {
        key: "window-decorations",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["keep", "hide-tiled"]),
        default: Some("keep"),
        doc: "Window-manager title bars and borders: keep them on every window, or hide them on tiled windows (floating windows keep theirs).",
    },
    ConfigKey {
        key: "overflow-policy",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&OVERFLOW_POLICY_SPELLINGS),
        default: Some("move-to-output"),
        doc: "What Tessera does with a window that does not fit its place in the layout. move-to-output tiles it on another monitor that has room, or floats it when none has. float takes it out of the layout. shrink-neighbors shrinks the windows around it, or floats it when that is not enough. minimize minimizes it.",
    },
    ConfigKey {
        key: "overflow-hud-warning",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether a HUD alert is displayed when the overflow policy triggers.",
    },
    ConfigKey {
        key: "per-workspace-layouts",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether each global workspace remembers its selected layout.",
    },
    ConfigKey {
        key: "window-sessions-launch",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("true"),
        doc: "Whether restoring a window session starts the installed applications that are not running.",
    },
    ConfigKey {
        key: "mcp-enabled",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether the embedded MCP server accepts AI agents. An agent can see the desktop and, in control mode, change it. The `tessera mcp` bridge the agent runs is built for Linux, macOS and Windows.",
    },
    ConfigKey {
        key: "mcp-mode",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["read-only", "control"]),
        default: Some("read-only"),
        doc: "What an MCP agent may do. read-only inspects windows. control can also switch layouts, resize the main pane and turn tiling on or off. It can move, focus, swap, float and stick windows too.",
    },
    ConfigKey {
        key: "mcp-allowed-tools",
        kind: KeyKind::Preference,
        value: ValueType::List,
        default: Some("[]"),
        doc: "MCP tool names to expose; empty means every tool the mode allows. Never enables a tool the mode forbids.",
    },
    ConfigKey {
        key: "smart-gaps",
        kind: KeyKind::Preference,
        value: ValueType::Enum(&["off", "single-tiled", "single-or-zoomed"]),
        default: Some("off"),
        doc: "When outer screen gaps collapse automatically (off, single-tiled, or single-or-zoomed).",
    },
    ConfigKey {
        key: "workspace-auto-back-and-forth",
        kind: KeyKind::Preference,
        value: ValueType::Bool,
        default: Some("false"),
        doc: "Whether selecting the currently active workspace switches back to the previous workspace.",
    },
];
