// SPDX-License-Identifier: GPL-3.0-or-later
//! A backend with one virtual workspace (macOS Spaces) reports a Space switch as
//! `WorkspaceChanged` of that workspace; `enables-layout-hud-on-space-change` still announces the layout.
#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use tessera_backend::BackendEvent;
use tessera_core::WorkspaceId;

fn feedback_after_space_change(config: &str) -> Vec<String> {
    let mut fx = fixture_without_workspaces(config, Some(snapshot()));
    fx.take_feedback();
    let current = WorkspaceId::new(fx.session.state().workspace.raw());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(current));
    fx.handle(Input::Tick).unwrap();
    fx.take_feedback()
}

#[test]
fn a_space_change_announces_the_layout_when_the_preference_is_on() {
    let feedback = feedback_after_space_change(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: true\n",
    );
    assert_eq!(feedback.len(), 1, "{feedback:?}");
    let name = tessera_ui::layout_label(
        tessera_core::layout::LayoutId::Tall,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    assert!(feedback[0].contains(&name), "{feedback:?}");
}

#[test]
fn a_space_change_is_silent_when_the_preference_is_off() {
    let feedback = feedback_after_space_change(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: false\n",
    );
    assert!(feedback.is_empty(), "{feedback:?}");
}

/// GNOME adds a workspace by itself, also when a card closes: the workspace in use is the same,
/// so no card answers it, or each card would call the next one.
#[test]
fn an_added_workspace_is_no_space_change() {
    let mut fx = fixture_with(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: true\n",
        Some(snapshot()),
    );
    fx.take_feedback();
    let current = WorkspaceId::new(fx.session.state().workspace.raw());
    fx.push_event(BackendEvent::WorkspaceChanged(current));
    fx.handle(Input::Tick).unwrap();
    let feedback = fx.take_feedback();
    assert!(feedback.is_empty(), "{feedback:?}");
}

/// Reports window 1 (the focused one) in or out of native fullscreen in the inventory.
fn report_fullscreen(fx: &Fixture, on: bool) {
    let mut inventory = fx.shared.inventory.lock().unwrap();
    let inventory = inventory.get_or_insert_with(snapshot);
    for window in &mut inventory.windows {
        if window.window == tessera_backend::WindowId::new(1) {
            window.state.fullscreen = tessera_core::observed::Observed::Known(on);
        }
    }
}

/// The macOS green button, in the order AX reports it: the window is resized, the active
/// Space changes before any inventory is read again, and the next inventory reads
/// `AXFullScreen` true. Space changes while it stays fullscreen are silent too; leaving it
/// announces the layout again.
#[test]
fn a_space_change_into_and_over_a_native_fullscreen_window_is_silent() {
    let mut fx = fixture_without_workspaces(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: true\n",
        Some(snapshot()),
    );
    fx.take_feedback();
    let current = WorkspaceId::new(fx.session.state().workspace.raw());
    let space_change = |fx: &mut Fixture| {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WorkspaceChanged(current));
    };

    // Transition: frame changes and the Space change arrive on a tick with no inventory.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: tessera_backend::WindowId::new(1),
            frame: rect(0, 0, 1000, 800),
        });
    space_change(&mut fx);
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    let _ = fx.handle(Input::Tick);
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    report_fullscreen(&fx, true);
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.take_feedback().is_empty(),
        "entering native fullscreen shows no layout HUD"
    );

    // Swiping away from and back to the fullscreen Space keeps it focused and fullscreen.
    space_change(&mut fx);
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.take_feedback().is_empty(),
        "a Space change over a fullscreen window shows no layout HUD"
    );

    report_fullscreen(&fx, false);
    space_change(&mut fx);
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.take_feedback().len(),
        1,
        "leaving fullscreen announces the layout"
    );
}
