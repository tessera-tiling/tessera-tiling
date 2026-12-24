// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page moves one window at a time through the core's
//! per-window move: the backend is asked for the workspace, the state follows
//! the observation, and a window or area the core does not know is refused.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_app::wiring::open_windows_model;
use tessera_backend::WindowId;
use tessera_ui::preferences::PreferencesChange;

#[test]
fn a_move_asks_the_backend_for_the_workspace_and_the_state_follows() {
    let mut fx = fixture("");
    apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: WindowId::new(1),
            area: 2,
        },
    )
    .unwrap();

    let log = fx.shared.log.lock().unwrap().clone();
    assert!(
        log.iter().any(|entry| entry == "workspace:1:2"),
        "the backend was asked to move window 1 to workspace 2: {log:?}"
    );
    let moved = fx.session.state().window(WindowId::new(1)).unwrap();
    assert_eq!(
        fx.session.state().effective_membership(moved),
        tessera_core::observed::WindowMembership::One(tessera_core::WorkspaceId::new(2))
    );
}

#[test]
fn a_window_the_core_does_not_know_is_refused() {
    let mut fx = fixture("");
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: WindowId::new(999),
            area: 1,
        },
    );
    assert!(error.is_err());
    assert!(
        !fx.shared
            .log
            .lock()
            .unwrap()
            .iter()
            .any(|entry| entry.starts_with("workspace:999")),
        "no request reaches the backend for an unknown window"
    );
}

#[test]
fn a_window_that_no_workspace_can_take_is_refused_with_its_reason() {
    let mut fx = fixture("");
    fx.shared.spanning.lock().unwrap().insert(SCREEN_A);
    fx.push_event(tessera_backend::BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    fx.shared.take();
    let before = fx.session.state().workspace;
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: WindowId::new(1),
            area: 2,
        },
    )
    .unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_MONITOR_WITHOUT_WORKSPACES
    );
    assert_eq!(fx.session.state().workspace, before);
    let log = fx.shared.take();
    assert!(
        !log.iter()
            .any(|line| line.starts_with("workspace:") || line.starts_with("activate:")),
        "{log:?}"
    );
}

#[test]
fn an_area_past_the_last_one_is_refused() {
    let mut fx = fixture("");
    let error = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToArea {
            window: WindowId::new(1),
            area: 9,
        },
    );
    assert!(error.is_err());
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .membership,
        tessera_core::observed::WindowMembership::One(tessera_core::WorkspaceId::new(0))
    );
}

#[test]
fn the_open_windows_are_unsupported_without_the_inspection_facet() {
    // The common fake holds windows 1 and 2 on workspace 0; the inspection
    // facet is not part of this fixture, so the list is unsupported there.
    let fx = fixture("");
    assert_eq!(
        open_windows_model(&fx.session, false),
        tessera_ui::preferences::OpenWindows::Unsupported
    );
}
