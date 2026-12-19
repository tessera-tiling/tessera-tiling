// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-layout semantics: master/stack partitioning, ratios, split boundaries, stack evenness, layout identity, selection, switching and option handling.
//!
//! One test binary for the whole area; each submodule under `layout/` owns one subject.

#[path = "support/geometry.rs"]
mod geometry;

#[path = "support/rects.rs"]
mod rects;

#[path = "support/seams.rs"]
mod seams;

#[path = "support/commands.rs"]
mod commands_support;

use commands_support::windows;

#[path = "layout/bsp_state.rs"]
mod bsp_state;
#[path = "layout/column.rs"]
mod column;
#[path = "layout/focused_application_first.rs"]
mod focused_application_first;
#[path = "layout/grid.rs"]
mod grid;
#[path = "layout/grid_layout.rs"]
mod grid_layout;
#[path = "layout/ids.rs"]
mod ids;
#[path = "layout/layout_cycle_stress.rs"]
mod layout_cycle_stress;
#[path = "layout/layout_meta.rs"]
mod layout_meta;
#[path = "layout/layout_mutation_pins.rs"]
mod layout_mutation_pins;
#[path = "layout/layout_windows.rs"]
mod layout_windows;
#[path = "layout/master_slot.rs"]
mod master_slot;
#[path = "layout/maximized.rs"]
mod maximized;
#[path = "layout/multi_output_and_overflow_invariants.rs"]
mod multi_output_and_overflow_invariants;
#[path = "layout/placements_disjoint.rs"]
mod placements_disjoint;
#[path = "layout/ratios.rs"]
mod ratios;
#[path = "layout/switch_no_loss.rs"]
mod switch_no_loss;
#[path = "layout/tall.rs"]
mod tall;
#[path = "layout/two_pane.rs"]
mod two_pane;
#[path = "layout/wide.rs"]
mod wide;
#[path = "layout/workspace_memory_and_rotation_invariants.rs"]
mod workspace_memory_and_rotation_invariants;
