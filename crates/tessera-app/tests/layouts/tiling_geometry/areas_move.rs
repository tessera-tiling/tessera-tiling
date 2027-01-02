// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page moves one window at a time through the core's
//! per-window move: the backend is asked for the workspace, the state follows
//! the observation, and a window or area the core does not know is refused.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_app::wiring::open_windows_model;
use tessera_backend::WindowId;
use tessera_core::commands::Command;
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

fn move_to_area(window: u64, area: u32) -> PreferencesChange {
    PreferencesChange::MoveWindowToArea {
        window: WindowId::new(window),
        area,
    }
}

/// Refuses the move of `window` to `area`. Gives what the desktop is asked for by the move and by
/// the ticks after it.
fn refused_move(fx: &mut Fixture, window: u64, area: u32) -> Vec<String> {
    let clock = fx.manual_clock();
    fx.shared.take();
    *fx.shared.faults.fail_workspace_move.lock().unwrap() = Some(WindowId::new(window));
    apply_change(&mut fx.session, move_to_area(window, area)).unwrap_err();
    let mut log = fx.shared.take();
    for _ in 0..3 {
        log.extend(fx.tick());
        clock.advance(std::time::Duration::from_secs(1));
    }
    log
}

#[rstest::rstest]
fn a_refused_move_changes_neither_the_area_nor_the_tiles(
    #[values(true, false)] follow: bool,
    #[values("tall", "bsp")] layout: &str,
) {
    let mut fx = fixture(&format!(
        "layouts: [{layout}]\nfollow-space-thrown-windows: {follow}\n"
    ));
    fx.tick();
    let log = refused_move(&mut fx, 1, 1);
    assert_eq!(log, ["workspace:1:1"], "only the move itself was asked for");
    let state = fx.session.state();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    let area = state.window(WindowId::new(1)).unwrap().output();
    assert_eq!(state.tiled_window_ids(area), [1, 2].map(WindowId::new));
}

/// The page undoes a move with a move back.
#[rstest::rstest]
fn a_refused_undo_leaves_the_user_on_the_area(#[values(true, false)] follow: bool) {
    // The first move follows, so it leaves no older timed return pending during the undo.
    let mut fx = fixture("follow-space-thrown-windows: true\n");
    apply_change(&mut fx.session, move_to_area(1, 1)).unwrap();
    let mut desktop = snapshot();
    desktop.workspace = tessera_core::WorkspaceId::new(1);
    desktop.windows[0].membership = desktop.workspace.into();
    *fx.shared.inventory.lock().unwrap() = Some(desktop);
    *fx.shared.active_workspace.lock().unwrap() = tessera_core::WorkspaceId::new(1);
    fx.tick();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetFollowSpaceThrownWindows(follow),
    )
    .unwrap();
    let log = refused_move(&mut fx, 1, 0);
    assert!(
        !log.iter().any(|line| line == "activate:0"),
        "the window stays, and so does the user: {log:?}"
    );
}

#[test]
fn a_window_moved_after_a_refused_one_arrives_and_the_refused_one_takes_its_room() {
    let mut fx = fixture("follow-space-thrown-windows: true\n");
    fx.shared.take();
    *fx.shared.faults.fail_workspace_move.lock().unwrap() = Some(WindowId::new(1));
    apply_change(&mut fx.session, move_to_area(1, 1)).unwrap_err();
    apply_change(&mut fx.session, move_to_area(2, 1)).unwrap();

    let log = fx.shared.take();
    let count = |line: &str| log.iter().filter(|entry| *entry == line).count();
    assert_eq!(count("workspace:2:1"), 1, "{log:?}");
    assert_eq!(
        count("activate:1"),
        1,
        "only the second move switches: {log:?}"
    );
    assert_eq!(count("geometry:1:0,0,1000x800"), 1, "{log:?}");
    assert!(
        !log.iter().any(|line| line.starts_with("geometry:2:")),
        "window 2 never gets the frame it would have alone: {log:?}"
    );
}

/// A window on every workspace has no workspace of its own that could change.
#[rstest::rstest]
fn a_refused_move_of_a_sticky_window_leaves_the_user_on_the_area(
    #[values(true, false)] follow: bool,
) {
    let mut fx = fixture(&format!("follow-space-thrown-windows: {follow}\n"));
    let mut desktop = snapshot();
    desktop.windows[0].state.sticky = tessera_core::observed::Observed::Known(true);
    desktop.windows[0].membership = tessera_core::observed::WindowMembership::All;
    *fx.shared.inventory.lock().unwrap() = Some(desktop);
    fx.tick();

    let log = refused_move(&mut fx, 1, 1);
    assert_eq!(log, ["workspace:1:1"], "only the move itself was asked for");
}

