// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout family behaviour: margins and size constraints, main/secondary pane splits, column layouts, floating/BSP/maximized and cross-layout guarantees.
//!
//! One test binary; each submodule under `layouts/` owns one concern.

#[path = "support/geometry.rs"]
mod geometry;

#[path = "support/rects.rs"]
mod rects;

#[path = "layouts/adaptive_columns.rs"]
mod adaptive_columns;
#[path = "layouts/ceilings.rs"]
mod ceilings;
#[path = "layouts/centered.rs"]
mod centered;
#[path = "layouts/columns.rs"]
mod columns;
#[path = "layouts/common.rs"]
mod common;
#[path = "layouts/constraints.rs"]
mod constraints;
#[path = "layouts/every_layout.rs"]
mod every_layout;
#[path = "layouts/floating_bsp_maximized.rs"]
mod floating_bsp_maximized;
#[path = "layouts/main_pane_splits.rs"]
mod main_pane_splits;
#[path = "layouts/size_limit_audit.rs"]
mod size_limit_audit;
#[path = "layouts/suggest.rs"]
mod suggest;

#[test]
fn set_resize_step_accepts_steps_up_to_the_whole_area() {
    let mut state = tessera_core::model::Session::default();
    for step in [0.0, -0.1, 1.01, 1.2] {
        assert_eq!(
            state.set_resize_step(step),
            Err(tessera_core::CoreError::InvalidResizeStep),
            "step {step}"
        );
    }
    for step in [0.01, 0.05, 1.0] {
        assert!(state.set_resize_step(step).is_ok(), "step {step}");
    }
}
