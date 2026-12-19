// SPDX-License-Identifier: GPL-3.0-or-later
use common::*;
use tessera_app_test_support::harness as common;

use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, WindowId};

fn refusal() -> BackendEvent {
    BackendEvent::GeometryReconciled(GeometryOutcome::new(
        WindowId::new(1),
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
        GeometryStatus::Clamped,
    ))
}

/// Five windows on output A under `window-max-count: 3`: the window limit
/// iconifies windows 2 and 3 (the main pane stays, `new-windows-to-main` is
/// off).
fn five_windows_over_a_limit_of_three() -> Fixture {
    let mut inventory = snapshot();
    inventory.windows = (1..=5)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    fixture_with("layouts:\n  - tall\nwindow-max-count: 3\n", Some(inventory))
}

/// Runs a command that re-tiles through the core, which re-applies the
/// window limit.
fn retile_by_command(fx: &mut Fixture) -> Vec<String> {
    fx.handle(tessera_app::wiring::Input::Command(
        tessera_core::Command::SelectLayout(tessera_core::layout::LayoutId::Tall),
    ))
    .map(drop)
    .unwrap();
    fx.shared.take()
}

mod iconify;
mod window_limit;
