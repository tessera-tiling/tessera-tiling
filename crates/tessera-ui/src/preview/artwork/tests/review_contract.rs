// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{sync::mpsc, time::Duration};
use tessera_ui_test_support::assert_eq;

fn preparing() -> (PicturePlayer, u64) {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    (player, ticket)
}

#[test]
fn worker_panic_delivers_a_terminal_result() {
    let queue = PictureQueue::new(1);
    let (tx, rx) = mpsc::channel();
    assert!(queue.submit(
        PictureCancellation::default(),
        || -> () { panic!("worker panic") },
        move |()| {
            tx.send(()).unwrap();
        }
    ));
    assert!(rx.recv_timeout(Duration::from_secs(2)).is_ok());
}

#[test]
fn early_budget_wake_is_not_lost() {
    let (mut player, ticket) = preparing();
    assert!(
        player
            .event(1, PictureEvent::BudgetAvailable)
            .prepare
            .is_none()
    );
    assert_eq!(
        player
            .event(2, PictureEvent::BudgetBlocked { ticket })
            .prepare
            .unwrap()
            .0,
        ticket
    );
}

#[test]
fn cancelling_wait_drops_captured_reservation_outside_lock() {
    let (done_tx, done_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let budget = PictureBudget::new(100);
        let held = budget.reserve(80).unwrap();
        let wait = budget.reserve_or_wait(30, move || drop(held));
        assert!(matches!(wait, PictureBudgetRequest::Waiting(_)));
        drop(wait);
        done_tx.send(()).unwrap();
    });
    assert!(done_rx.recv_timeout(Duration::from_secs(2)).is_ok());
}

#[test]
fn a_panicking_waiter_does_not_strand_later_waiters() {
    let budget = PictureBudget::new(1);
    let held = budget.reserve(1).unwrap();
    let first = budget.reserve_or_wait(1, || panic!("failed wake"));
    let (tx, rx) = mpsc::channel();
    let second = budget.reserve_or_wait(1, move || {
        tx.send(()).unwrap();
    });
    drop(held);
    assert_eq!(rx.try_recv(), Ok(()));
    drop((first, second));
}

#[test]
fn oversized_winui_still_is_unavailable_before_preparing() {
    let mut spec = playback_test_spec();
    spec.pixels = (3500, 3500);
    let mut player = PicturePlayer::default();
    let input = player.event(0, PictureEvent::Input(Box::new(spec)));
    assert!(input.clear);
    let visibility = player.event(
        1,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(visibility.prepare.is_none());
}

#[test]
fn late_preparation_settles_instead_of_showing_obsolete_frame() {
    let (mut player, first) = preparing();
    let initial = player.event(
        0,
        PictureEvent::Prepared {
            ticket: first,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
        },
    );
    assert_eq!(initial.show, Some(Playback::At(0)));
    let (ticket, frame) = player.event(100, PictureEvent::Wake).prepare.unwrap();
    assert_eq!(frame, Playback::At(100));
    let late = player.event(
        1200,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
        },
    );
    assert!(late.show.is_none());
    assert_eq!(late.prepare.unwrap().1, Playback::Still);
    assert!(!late.clear);
}
