// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the correcting conciliator: it corrects what Tessera ordered, adopts what the user did, and spends a bounded budget.
//!
//! One test binary; each submodule under `conciliation/` owns one concern.

#[path = "support/rects.rs"]
mod rects;

#[path = "support/sim_wm.rs"]
mod sim_wm;

#[path = "support/seams.rs"]
mod seams;

#[path = "conciliation/backoff.rs"]
mod backoff;
#[path = "conciliation/common.rs"]
mod common;
#[path = "conciliation/deadlines.rs"]
mod deadlines;
#[path = "conciliation/exhausted_orders.rs"]
mod exhausted_orders;
#[path = "conciliation/frames.rs"]
mod frames;
#[path = "conciliation/generations.rs"]
mod generations;
#[path = "conciliation/late_answers.rs"]
mod late_answers;
#[path = "conciliation/multi_output.rs"]
mod multi_output;
#[path = "conciliation/order_api.rs"]
mod order_api;
#[path = "conciliation/properties.rs"]
mod properties;
#[path = "conciliation/slow_client.rs"]
mod slow_client;
#[path = "conciliation/space_hold.rs"]
mod space_hold;
#[path = "conciliation/state_orders.rs"]
mod state_orders;

#[path = "conciliation/move_operations.rs"]
mod move_operations;
