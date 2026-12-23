// SPDX-License-Identifier: GPL-3.0-or-later
//! Defaults, accepted ranges and stored spellings of the bounded settings.

use tessera_core::{
    model::RESIZE_STEP_PERCENT_BOUNDS,
    overflow::OverflowPolicy,
    window_limit::{SMALL_WINDOW_SIZE_DEFAULT, SMALL_WINDOW_SIZE_MAX, SMALL_WINDOW_SIZE_MIN},
};

/// The stored key of the window resize step.
pub const WINDOW_RESIZE_STEP_KEY: &str = "window-resize-step";
/// The stored key of the HUD duration.
pub const HUD_DURATION_KEY: &str = "hud-duration-ms";

/// The stored key of the widest share of the area a lone `centered` window takes.
pub const CENTERED_MAX_WIDTH_PERCENT_KEY: &str = "centered-max-width-percent";
/// The stored key of the narrowest column `adaptive-columns` makes.
pub const ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY: &str = "adaptive-column-min-width-mm";

/// Default for `centered-max-width-percent`.
pub const CENTERED_MAX_WIDTH_PERCENT_DEFAULT: u32 = 60;
/// Inclusive bounds of `centered-max-width-percent`.
pub const CENTERED_MAX_WIDTH_PERCENT_BOUNDS: (u32, u32) = (30, 100);
/// Default for `adaptive-column-min-width-mm`.
pub const ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT: u32 = 300;
/// Inclusive bounds of `adaptive-column-min-width-mm`.
pub const ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS: (u32, u32) = (150, 800);

/// Every overflow policy with its stored spelling, in the order the schema lists them.
pub const OVERFLOW_POLICY_KEYS: [(OverflowPolicy, &str); 4] = [
    (OverflowPolicy::MoveToOutput, "move-to-output"),
    (OverflowPolicy::Float, "float"),
    (OverflowPolicy::ShrinkNeighbors, "shrink-neighbors"),
    (OverflowPolicy::Minimize, "minimize"),
];

/// Default for `window-resize-step`: a percentage, not a ratio.
pub const WINDOW_RESIZE_STEP_DEFAULT: f64 = 5.0;
/// Smallest accepted `window-resize-step`.
pub const WINDOW_RESIZE_STEP_MIN: f64 = RESIZE_STEP_PERCENT_BOUNDS.0;
/// Largest accepted `window-resize-step`.
pub const WINDOW_RESIZE_STEP_MAX: f64 = RESIZE_STEP_PERCENT_BOUNDS.1;

/// Default for `hud-duration-ms`: how long the HUD stays on screen.
///
/// 1200 ms, long enough to read the layout name; the floor stays 600 ms.
pub const HUD_DURATION_MS_DEFAULT: u32 = 1200;
/// Smallest accepted `hud-duration-ms`.
pub const HUD_DURATION_MS_MIN: u32 = 600;
/// Largest accepted `hud-duration-ms`.
pub const HUD_DURATION_MS_MAX: u32 = 5000;

/// Accepted bounds for the main-pane count layout option.
pub const MAIN_PANE_COUNT_BOUNDS: (u32, u32) = (1, 32);
/// Accepted bounds for the main-pane ratio layout option.
pub const MAIN_PANE_RATIO_BOUNDS: (u32, u32) = tessera_core::commands::MAIN_RATIO_PERCENT_BOUNDS;

/// Inclusive bounds of every unsigned setting but `hud-duration-ms`.
pub const UNSIGNED_FULL_RANGE: (u32, u32) = (0, u32::MAX);

/// Every unsigned-integer setting the Preferences window edits; `small-window-size` has fixed bounds.
pub const UNSIGNED_KEYS: &[&str] = &[
    HUD_DURATION_KEY,
    "window-max-count",
    "window-margin-size",
    "window-minimum-width",
    "window-minimum-height",
    "small-window-size",
    "screen-padding-top",
    "screen-padding-right",
    "screen-padding-bottom",
    "screen-padding-left",
    CENTERED_MAX_WIDTH_PERCENT_KEY,
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY,
];

/// The `small-window-size` threshold `value` means: 0 reads as the default, so a
/// value typed in Preferences applies as a load of the saved file reads it.
#[must_use]
pub const fn small_window_size(value: u32) -> u32 {
    if value == 0 {
        SMALL_WINDOW_SIZE_DEFAULT
    } else {
        value
    }
}

/// Inclusive bounds of an unsigned-integer setting.
/// `None` when `key` is not one.
#[must_use]
pub fn unsigned_bounds(key: &str) -> Option<(u32, u32)> {
    if key == HUD_DURATION_KEY {
        return Some((HUD_DURATION_MS_MIN, HUD_DURATION_MS_MAX));
    }
    if key == CENTERED_MAX_WIDTH_PERCENT_KEY {
        return Some(CENTERED_MAX_WIDTH_PERCENT_BOUNDS);
    }
    if key == ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY {
        return Some(ADAPTIVE_COLUMN_MIN_WIDTH_MM_BOUNDS);
    }
    if key == "small-window-size" {
        return Some((SMALL_WINDOW_SIZE_MIN, SMALL_WINDOW_SIZE_MAX));
    }
    UNSIGNED_KEYS.contains(&key).then_some(UNSIGNED_FULL_RANGE)
}

/// Inclusive bounds of a float setting. `None` when `key` is not one.
#[must_use]
pub fn float_bounds(key: &str) -> Option<(f64, f64)> {
    (key == WINDOW_RESIZE_STEP_KEY).then_some((WINDOW_RESIZE_STEP_MIN, WINDOW_RESIZE_STEP_MAX))
}
