// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_app::wiring::preferences_model;
use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_core::conciliation::RetryPolicy;

fn arriving_snapshot() -> Snapshot {
    let mut next = snapshot();
    next.windows.push(window(4, SCREEN_A, rect(0, 0, 300, 300)));
    next
}

/// The windows named by the assignment warnings of the Debug tab.
fn assignment_warning_windows(fx: &Fixture) -> Vec<String> {
    tessera_app::wiring::preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary")
        .workspace_assignment_diagnostics
        .iter()
        .filter_map(|row| {
            row.args
                .iter()
                .find_map(|(name, value)| (*name == "window").then(|| value.clone()))
        })
        .collect()
}

/// Shows the default inventory plus `windows`, all of class `Example`, and
/// reports which of them appeared and which disappeared.
fn show_example_windows(fx: &mut Fixture, windows: &[u64], appeared: &[u64], gone: &[u64]) {
    let mut inventory = snapshot();
    for id in windows {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(*id), example_metadata());
        inventory
            .windows
            .push(window(*id, SCREEN_A, rect(0, 0, 300, 300)));
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut events = fx.shared.events.lock().unwrap();
    events.extend(
        appeared
            .iter()
            .map(|id| BackendEvent::WindowAppeared(WindowId::new(*id))),
    );
    events.extend(
        gone.iter()
            .map(|id| BackendEvent::WindowDisappeared(WindowId::new(*id))),
    );
    drop(events);
    fx.tick();
}

/// The default inventory plus window 4 on workspace 0, large enough to be
/// tiled (smaller windows float by `float-small-windows`).
fn arriving_tileable_snapshot() -> Snapshot {
    let mut next = snapshot();
    next.windows.push(window(4, SCREEN_A, rect(0, 0, 600, 600)));
    next
}

/// Window 4 (`Example`) appears on workspace 0, under a rule that sends it to
/// workspace 2.
fn assigned_window_appears() -> Fixture {
    let fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 2\n");
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            title: "Example title".into(),
            instance: "example".into(),
            ..example_metadata()
        },
    );
    *fx.shared.inventory.lock().unwrap() = Some(arriving_tileable_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx
}

fn workspace_of_four(fx: &Fixture) -> u32 {
    effective_workspace(fx.session.state(), WindowId::new(4))
}

/// The user throws the active window (1) to workspace 2 and stays with it.
fn throw_window_one_to_workspace_two(fx: &mut Fixture) -> Vec<String> {
    fx.handle(tessera_app::wiring::Input::Command(
        tessera_core::Command::ThrowWorkspace(tessera_core::commands::WorkspaceTarget::Index(2)),
    ))
    .map(drop)
    .unwrap();
    fx.shared.take()
}

fn workspace_of_one(fx: &Fixture) -> u32 {
    effective_workspace(fx.session.state(), WindowId::new(1))
}

/// How many HUD messages waiting now announce that window 1 was not placed.
fn not_placed_one(fx: &mut Fixture) -> usize {
    let app = tessera_ui::preferences::window_code(WindowId::new(1));
    let text = tessera_ui::hud_text(
        tessera_ui::HudMessage::WindowNotPlaced { app: &app },
        fx.session.localizer(),
    );
    fx.take_feedback()
        .iter()
        .filter(|message| **message == text)
        .count()
}

fn example_metadata() -> tessera_backend::facets::WindowMetadata {
    app_metadata("x", "Example", "x")
}

#[path = "workspace_assignment/rules.rs"]
mod rules;
#[path = "workspace_assignment/settlement.rs"]
mod settlement;
#[path = "workspace_assignment/user_throws.rs"]
mod user_throws;