/// The scratchpad window waits minimized on another workspace, and the key brings it here.
#[rstest::rstest]
fn a_scratchpad_window_that_cannot_come_stays_hidden_and_the_next_key_tries_again(
    #[values(true, false)] minimized: bool,
) {
    let mut fx = fixture("");
    let clock = fx.manual_clock();
    let toggle = |fx: &mut Fixture| {
        fx.handle(Input::Command(Command::ToggleScratchpad))
            .map(drop)
    };
    fx.handle(Input::Command(Command::AssignScratchpad))
        .map(drop)
        .unwrap();
    toggle(&mut fx).unwrap();
    let mut desktop = snapshot();
    desktop.windows[0].state.iconic = tessera_core::observed::Observed::Known(minimized);
    desktop.windows[0].membership = tessera_core::WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(desktop);
    fx.tick();
    fx.shared.take();

    *fx.shared.faults.fail_workspace_move.lock().unwrap() = Some(WindowId::new(1));
    toggle(&mut fx).unwrap_err();
    let mut log = fx.shared.take();
    for _ in 0..3 {
        log.extend(fx.tick());
        clock.advance(std::time::Duration::from_secs(1));
    }
    let of_one = |log: Vec<String>| -> Vec<String> {
        log.into_iter()
            .filter(|line| line.split(':').nth(1) == Some("1"))
            .collect()
    };
    let expected = if minimized {
        vec!["workspace:1:0"]
    } else {
        vec!["workspace:1:0", "minimize:1"]
    };
    assert_eq!(of_one(log), expected);

    *fx.shared.faults.fail_workspace_move.lock().unwrap() = None;
    toggle(&mut fx).unwrap();
    let log = of_one(fx.shared.take());
    assert!(log.iter().any(|line| line == "workspace:1:0"), "{log:?}");
    assert!(log.iter().any(|line| line == "focus:1"), "{log:?}");
}

#[rstest::rstest]
fn a_refused_monitor_move_neither_focuses_the_window_nor_sends_its_frames(
    #[values(true, false)] follow: bool,
) {
    let mut fx = fixture(&format!("follow-monitor-thrown-windows: {follow}\n"));
    let output = output_id(&fx.session, "B");
    fx.shared.take();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(2));
    let _ = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToMonitor {
            window: WindowId::new(2),
            output: output.raw(),
        },
    );
    let log = fx.shared.take();
    assert!(!log.iter().any(|line| line == "focus:2"), "{log:?}");
    assert!(
        !log.iter()
            .any(|line| line.starts_with("geometry:1:") || line.starts_with("geometry:3:")),
        "the other windows keep their tiles after the refused move: {log:?}"
    );
    let state = fx.session.state();
    let window = state.window(WindowId::new(2)).unwrap();
    assert_eq!(window.output(), window.observed.output);
    assert_ne!(
        state
            .intent
            .active_window
            .as_ref()
            .map(|intent| intent.value),
        Some(Some(WindowId::new(2)))
    );
}

#[rstest::rstest]
fn a_monitor_move_makes_room_only_if_the_window_can_arrive(#[values(true, false)] refused: bool) {
    let mut desktop = snapshot();
    desktop.windows[2].frame = rect(1000, 0, 500, 800);
    desktop.windows[2].client = desktop.windows[2].frame;
    desktop
        .windows
        .push(window(4, SCREEN_B, rect(1500, 0, 500, 800)));
    let mut fx = fixture_with("layouts: [grid]\nwindow-max-count: 2\n", Some(desktop));
    let output = output_id(&fx.session, "B");
    let clock = fx.manual_clock();
    fx.tick();
    fx.shared.take();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = refused.then_some(WindowId::new(1));
    let moved = apply_change(
        &mut fx.session,
        PreferencesChange::MoveWindowToMonitor {
            window: WindowId::new(1),
            output: output.raw(),
        },
    );
    assert_eq!(moved.is_err(), refused);
    let mut log = fx.shared.take();
    for _ in 0..3 {
        clock.advance(std::time::Duration::from_secs(1));
        log.extend(fx.tick());
    }
    assert_eq!(
        log.iter().any(|line| line.starts_with("minimize:")),
        !refused,
        "only an arriving window needs more room: {log:?}"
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
