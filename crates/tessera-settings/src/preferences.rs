// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed user preferences: the neutral values the preferences window edits and
//! the application applies; `tessera-config` stores them.

mod choices;
mod language;
mod overflow_policy;

pub use choices::{
    McpMode, NotificationStyle, SmartGapsMode, ThemePreference, UiStyle, WindowDecorations,
};
pub use language::{LANGUAGE_AUTO, LanguagePreference};
pub use overflow_policy::overflow_policy_key;

use serde::{Deserialize, Serialize};
use tessera_core::overflow::OverflowPolicy;

use crate::limits::{
    ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT, ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY,
    CENTERED_MAX_WIDTH_PERCENT_DEFAULT, CENTERED_MAX_WIDTH_PERCENT_KEY, HUD_DURATION_KEY,
    HUD_DURATION_MS_DEFAULT, HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN, WINDOW_RESIZE_STEP_DEFAULT,
    WINDOW_RESIZE_STEP_KEY, WINDOW_RESIZE_STEP_MAX, WINDOW_RESIZE_STEP_MIN,
};

/// Default for `mouse-swaps-windows`; the key is absent from the default document.
pub const MOUSE_SWAPS_WINDOWS_DEFAULT: bool = true;

/// Default for `mouse-resizes-windows`; the key is absent from the default document.
pub const MOUSE_RESIZES_WINDOWS_DEFAULT: bool = true;

/// Default for `disable-padding-on-builtin-display`: padding applies to every output.
pub const DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT: bool = false;

/// The user-facing preferences stored in the settings document.
///
/// Defaults follow the reference document; the mouse drag, built-in padding
/// and icon flags are absent there, so their accessors return false.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Preferences {
    /// Percentage, not a ratio. Fractions are preserved, never rounded.
    pub window_resize_step: f64,
    /// How long the HUD stays on screen, in milliseconds.
    pub hud_duration_ms: u32,
    pub mouse_follows_focus: bool,
    pub focus_follows_mouse: bool,
    pub mouse_swaps_windows: bool,
    pub mouse_resizes_windows: bool,
    pub enables_layout_hud: bool,
    pub enables_layout_hud_on_space_change: bool,
    pub enables_window_count_hud: bool,
    pub debug_layout_info: bool,
    pub restore_layouts_on_launch: bool,
    /// Whether each output has a layout of its own instead of the shared one.
    pub independent_layouts_per_output: bool,
    /// Whether a layout is offered for an output whose shape suits one.
    pub layout_suggestions: bool,
    /// Layout key in use; empty means none. Read it through
    /// `active_layout()` in `tessera-config`, which applies the fallback rule.
    pub active_layout: String,
    pub new_windows_to_main: bool,
    pub follow_space_thrown_windows: bool,
    /// Whether focus goes along with a window moved to another monitor.
    pub follow_monitor_thrown_windows: bool,
    pub return_windows_with_monitor: bool,
    pub disable_padding_on_builtin_display: bool,
    pub hide_menu_bar_icon: bool,
    pub ignore_menu_bar: bool,
    /// `auto` or a locale tag, stored verbatim; read it through
    /// `language()` in `tessera-config`.
    pub language: String,
    /// Daily release checks on this machine require explicit consent.
    pub notify_new_version: bool,
    pub notification_style: NotificationStyle,
    /// The look of the interface; applied at the next start.
    pub ui_style: UiStyle,
    /// Light or dark appearance; applied live.
    pub theme: ThemePreference,
    /// Whether the Preferences accent is the system accent (default) or `accent_color`.
    pub accent_follow: bool,
    /// The user accent as `#rrggbb`; empty means the system accent. Kept while
    /// `accent_follow` is on so turning it off again restores the pick.
    pub accent_color: String,
    /// What to do with a window that does not fit its tiled slot.
    #[serde(with = "overflow_policy::as_key")]
    pub overflow_policy: OverflowPolicy,
    /// Whether the HUD announces the policy when it is applied.
    pub overflow_hud_warning: bool,
    /// Whether layouts are remembered independently per global workspace.
    pub per_workspace_layouts: bool,
    /// Whether tiled windows keep their window-manager decorations.
    pub window_decorations: WindowDecorations,
    /// Whether the embedded MCP server accepts agents.
    pub mcp_enabled: bool,
    /// What an MCP agent may do.
    pub mcp_mode: McpMode,
    /// MCP tool names to expose; empty means all the mode permits.
    pub mcp_allowed_tools: Vec<String>,
    /// Whether restoring a window session starts the applications that are not running.
    pub window_sessions_launch: bool,
    /// When outer screen gaps collapse automatically.
    pub smart_gaps: SmartGapsMode,
    /// Whether selecting the active workspace toggles back to the previous workspace.
    pub workspace_auto_back_and_forth: bool,
    /// The widest share of the area, in percent, a lone `centered` window takes.
    pub centered_max_width_percent: u32,
    /// The narrowest column `adaptive-columns` makes, in millimetres.
    pub adaptive_column_min_width_mm: u32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            window_resize_step: WINDOW_RESIZE_STEP_DEFAULT,
            hud_duration_ms: HUD_DURATION_MS_DEFAULT,
            mouse_follows_focus: false,
            focus_follows_mouse: false,
            mouse_swaps_windows: MOUSE_SWAPS_WINDOWS_DEFAULT,
            mouse_resizes_windows: MOUSE_RESIZES_WINDOWS_DEFAULT,
            enables_layout_hud: true,
            enables_layout_hud_on_space_change: true,
            enables_window_count_hud: false,
            debug_layout_info: false,
            restore_layouts_on_launch: true,
            independent_layouts_per_output: false,
            layout_suggestions: true,
            active_layout: String::new(),
            new_windows_to_main: false,
            follow_space_thrown_windows: tessera_core::Policy::FOLLOW_SPACE_THROWN_WINDOWS_DEFAULT,
            follow_monitor_thrown_windows: false,
            return_windows_with_monitor: true,
            disable_padding_on_builtin_display: DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT,
            hide_menu_bar_icon: false,
            ignore_menu_bar: false,
            language: LANGUAGE_AUTO.to_owned(),
            notify_new_version: false,
            notification_style: NotificationStyle::System,
            ui_style: UiStyle::AUTO,
            theme: ThemePreference::Auto,
            accent_follow: true,
            accent_color: String::new(),
            overflow_policy: OverflowPolicy::MoveToOutput,
            overflow_hud_warning: false,
            per_workspace_layouts: true,
            window_decorations: WindowDecorations::Keep,
            mcp_enabled: false,
            mcp_mode: McpMode::ReadOnly,
            mcp_allowed_tools: Vec::new(),
            window_sessions_launch: true,
            smart_gaps: SmartGapsMode::Off,
            workspace_auto_back_and_forth: false,
            centered_max_width_percent: CENTERED_MAX_WIDTH_PERCENT_DEFAULT,
            adaptive_column_min_width_mm: ADAPTIVE_COLUMN_MIN_WIDTH_MM_DEFAULT,
        }
    }
}

