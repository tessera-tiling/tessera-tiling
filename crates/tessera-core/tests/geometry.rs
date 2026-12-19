// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry primitives, coordinate spaces, output scale and window frame margins.
//!
//! One test binary; each submodule under `geometry/` owns one subject.

#[path = "support/rects.rs"]
mod rects;

#[path = "support/commands.rs"]
mod commands_support;

use commands_support::windows;

#[path = "support/seams.rs"]
mod seams;

#[path = "geometry/coordinate_space_contract.rs"]
mod coordinate_space_contract;
#[path = "geometry/hud_origin.rs"]
mod hud_origin;
#[path = "geometry/primitives.rs"]
mod primitives;
#[path = "geometry/scale_consumer.rs"]
mod scale_consumer;
#[path = "geometry/window_frame_margins_geometry.rs"]
mod window_frame_margins_geometry;
#[path = "geometry/window_frame_margins_state.rs"]
mod window_frame_margins_state;
