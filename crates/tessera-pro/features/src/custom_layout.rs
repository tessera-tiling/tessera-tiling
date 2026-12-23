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
