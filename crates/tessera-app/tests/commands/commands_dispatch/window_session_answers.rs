// SPDX-License-Identifier: GPL-3.0-or-later
//! What a restore does with each answer of the window system to the frame of a floating window.

use super::window_sessions::{named, outcomes, saved};
use super::*;
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_core::saved_session::{
    RelativeRect, RestoreOutcome, SessionEntry, SlotPlacement, WorkspacePlacement,
};

const FIRST: WindowId = WindowId::new(1);
/// The wait of the conciliator for one request.
const ATTEMPT: Duration = Duration::from_millis(500);
/// How long a late client has after the last request was given up.
const GRACE: Duration = Duration::from_secs(2);

/// A restore whose only entry floats window 1 at another frame. The change to floating is done and
/// its frame is not asked for yet; `answer` prepares what the window system says to it.
fn restoring(answer: impl FnOnce(&Shared)) -> (Fixture, ManualClock) {
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = saved(&fx);
    desk.entries.truncate(1);
    desk.entries[0].slot = SlotPlacement::Floating {
        frame: Some(RelativeRect {
            x: 100,
            y: 200,
            width: 3200,
            height: 4300,
        }),
    };
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    assert!(fx.session.state().window(FIRST).unwrap().is_floating());
    fx.shared.take();
    fx.take_feedback();
    answer(&fx.shared);
    (fx, clock)
}

fn after(
    fx: &mut Fixture,
    clock: &ManualClock,
    time: Duration,
) -> Result<(), tessera_app::AppError> {
    clock.advance(time);
    fx.handle(Input::Tick).map(drop)
}

/// The requests for a frame since the last call, refused ones too.
fn asked(fx: &Fixture) -> Vec<String> {
    let mut log = fx.shared.take();
    log.retain(|entry| entry.starts_with("geometry"));
    log
}

fn failed(reason: tessera_i18n::Message) -> RestoreOutcome {
    RestoreOutcome::Failed {
        error: reason.as_str().to_owned(),
    }
}

fn unconfirmed() -> RestoreOutcome {
    failed(message_ids::OPERATION_CONFIRMATION_TIMEOUT)
}

#[test]
fn a_frame_that_is_applied_is_placed_after_it_is_seen() {
    let (mut fx, clock) = restoring(|_| {});

    after(&mut fx, &clock, ATTEMPT).unwrap();
    assert!(fx.session.restore_in_progress());
    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert_eq!(outcomes(&fx), [RestoreOutcome::Placed]);
    assert_eq!(asked(&fx).len(), 1);
}

#[rstest::rstest]
#[case::rejected(GeometryStatus::Rejected, None)]
#[case::clamped(GeometryStatus::Clamped, Some(900))]
fn a_frame_the_window_does_not_take_is_not_asked_again_and_fails(
    #[case] status: GeometryStatus,
    #[case] min_width: Option<u32>,
) {
    let (mut fx, clock) = restoring(|shared| {
        shared
            .geometry_answers
            .lock()
            .unwrap()
            .insert(FIRST, status);
        if let Some(width) = min_width {
            shared.min_widths.lock().unwrap().insert(FIRST, width);
        }
    });

    after(&mut fx, &clock, ATTEMPT).unwrap();
    after(&mut fx, &clock, ATTEMPT).unwrap();
    after(&mut fx, &clock, GRACE - Duration::from_millis(1)).unwrap();
    assert!(fx.session.restore_in_progress());
    after(&mut fx, &clock, Duration::from_millis(1)).unwrap();

    assert_eq!(outcomes(&fx), [unconfirmed()]);
    assert_eq!(asked(&fx).len(), 1);
}

#[test]
fn a_denied_frame_is_asked_twice_told_and_fails() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.faults.deny_geometry_window.lock().unwrap() = Some(FIRST);
    });

    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }
    assert!(fx.session.restore_in_progress());
    after(&mut fx, &clock, GRACE).unwrap();

    assert_eq!(
        outcomes(&fx),
        [failed(message_ids::OPERATION_REQUEST_FAILED)]
    );
    assert_eq!(asked(&fx), ["geometry-denied:1"; 2]);
    let told = fx.take_feedback();
    let refused = fx
        .session
        .localizer()
        .text(message_ids::OPERATION_REQUEST_FAILED);
    assert_eq!(
        told.iter()
            .filter(|notice| notice.contains(&refused))
            .count(),
        2,
        "{told:?}"
    );
    assert_eq!(
        told.iter()
            .filter(|notice| notice.contains("Could not place"))
            .count(),
        1,
        "{told:?}"
    );
}

