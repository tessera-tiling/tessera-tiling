// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows that do not fit: learned minimum floors, overflow policy, natural size and per-output arbitration.
//!
//! One test binary; each submodule under `overflow/` owns one subject.

#[path = "support/geometry.rs"]
mod geometry;

#[path = "support/rects.rs"]
mod rects;

#[path = "support/windows.rs"]
mod windows;

#[path = "overflow/minimum_size_floor_all_layouts.rs"]
mod minimum_size_floor_all_layouts;
#[path = "overflow/natural_size.rs"]
mod natural_size;
#[path = "overflow/output_arbitration.rs"]
mod output_arbitration;
#[path = "overflow/overflow_never_overlaps.rs"]
mod overflow_never_overlaps;
#[path = "overflow/overflow_policy.rs"]
mod overflow_policy;
#[path = "overflow/swap_covers.rs"]
mod swap_covers;
#[path = "overflow/swap_outputs.rs"]
mod swap_outputs;
#[path = "overflow/swap_ranks.rs"]
mod swap_ranks;
#[path = "overflow/tall_stack.rs"]
mod tall_stack;
#[path = "overflow/two_window_tall.rs"]
mod two_window_tall;