impl Preferences {
    /// Checks the supported ranges without clamping: the resize step is a
    /// percentage in 1..=100 (the reference stepper, not the plan's
    /// illustrative 1..=50), the HUD duration a number of milliseconds.
    pub fn validate(&self) -> Result<(), InvalidPreference> {
        let step_range = WINDOW_RESIZE_STEP_MIN..=WINDOW_RESIZE_STEP_MAX;
        if !self.window_resize_step.is_finite() || !step_range.contains(&self.window_resize_step) {
            return Err(InvalidPreference {
                key: WINDOW_RESIZE_STEP_KEY,
                kind: InvalidPreferenceKind::NotAFinitePercentageInRange {
                    min: WINDOW_RESIZE_STEP_MIN,
                    max: WINDOW_RESIZE_STEP_MAX,
                },
            });
        }
        let hud_range = HUD_DURATION_MS_MIN..=HUD_DURATION_MS_MAX;
        if !hud_range.contains(&self.hud_duration_ms) {
            return Err(InvalidPreference {
                key: HUD_DURATION_KEY,
                kind: InvalidPreferenceKind::NotANumberInRange {
                    min: HUD_DURATION_MS_MIN,
                    max: HUD_DURATION_MS_MAX,
                },
            });
        }
        for (key, value) in [
            (
                CENTERED_MAX_WIDTH_PERCENT_KEY,
                self.centered_max_width_percent,
            ),
            (
                ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY,
                self.adaptive_column_min_width_mm,
            ),
        ] {
            if let Some((min, max)) = crate::limits::unsigned_bounds(key)
                && !(min..=max).contains(&value)
            {
                return Err(InvalidPreference {
                    key,
                    kind: InvalidPreferenceKind::NotANumberInRange { min, max },
                });
            }
        }
        Ok(())
    }

    /// The user accent, when one is in force: follow is off and the stored
    /// colour is a valid `#rrggbb`. `None` means the system accent.
    pub fn accent_override(&self) -> Option<[u8; 3]> {
        if self.accent_follow {
            return None;
        }
        parse_hex_rgb(&self.accent_color)
    }

    /// Step for a core ratio reducer.
    pub fn resize_ratio_step(&self) -> f64 {
        self.window_resize_step / 100.0
    }
}

/// Reads `#rrggbb` (either case); anything else is `None`.
pub fn parse_hex_rgb(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// A preference value outside what the preferences accept.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{key}: {kind}")]
pub struct InvalidPreference {
    /// The preference key, in its stored spelling.
    pub key: &'static str,
    /// Why the value is refused.
    pub kind: InvalidPreferenceKind,
}

/// Why a preference value is refused.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum InvalidPreferenceKind {
    /// The value is not a finite percentage within `min..=max`.
    #[error("expected a finite percentage in {min}..={max}")]
    NotAFinitePercentageInRange { min: f64, max: f64 },
    /// The value is not a whole number within `min..=max`.
    #[error("expected a number in {min}..={max}")]
    NotANumberInRange { min: u32, max: u32 },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::{HUD_DURATION_KEY, HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN};

    fn with_hud_duration(hud_duration_ms: u32) -> Preferences {
        Preferences {
            hud_duration_ms,
            ..Preferences::default()
        }
    }

    #[test]
    fn a_hud_duration_outside_its_range_is_invalid_in_the_typed_preferences() {
        for ms in [HUD_DURATION_MS_MIN - 1, HUD_DURATION_MS_MAX + 1] {
            let error = with_hud_duration(ms).validate().unwrap_err();
            assert_eq!(error.key, HUD_DURATION_KEY, "{ms}");
        }
    }

    #[test]
    fn a_hud_duration_at_either_end_of_its_range_is_valid() {
        for ms in [HUD_DURATION_MS_MIN, HUD_DURATION_MS_MAX] {
            assert_eq!(with_hud_duration(ms).validate(), Ok(()), "{ms}");
        }
    }
}