#[test]
fn a_backend_that_moves_no_window_fails_the_entry_and_not_the_tick() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.declared.lock().unwrap() =
            Some(FULL_X11_OPERATIONS.without(tessera_backend::BackendOperation::WindowMove));
    });

    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert_eq!(
        outcomes(&fx),
        [RestoreOutcome::Failed {
            error: tessera_i18n::ids::ERROR_APP_COMMAND_UNSUPPORTED
                .as_str()
                .to_owned()
        }]
    );
    assert!(asked(&fx).is_empty());
}

#[test]
fn a_denied_move_to_another_monitor_fails_and_does_not_wait_for_the_end_of_the_restore() {
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = saved(&fx);
    let other = desk.entries.last().unwrap().output.clone();
    desk.entries.truncate(1);
    assert_ne!(desk.entries[0].output, other);
    desk.entries[0].output = other;
    desk.entries[0].slot = SlotPlacement::Floating { frame: None };
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(FIRST);

    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }
    after(&mut fx, &clock, GRACE).unwrap();

    assert_eq!(
        outcomes(&fx),
        [failed(message_ids::OPERATION_REQUEST_FAILED)]
    );
}

#[test]
fn a_window_that_closes_after_the_give_up_leaves_no_deadline_in_the_past() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.faults.deny_geometry_window.lock().unwrap() = Some(FIRST);
    });
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }

    let mut desktop = snapshot();
    desktop.windows.retain(|window| window.window != FIRST);
    *fx.shared.inventory.lock().unwrap() = Some(desktop);
    fx.push_event(BackendEvent::WindowDisappeared(FIRST));
    after(&mut fx, &clock, ATTEMPT).unwrap();
    assert!(fx.session.state().window(FIRST).is_none());
    after(&mut fx, &clock, GRACE).unwrap();

    assert!(fx.session.restore_in_progress());
    assert!(fx.session.next_deadline().unwrap() > tessera_app::wiring::Clock::now(&clock));
}

/// A restore that sends window 1 to the second workspace; `answer` prepares what the window system
/// says to it.
fn moving_to_another_workspace(answer: impl FnOnce(&Shared)) -> (Fixture, ManualClock) {
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = saved(&fx);
    desk.entries.truncate(1);
    desk.entries[0].workspace = Some(WorkspacePlacement {
        index: 1,
        name: String::new(),
    });
    fx.shared.take();
    answer(&fx.shared);
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    (fx, clock)
}

/// The fake window system takes the request and never shows the window on the other workspace.
#[test]
fn a_move_to_another_workspace_that_is_never_seen_fails_after_the_second_request() {
    let (mut fx, clock) = moving_to_another_workspace(|_| {});
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
        assert!(fx.session.restore_in_progress());
    }
    after(&mut fx, &clock, GRACE).unwrap();

    assert_eq!(outcomes(&fx), [unconfirmed()]);
    let mut moves = fx.shared.take();
    moves.retain(|entry| entry.starts_with("workspace:"));
    assert_eq!(moves, ["workspace:1:1"; 2]);
}

const CONNECTION_LOST: &str = "request-failed: operation=window_move detail=mock connection lost";

#[test]
fn a_lost_connection_ends_the_tick_and_the_frame_is_asked_again_when_it_is_back() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.faults.fail_geometry_connection.lock().unwrap() = true;
    });

    let error = after(&mut fx, &clock, ATTEMPT).unwrap_err();
    assert_eq!(error.detail(), Some(CONNECTION_LOST));
    assert!(fx.session.restore_in_progress());

    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = false;
    after(&mut fx, &clock, ATTEMPT).unwrap();
    // No other window waited for a frame, so the error came from the restored one.
    let requests = asked(&fx);
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].starts_with("geometry:1:"), "{requests:?}");
    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert_eq!(outcomes(&fx), [RestoreOutcome::Placed]);
}

