// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiling policy: the scope, the arrangement mode and the user-tunable values the
//! reducer reads.

use super::OutputId;
use super::slots::LayoutMemory;
use crate::error::CoreError;
use crate::layout::{LayoutId, ScreenPadding, WindowFrameMargins, WindowMinimumSize};

/// Which outputs the tiling policy is allowed to manage.
///
/// `Output(id)` leaves every other output completely untouched: the adapter
/// receives no frame requests for it, and that is not an error.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TilingScope {
    #[default]
    AllOutputs,
    Output(OutputId),
}

/// How layouts are shared between outputs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArrangementMode {
    /// One layout and one option set for every output. Geometry is still
    /// computed per output work area.
    #[default]
    Shared,
    /// Every output stores its own layout and options in
    /// [`Session::layouts`] under its [`LayoutSlot`].
    IndependentPerOutput,
}

/// Default ratio change for `Command::ShrinkMain` and `Command::ExpandMain`, i.e. 5%.
/// The caller overrides it from `window-resize-step`.
const MAIN_PANE_RATIO_STEP: f64 = 0.05;

/// Inclusive bounds of the resize step, in percent: the one definition the settings read too.
pub const RESIZE_STEP_PERCENT_BOUNDS: (f64, f64) = (1.0, 100.0);

/// Whether `step`, a fraction, lies in [`RESIZE_STEP_PERCENT_BOUNDS`].
pub(crate) fn resize_step_in_bounds(step: f64) -> bool {
    let (low, high) = RESIZE_STEP_PERCENT_BOUNDS;
    (low / 100.0..=high / 100.0).contains(&step)
}

/// Tiling, layout-memory, HUD, and window-placement policy shared across [`Session`] clones.
#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    /// Per-window margins, shared across outputs and distinct from screen padding.
    pub window_frame_margins: WindowFrameMargins,
    /// The configured screen padding and which outputs keep it.
    ///
    /// The `disable-padding-on-builtin-display` preference lives here: the
    /// built-in output drops the padding, every other output keeps it.
    pub screen_padding: ScreenPadding,
    /// Minimum dimensions applied independently to tiled window frames.
    pub window_minimum_size: WindowMinimumSize,
    /// Maximum number of windows to tile on any output (0 = unlimited).
    pub window_max_count: usize,
    /// The layout cycle order, from configuration. Never empty once built
    /// through [`Self::set_configured_layouts`].
    configured_layouts: Vec<LayoutId>,
    /// Fraction, not percentage points. Configure through [`Self::set_resize_step`].
    pub resize_step: f64,
    /// Whether the HUD announces a layout change.
    pub layout_hud: bool,
    /// Whether the HUD announces a layout change after a workspace switch.
    pub layout_hud_on_space_change: bool,
    /// Whether the HUD announces the managed-window count.
    pub window_count_hud: bool,
    /// Whether the user preference ignores menu bars / struts when computing work area.
    pub ignore_menu_bar: bool,
    /// Follow windows thrown to another workspace instead of returning to the source.
    pub follow_space_thrown_windows: bool,
    /// Move focus along with a window moved to another output.
    pub follow_monitor_thrown_windows: bool,
    pub return_windows_with_monitor: bool,
    /// Whether window tiling is currently active globally.
    pub tiling_enabled: bool,
    /// Whether a slot that names a custom layout is arranged by it. Without it the choice
    /// is suspended, and the native layout of the slot is in force.
    pub custom_layouts: bool,
    pub focus_follows_mouse: bool,
    /// Whether newly added windows are placed into the main pane (index 0).
    pub new_windows_to_main: bool,
    pub scope: TilingScope,
    pub arrangement: ArrangementMode,
    /// Whether workspace switches swap per-workspace layouts.
    pub layout_memory: LayoutMemory,
    /// When outer screen gaps collapse automatically.
    pub smart_gaps: crate::layout::SmartGapsMode,
    /// Width bounds of the `centered` and `adaptive-columns` layouts.
    pub width_limits: crate::layout::WidthLimits,
    /// Whether selecting the active workspace toggles back to the previous workspace.
    pub workspace_auto_back_and_forth: bool,
}

impl Policy {
    pub const FOLLOW_SPACE_THROWN_WINDOWS_DEFAULT: bool = true;
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            window_frame_margins: WindowFrameMargins::default(),
            screen_padding: ScreenPadding::default(),
            window_minimum_size: WindowMinimumSize::default(),
            window_max_count: 0,
            configured_layouts: LayoutId::DEFAULT_CYCLE.to_vec(),
            resize_step: MAIN_PANE_RATIO_STEP,
            layout_hud: true,
            layout_hud_on_space_change: true,
            window_count_hud: false,
            ignore_menu_bar: false,
            follow_space_thrown_windows: Self::FOLLOW_SPACE_THROWN_WINDOWS_DEFAULT,
            follow_monitor_thrown_windows: false,
            return_windows_with_monitor: true,
            tiling_enabled: true,
            custom_layouts: true,
            focus_follows_mouse: false,
            new_windows_to_main: false,
            scope: TilingScope::AllOutputs,
            arrangement: ArrangementMode::Shared,
            layout_memory: LayoutMemory::default(),
            smart_gaps: crate::layout::SmartGapsMode::Off,
            width_limits: crate::layout::WidthLimits::DEFAULT,
            workspace_auto_back_and_forth: false,
        }
    }
}

impl Policy {
    /// The layout cycle order; never empty. Replaced through
    /// [`Self::set_configured_layouts`].
    pub fn configured_layouts(&self) -> &[LayoutId] {
        &self.configured_layouts
    }

    /// Replaces the layout cycle order, rejecting an empty list.
    pub fn set_configured_layouts(&mut self, layouts: Vec<LayoutId>) -> Result<(), CoreError> {
        if layouts.is_empty() {
            return Err(CoreError::EmptyConfiguredLayouts);
        }
        self.configured_layouts = layouts;
        Ok(())
    }

    /// Configures the resize increment as a fraction (5% = 0.05).
    pub fn set_resize_step(&mut self, step: f64) -> Result<(), CoreError> {
        if !resize_step_in_bounds(step) {
            return Err(CoreError::InvalidResizeStep);
        }
        self.resize_step = step;
        Ok(())
    }

    /// Whether a workspace switch swaps the selected layouts. Change it with
    /// `Command::SetLayoutMemory`.
    pub fn layout_memory(&self) -> LayoutMemory {
        self.layout_memory
    }
}
