// SPDX-License-Identifier: Elastic-2.0
//! Custom-layout evaluation boundary: script discovery, the inputs the worker
//! is asked about, and the failure model of one evaluation.
//!
//! Everything here is free of GTK, X11 and process-global state so the
//! pipeline (inputs → evaluation → frame placement) is testable headlessly.
//! The stateful session in `wiring` only adds the backend calls around these
//! pure steps.

use std::time::Duration;

mod evaluation;
mod evaluator;
mod failure;
mod host;
mod inputs;
mod script;

pub use evaluation::*;
pub use evaluator::*;
pub use failure::*;
pub use host::CustomLayoutHost;
pub use inputs::*;
pub use script::*;

/// Wall-clock budget for one custom-layout evaluation.
///
/// The evaluation is triggered by an explicit user command, so the bound keeps
/// the UI responsive even when the sidecar misbehaves; a miss is reported, never
/// replaced by a native layout.
pub const CUSTOM_LAYOUT_DEADLINE: Duration = Duration::from_millis(250);
/// Wall-clock budget for the background Layouts-page check of one script.
///
/// Wider than [`CUSTOM_LAYOUT_DEADLINE`] because it runs in an isolated worker
/// without placing windows, so a terminating script passes even on a loaded
/// machine while a non-terminating script still hits the deadline.
pub const CUSTOM_LAYOUT_CHECK_DEADLINE: Duration = Duration::from_secs(2);