#[test]
fn a_connection_that_stays_lost_fails_the_entry() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.faults.fail_geometry_connection.lock().unwrap() = true;
    });

    after(&mut fx, &clock, ATTEMPT).unwrap_err();
    after(&mut fx, &clock, ATTEMPT).unwrap_err();
    after(&mut fx, &clock, ATTEMPT).unwrap();
    assert!(fx.session.restore_in_progress());
    after(&mut fx, &clock, GRACE).unwrap();

    assert_eq!(outcomes(&fx), [unconfirmed()]);
}

#[test]
fn a_late_client_is_placed_when_it_lands_after_its_answer() {
    let (mut fx, clock) = restoring(|shared| {
        let late = ATTEMPT + GRACE / 2;
        shared.apply_delay.lock().unwrap().insert(FIRST, late);
    });

    after(&mut fx, &clock, ATTEMPT).unwrap();
    after(&mut fx, &clock, ATTEMPT).unwrap();
    assert!(fx.session.restore_in_progress());
    fx.push_event(BackendEvent::WindowMetadataChanged(FIRST));
    after(&mut fx, &clock, GRACE / 2).unwrap();

    assert_eq!(outcomes(&fx), [RestoreOutcome::Placed]);
}

#[test]
fn a_canceled_restore_asks_for_no_frame_again() {
    let (mut fx, clock) = restoring(|shared| {
        *shared.faults.deny_geometry_window.lock().unwrap() = Some(FIRST);
    });
    after(&mut fx, &clock, ATTEMPT).unwrap();
    assert_eq!(asked(&fx).len(), 1);

    fx.session.cancel_opening();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = None;
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }

    assert_eq!(outcomes(&fx), [RestoreOutcome::Canceled]);
    assert!(asked(&fx).is_empty());
}

/// The first request of a window that floats already goes out with the start.
#[test]
fn a_restore_that_starts_on_a_lost_connection_runs_and_tells_it() {
    let mut fx = named();
    let clock = fx.manual_clock();
    fx.handle(Input::Command(Command::SetWindowFloating {
        window: FIRST,
        floating: true,
    }))
    .unwrap();
    after(&mut fx, &clock, ATTEMPT).unwrap();
    let mut desk = saved(&fx);
    desk.entries
        .retain(|entry| matches!(entry.slot, SlotPlacement::Floating { .. }));
    assert_eq!(desk.entries.len(), 1);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows[0]
        .frame = Rect::new(40, 50, 300, 200).unwrap();
    fx.push_event(BackendEvent::WindowMetadataChanged(FIRST));
    after(&mut fx, &clock, ATTEMPT).unwrap();
    fx.take_feedback();
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;

    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();

    assert!(fx.session.restore_in_progress());
    let refused = fx
        .session
        .localizer()
        .text(message_ids::OPERATION_REQUEST_FAILED);
    let told = fx.take_feedback();
    assert!(told.iter().any(|text| text.contains(&refused)), "{told:?}");
}

/// Starts to restore window 1 alone on the other monitor, with `change` made to its entry, while
/// `fault` is on or off.
fn moving_to_the_other_monitor(
    fault: impl FnOnce(&Shared),
    change: impl FnOnce(&mut SessionEntry),
) -> (Fixture, ManualClock) {
    let mut fx = named();
    let clock = fx.manual_clock();
    let mut desk = saved(&fx);
    let other = desk.entries.last().unwrap().output.clone();
    desk.entries.truncate(1);
    let entry = &mut desk.entries[0];
    assert_ne!(entry.output, other);
    entry.output = other;
    // The place it gets there, after the window that is on that monitor.
    entry.slot = SlotPlacement::Tiled { order: 1 };
    change(entry);
    fx.shared.take();
    fx.take_feedback();
    fault(&fx.shared);
    fx.session
        .start_restore(desk, std::rc::Rc::new(FakeLauncher::default()), false)
        .unwrap();
    (fx, clock)
}

fn lose_frames(shared: &Shared, lost: bool) {
    *shared.faults.fail_geometry_connection.lock().unwrap() = lost;
}

