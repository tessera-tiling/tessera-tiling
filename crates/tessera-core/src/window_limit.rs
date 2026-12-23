// SPDX-License-Identifier: GPL-3.0-or-later
//! Calculation of window limits.
//!
//! When `window_max_count` is set to a non-zero value, windows exceeding the limit
//! are selected for minimization. Main pane windows are protected in paned layouts,
//! and the selection order respects `new_windows_to_main` (whether new windows are
//! inserted at the front or appended to the back).

use std::collections::HashSet;
use std::ops::Range;

use crate::layout::{LayoutId, WindowId};
use crate::model::{OutputId, Session};
use crate::rules::WindowPlacementClass;

/// The `small-window-size` default, also what a non-positive value reads as.
pub const SMALL_WINDOW_SIZE_DEFAULT: u32 = 500;
/// Smallest `small-window-size` threshold in pixels; 0 reads as the default.
pub const SMALL_WINDOW_SIZE_MIN: u32 = 1;
/// Largest accepted `small-window-size` threshold in pixels.
pub const SMALL_WINDOW_SIZE_MAX: u32 = 4096;

/// The `window-max-count` default: `0` means no limit.
pub const WINDOW_MAX_COUNT_DEFAULT: u32 = 0;

/// Computes the index range of windows to minimize within an ordered slice of windows.
///
/// Direct port of the window-limit rule.
///
/// # Semantics:
/// - A `window_max_count` of 0 indicates unlimited (feature disabled), returning `0..0`.
/// - If `window_max_count > window_count`, no windows are minimized (`0..0`).
/// - Non-paned layouts (`paned == false`: Floating, Maximized, Bsp, Grid; see
///   [`LayoutId::is_paned`]):
///   - If `new_windows_to_main` is true (inserted at front), minimize oldest at back: `window_max_count..window_count`.
///   - If `new_windows_to_main` is false (appended at back), minimize oldest at front: `0..(window_count - window_max_count)`.
/// - Paned layouts:
///   - If `window_max_count <= main_pane_count`:
///     Main panes (`0..main_pane_count`) are pinned and never minimized.
///     If `window_count < main_pane_count`, returns `0..0`.
///     Otherwise, all non-main panes are minimized: `main_pane_count..window_count`.
///   - If `window_max_count > main_pane_count`:
///     - If `new_windows_to_main` is true, minimize oldest at back: `window_max_count..window_count`.
///     - If `new_windows_to_main` is false, minimize oldest non-main panes:
///       `main_pane_count..(window_count + main_pane_count - window_max_count)`.
#[must_use]
pub fn window_limit_range(
    window_count: usize,
    window_max_count: usize,
    paned: bool,
    main_pane_count: usize,
    new_windows_to_main: bool,
) -> Range<usize> {
    if window_max_count == 0 || window_max_count > window_count {
        return 0..0;
    }

    if !paned {
        if new_windows_to_main {
            window_max_count..window_count
        } else {
            0..(window_count - window_max_count)
        }
    } else if window_max_count <= main_pane_count {
        if window_count >= main_pane_count {
            main_pane_count..window_count
        } else {
            0..0
        }
    } else if new_windows_to_main {
        window_max_count..window_count
    } else {
        main_pane_count..(window_count + main_pane_count - window_max_count)
    }
}

/// Pure function selecting which `WindowId`s exceed `window_max_count` and should be minimized.
///
/// Preserves input window ordering.
#[must_use]
pub fn windows_to_minimize(
    windows: &[WindowId],
    window_max_count: usize,
    paned: bool,
    main_pane_count: usize,
    new_windows_to_main: bool,
) -> Vec<WindowId> {
    let range = window_limit_range(
        windows.len(),
        window_max_count,
        paned,
        main_pane_count,
        new_windows_to_main,
    );
    windows
        .get(range)
        .map_or_else(Vec::new, <[WindowId]>::to_vec)
}

/// Pure function selecting which `WindowId`s on `output` exceed `window_max_count` and should be minimized.
///
/// Filters windows by the active workspace and output, respecting whether the layout is floating
/// or tiled, and applies the window limit algorithm.
#[must_use]
pub fn windows_to_minimize_for_output(state: &Session, output: OutputId) -> Vec<WindowId> {
    if !state.policy.tiling_enabled || state.policy.window_max_count == 0 {
        return Vec::new();
    }
    if !state.work_areas().contains_key(&output) {
        return Vec::new();
    }

    let slot = state.effective(Some(output));
    let layout = slot.layout();
    let options = slot.options;

    // The floating layout counts every application window on screen; a tiled layout counts
    // only the tiled ones. A window whose state was not read is never counted.
    let candidate_ids: Vec<WindowId> = state
        .area_members(state.workspace, output)
        .into_iter()
        .filter(|id| {
            state.placement_class(*id).is_some_and(|class| {
                use WindowPlacementClass::*;
                if layout == LayoutId::Floating {
                    matches!(class, Tiled | Floating | Fullscreen | Maximized)
                } else {
                    class == Tiled
                }
            })
        })
        .collect();

    windows_to_minimize(
        &candidate_ids,
        state.policy.window_max_count,
        layout.is_paned(),
        options.main_pane_count,
        state.policy.new_windows_to_main,
    )
}

/// The windows the limit ordered iconified, one order per stay over the limit.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LimitIconified(HashSet<WindowId>);

impl LimitIconified {
    /// Forgets the windows that are gone, so the limit may order them anew.
    pub fn retain(&mut self, keep: impl FnMut(&WindowId) -> bool) {
        self.0.retain(keep);
    }
}

/// What the limit asks the executor to do for one step.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct LimitOrders {
    /// Windows to order iconified now.
    pub iconify: Vec<WindowId>,
    /// Windows whose earlier iconify order is dropped: they fit again.
    pub withdraw: Vec<WindowId>,
}

/// One step of the window limit.
///
/// The core asks for an iconify on every re-tile while a window is over the
/// limit, so the order is given once per stay over the limit. Asking again
/// would fight the user: a satisfied order is dropped, and a window the user
/// then restores from the taskbar would be minimized anew. A `placed` window
/// fits under the limit again: its order is withdrawn and the limit may order
/// it anew later.
#[must_use]
pub fn limit_step(
    mut state: LimitIconified,
    placed: &[WindowId],
    excess: &[WindowId],
) -> (LimitIconified, LimitOrders) {
    let mut orders = LimitOrders::default();
    for window in placed {
        if state.0.remove(window) {
            orders.withdraw.push(*window);
        }
    }
    for window in excess {
        if state.0.insert(*window) {
            orders.iconify.push(*window);
        }
    }
    (state, orders)
}
