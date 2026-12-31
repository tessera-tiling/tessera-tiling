// SPDX-License-Identifier: Elastic-2.0
//! Custom layouts: the engine behind the custom-layout port and the session
//! that drives it.

use std::sync::Arc;

use tessera_app::LayoutWaker;
use tessera_app::wiring::App;
use tessera_pro::custom_layout::{CustomLayoutHost, LayoutEvaluator};

mod custom_layout_status;
mod dispatch;
mod engine;
mod errors;
#[cfg(unix)]
mod extends;
mod offered;
mod per_monitor;
mod relayout;
mod scaffold;
mod script_selection;
mod startup;
mod wakeup;

/// Gives `session` the custom-layout engine answered by `evaluator`; with
/// `waker`, each finished evaluation wakes the loop.
fn install_sidecar(
    session: &mut App,
    evaluator: Arc<dyn LayoutEvaluator>,
    waker: Option<LayoutWaker>,
) {
    session.install_custom_layouts(Box::new(CustomLayoutHost::new(evaluator, waker)));
}