#[test]
fn a_move_to_another_monitor_on_a_lost_connection_is_told_and_goes_on_when_it_is_back() {
    let (mut fx, clock) = moving_to_the_other_monitor(|shared| lose_frames(shared, true), |_| {});

    assert!(fx.session.restore_in_progress());
    let refused = fx
        .session
        .localizer()
        .text(message_ids::OPERATION_REQUEST_FAILED);
    let told = fx.take_feedback();
    assert!(told.iter().any(|text| text.contains(&refused)), "{told:?}");

    lose_frames(&fx.shared, false);
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }

    assert_eq!(outcomes(&fx), [RestoreOutcome::Placed]);
}

#[rstest::rstest]
#[case::floating(SlotPlacement::Floating { frame: None })]
#[case::order(SlotPlacement::Tiled { order: 0 })]
fn a_lost_connection_after_a_change_of_the_slot_ends_the_tick_and_not_the_entry(
    #[case] slot: SlotPlacement,
) {
    let (mut fx, clock) = moving_to_the_other_monitor(|_| {}, |entry| entry.slot = slot);
    lose_frames(&fx.shared, true);

    let error = after(&mut fx, &clock, ATTEMPT).unwrap_err();
    assert_eq!(error.detail(), Some(CONNECTION_LOST));
    assert!(fx.session.restore_in_progress());

    lose_frames(&fx.shared, false);
    for _ in 0..3 {
        after(&mut fx, &clock, ATTEMPT).unwrap();
    }

    assert_eq!(outcomes(&fx), [RestoreOutcome::Placed]);
}

#[test]
fn a_lost_connection_ends_the_tick_and_the_workspace_is_asked_again_when_it_is_back() {
    let (mut fx, clock) = moving_to_the_other_monitor(
        |_| {},
        |entry| {
            entry.workspace = Some(WorkspacePlacement {
                index: 1,
                name: String::new(),
            });
        },
    );
    *fx.shared.faults.fail_workspace_move.lock().unwrap() = Some(FIRST);

    let error = after(&mut fx, &clock, ATTEMPT).unwrap_err();
    assert!(error.detail().unwrap().contains("mock workspace move"));
    assert!(fx.session.restore_in_progress());

    *fx.shared.faults.fail_workspace_move.lock().unwrap() = None;
    fx.shared.take();
    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert!(fx.session.restore_in_progress());
    assert_eq!(count(&fx.shared.take(), "workspace:1:1"), 1);
}

#[test]
fn a_lost_connection_ends_the_tick_and_the_pin_is_asked_again_when_it_is_back() {
    let (mut fx, clock) = moving_to_the_other_monitor(|_| {}, |entry| entry.state.sticky = true);
    *fx.shared.faults.fail_sticky.lock().unwrap() = true;

    let error = after(&mut fx, &clock, ATTEMPT).unwrap_err();
    assert!(error.detail().unwrap().contains("mock sticky"));
    assert!(fx.session.restore_in_progress());

    *fx.shared.faults.fail_sticky.lock().unwrap() = false;
    fx.shared.take();
    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert_eq!(count(&fx.shared.take(), "sticky:1:true"), 1);
}

#[test]
fn a_connection_that_stays_lost_fails_the_entry_of_a_pinned_window() {
    let (mut fx, clock) = moving_to_the_other_monitor(|_| {}, |entry| entry.state.sticky = true);
    *fx.shared.faults.fail_sticky.lock().unwrap() = true;

    after(&mut fx, &clock, ATTEMPT).unwrap_err();
    after(&mut fx, &clock, ATTEMPT).unwrap_err();

    assert_eq!(
        outcomes(&fx),
        [failed(message_ids::OPERATION_REQUEST_FAILED)]
    );
    after(&mut fx, &clock, ATTEMPT).unwrap();
}

#[test]
fn a_backend_that_pins_no_window_fails_the_entry_and_not_the_tick() {
    let (mut fx, clock) = moving_to_the_other_monitor(|_| {}, |entry| entry.state.sticky = true);
    *fx.shared.declared.lock().unwrap() =
        Some(FULL_X11_OPERATIONS.without(tessera_backend::BackendOperation::WindowSticky));

    after(&mut fx, &clock, ATTEMPT).unwrap();

    assert_eq!(
        outcomes(&fx),
        [RestoreOutcome::Failed {
            error: tessera_i18n::ids::ERROR_APP_COMMAND_UNSUPPORTED
                .as_str()
                .to_owned()
        }]
    );
}
