// SPDX-License-Identifier: GPL-3.0-or-later
//! Pointer-drag resizes: BSP split position, line weights and the main-pane ratio recommendation.
//!
//! One test binary; each submodule under `resize/` owns one subject.

#[path = "support/rects.rs"]
mod rects;

#[path = "support/windows.rs"]
mod windows;

#[path = "resize/bsp_resize.rs"]
mod bsp_resize;
#[path = "resize/layout_weights.rs"]
mod layout_weights;
#[path = "resize/resize_ratio_recommendation.rs"]
mod resize_ratio_recommendation;
#[path = "resize/size_limits.rs"]
mod size_limits;
