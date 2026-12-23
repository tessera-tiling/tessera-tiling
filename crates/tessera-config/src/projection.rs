// SPDX-License-Identifier: GPL-3.0-or-later
//! What the configuration projects onto the core: the runtime state, the
//! layout options, the frame margins and the window rules.

use tessera_core::geometry::Insets;
use tessera_core::layout::{
    LayoutId, LayoutOptions, SmartGapsMode, WidthLimits, WindowFrameMargins, WindowMinimumSize,
};
use tessera_core::rules::{WindowRule, WindowRuleSet};

use crate::{AppConfig, ConfigError};

/// What the configuration projects onto the core runtime state.
///
/// A plain value: the configuration crate decides the values, the application
/// applies them to its state. Core validation (resize step, layout cycle)
/// stays with the core setters that apply it.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreSettings {
    pub options: LayoutOptions,
    pub window_frame_margins: WindowFrameMargins,
    pub window_minimum_size: WindowMinimumSize,
    pub tiling_enabled: bool,
    pub window_max_count: usize,
    pub new_windows_to_main: bool,
    pub follow_space_thrown_windows: bool,
    pub follow_monitor_thrown_windows: bool,
    pub return_windows_with_monitor: bool,
    /// The built-in output keeps no screen padding. The backend identifies the
    /// output itself, so only the preference is projected.
    pub disable_padding_on_builtin_display: bool,
    pub focus_follows_mouse: bool,
    /// The HUD flags are runtime policy: the core decides to request a HUD
    /// announcement, and the adapter renders it.
    pub layout_hud: bool,
    pub layout_hud_on_space_change: bool,
    pub window_count_hud: bool,
    /// Resize step as a ratio, decoded once from the percentage preference.
    pub resize_step: f64,
    /// The configured layout cycle; the defaults when the file names none.
    pub layouts: Vec<LayoutId>,
    /// When outer screen gaps collapse automatically.
    pub smart_gaps: SmartGapsMode,
    /// Whether selecting the active workspace toggles back to the previous workspace.
    pub workspace_auto_back_and_forth: bool,
    /// Named layout presets persisted in configuration.
    pub presets: tessera_core::PresetStore,
    /// Width bounds of the `centered` and `adaptive-columns` layouts.
    pub width_limits: WidthLimits,
}

impl AppConfig {
    /// Projects configuration-owned runtime settings into a core settings value.
    /// Unknown extension values are retained by `AppConfig` and do not affect
    /// runtime state unless they are recognized typed preferences.
    pub fn project(&self) -> Result<CoreSettings, ConfigError> {
        let preferences = self.preferences()?;
        Ok(CoreSettings {
            options: self.layout_options(),
            window_frame_margins: self.window_frame_margins(),
            window_minimum_size: WindowMinimumSize {
                width: self.window_minimum_width,
                height: self.window_minimum_height,
            },
            tiling_enabled: self.tiling_enabled,
            window_max_count: self.window_max_count as usize,
            new_windows_to_main: preferences.new_windows_to_main,
            follow_space_thrown_windows: preferences.follow_space_thrown_windows,
            follow_monitor_thrown_windows: preferences.follow_monitor_thrown_windows,
            return_windows_with_monitor: preferences.return_windows_with_monitor,
            disable_padding_on_builtin_display: preferences.disable_padding_on_builtin_display,
            focus_follows_mouse: preferences.focus_follows_mouse,
            layout_hud: preferences.enables_layout_hud,
            layout_hud_on_space_change: preferences.enables_layout_hud_on_space_change,
            window_count_hud: preferences.enables_window_count_hud,
            resize_step: preferences.resize_ratio_step(),
            layouts: if self.layouts.is_empty() {
                AppConfig::default().layouts
            } else {
                self.layouts.clone()
            },
            smart_gaps: preferences.smart_gaps,
            workspace_auto_back_and_forth: preferences.workspace_auto_back_and_forth,
            presets: self.presets(),
            width_limits: WidthLimits {
                centered_max_percent: preferences.centered_max_width_percent,
                adaptive_min_column_mm: preferences.adaptive_column_min_width_mm,
            },
        })
    }

    /// Screen padding as an inset of the tiling area.
    pub fn screen_padding(&self) -> Insets {
        Insets {
            top: self.screen_padding_top,
            right: self.screen_padding_right,
            bottom: self.screen_padding_bottom,
            left: self.screen_padding_left,
        }
    }

    /// Layout knobs for [`tessera_core::layout`].
    ///
    /// The reference has no key for the main pane count or ratio, so those keep the
    /// protocol-neutral defaults; the screen padding becomes the area inset.
    pub fn layout_options(&self) -> LayoutOptions {
        LayoutOptions {
            margins: self.screen_padding(),
            ..LayoutOptions::default()
        }
    }

    /// Per-window frame margins, independent of the screen-padding options.
    pub fn window_frame_margins(&self) -> WindowFrameMargins {
        WindowFrameMargins {
            enabled: self.window_margins,
            smart: self.smart_window_margins,
            size: self.window_margin_size,
        }
    }

    /// Window-rule facets for [`tessera_core::rules::WindowRuleSet`].
    ///
    /// Each `floating` entry becomes one [`WindowRule`] with its bundle identifier
    /// pattern and optional `window_titles` refinement.
    pub fn rule_set(&self) -> WindowRuleSet {
        let floating_rules: Vec<WindowRule> = self.window_rule_groups().concat();

        let mut set = WindowRuleSet {
            floating_rules,
            workspace_rules: self.window_workspaces(),
            floating_is_blacklist: self.floating_is_blacklist,
            float_small_windows: self.float_small_windows,
            small_window_size: self.small_window_size,
            window_minimum_width: self.window_minimum_width,
            window_minimum_height: self.window_minimum_height,
        };
        if self.floating_is_blacklist {
            set.add_app_floating_classes();
        }
        set
    }
}
