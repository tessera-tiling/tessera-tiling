// SPDX-License-Identifier: GPL-3.0-or-later
//! The complete settings snapshot a UI provider reads: what the preferences
//! window shows, whatever the store it came from.

use tessera_core::layout::LayoutId;

use crate::floating::FloatingBundle;
use crate::preferences::Preferences;
use crate::shortcuts::Bindings;
use tessera_core::window_limit::{SMALL_WINDOW_SIZE_DEFAULT, WINDOW_MAX_COUNT_DEFAULT};

/// A part of the settings the store could not decode; the snapshot holds the
/// defaults for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndecodableSection {
    /// The typed preferences.
    Preferences,
    /// The shortcut bindings.
    Bindings,
    /// A single shortcut could not be decoded.
    Command,
}

/// Every setting the preferences window shows. Defaults match the shipped
/// reference configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Layouts the cycle goes through, in user order.
    pub layouts: Vec<LayoutId>,
    /// Whether windows keep a gap between them.
    pub window_margins: bool,
    /// Whether window margins only apply when more than one window is visible.
    pub smart_window_margins: bool,
    /// Gap between windows, in pixels, when `window_margins` is on.
    pub window_margin_size: u32,
    /// Minimum tiled window width, in pixels; `0` disables the limit.
    pub window_minimum_width: u32,
    /// Minimum tiled window height, in pixels; `0` disables the limit.
    pub window_minimum_height: u32,
    /// Applications or window titles that float instead of tiling.
    pub floating: Vec<FloatingBundle>,
    /// Whether `floating` lists what must stay tiled.
    pub floating_is_blacklist: bool,
    /// Whether windows smaller than `small_window_size` float.
    pub float_small_windows: bool,
    /// Threshold, in pixels, used by `float_small_windows`.
    pub small_window_size: u32,
    /// Padding between the screen edge and the tiling area, in pixels.
    pub screen_padding_top: u32,
    pub screen_padding_right: u32,
    pub screen_padding_bottom: u32,
    pub screen_padding_left: u32,
    /// Whether tiling is currently enabled.
    pub tiling_enabled: bool,
    /// Maximum number of windows to tile; `0` disables the limit.
    pub window_max_count: u32,
    /// The typed preferences.
    pub preferences: Preferences,
    /// The shortcut bindings.
    pub bindings: Bindings,
    /// Parts the store could not decode.
    pub undecodable: Vec<UndecodableSection>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layouts: LayoutId::DEFAULT_CYCLE.to_vec(),
            window_margins: false,
            smart_window_margins: false,
            window_margin_size: 0,
            window_minimum_width: 0,
            window_minimum_height: 0,
            floating: Vec::new(),
            floating_is_blacklist: true,
            float_small_windows: true,
            small_window_size: SMALL_WINDOW_SIZE_DEFAULT,
            screen_padding_top: 0,
            screen_padding_right: 0,
            screen_padding_bottom: 0,
            screen_padding_left: 0,
            tiling_enabled: true,
            window_max_count: WINDOW_MAX_COUNT_DEFAULT,
            preferences: Preferences::default(),
            bindings: Bindings::default(),
            undecodable: Vec::new(),
        }
    }
}
