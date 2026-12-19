// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral user settings: the typed values the preferences window edits and the
//! application applies, with their defaults, limits and validation.
//!
//! No YAML, no file I/O and no platform code live here. `tessera-config` stores
//! these values and converts to and from them; `tessera-ui` edits them.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

mod floating;
pub mod limits;
mod preferences;
mod profiles;
mod settings;
pub mod shortcuts;

pub use floating::{FloatingBundle, RemovedFloatingRule, StoredValue};
pub use limits::{
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS, ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT,
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY, CENTERED_MAX_WIDTH_PERCENT_BOUNDS,
    CENTERED_MAX_WIDTH_PERCENT_DEFAULT, CENTERED_MAX_WIDTH_PERCENT_KEY, HUD_DURATION_KEY,
    HUD_DURATION_MS_DEFAULT, HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN, OVERFLOW_POLICY_KEYS,
    UNSIGNED_FULL_RANGE, UNSIGNED_KEYS, WINDOW_RESIZE_STEP_DEFAULT, WINDOW_RESIZE_STEP_KEY,
    WINDOW_RESIZE_STEP_MAX, WINDOW_RESIZE_STEP_MIN, float_bounds, unsigned_bounds,
};
pub use preferences::{
    DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT, InvalidPreference, InvalidPreferenceKind,
    LANGUAGE_AUTO, LanguagePreference, MOUSE_RESIZES_WINDOWS_DEFAULT, MOUSE_SWAPS_WINDOWS_DEFAULT,
    McpMode, NotificationStyle, Preferences, SmartGapsMode, ThemePreference, UiStyle,
    WindowDecorations, overflow_policy_key, parse_hex_rgb,
};
pub use profiles::{InvalidProfileKind, OverlayKey, PROFILE_PRIORITY_MAX, Profile, ProfileOverlay};
pub use settings::{Settings, UndecodableSection};
