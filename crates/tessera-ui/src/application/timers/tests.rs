// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ICED_FRAME, WakeRegistration, WakeSchedule};
use std::cell::Cell;
use std::rc::Rc;

use std::time::{Duration, Instant};

#[test]
fn idle_wait_arms_only_due_work_and_preserves_posted_wakes() {
    let mut schedule = WakeSchedule::default();
    let now = Instant::now();
    let (near, far) = (now + Duration::from_secs(1), now + Duration::from_secs(8));
    assert_eq!(schedule.arm(now, false, []), None, "nothing is due");

    let armed = schedule.arm(now, false, [far, near]).expect("work is due");
    assert_eq!(armed.at, near);
    assert_eq!(
        schedule.arm(now, false, [near]),
        Some(armed),
        "the timer stands while no turn ran"
    );
    let earlier = now + Duration::from_millis(1);
    let rearmed = schedule.arm(now, false, [near, earlier]);
    assert_eq!(rearmed.map(|timer| timer.at), Some(earlier));
    assert_eq!(schedule.arm(now, false, []), None, "the work was cancelled");

    schedule.ran();
    assert_ne!(
        schedule.arm(now, false, [near]),
        Some(armed),
        "a spent timer is armed anew, also for the same instant"
    );
}

#[test]
fn frames_are_armed_only_while_something_moves() {
    let mut schedule = WakeSchedule::default();
    let now = Instant::now();
    let input = now + ICED_FRAME / 2;
    let at = |timer: Option<super::ArmedTimer>| timer.map(|timer| timer.at);
    assert_eq!(at(schedule.arm(now, true, [])), Some(now + ICED_FRAME));
    assert_eq!(
        at(schedule.arm(input, true, [])),
        Some(now + ICED_FRAME),
        "input does not put the frame off"
    );
    schedule.ran();
    assert_eq!(at(schedule.arm(input, true, [])), Some(input + ICED_FRAME));
    schedule.ran();
    assert_eq!(schedule.arm(input, false, []), None, "it stands still");
}

#[test]
fn activation_refresh_and_clipboard_use_their_existing_deadlines() {
    use super::{CLIPBOARD_SETTLE, FOLLOW_REFRESH, ICED_ACTIVATION};
    let now = Cell::new(Duration::ZERO);
    let ready = |deadline| now.get() >= deadline;
    for (elapsed, expected) in [
        (0, [false, false, false, false]),
        (1, [true, false, false, false]),
        (30, [true, true, false, false]),
        (150, [true, true, true, false]),
        (1000, [true, true, true, true]),
    ] {
        now.set(Duration::from_millis(elapsed));
        assert_eq!(
            [
                ICED_ACTIVATION,
                ICED_FRAME,
                CLIPBOARD_SETTLE,
                FOLLOW_REFRESH
            ]
            .map(ready),
            expected
        );
    }
}

#[test]
fn the_mailbox_cancels_waits_after_a_reply_and_ignores_a_late_reply() {
    use super::{SHELL_OPEN_WAIT, SHELL_READY_WAIT};
    for (wait, expected_poll) in [(SHELL_OPEN_WAIT, 100), (SHELL_READY_WAIT, 50)] {
        for available_at in [250, 10_000] {
            let now = Cell::new(0);
            let mut probes = Vec::new();
            let mut sleeps = Vec::new();
            let ready = wait.until(
                || {
                    probes.push(now.get());
                    (now.get() >= available_at).then_some(now.get())
                },
                |delay| {
                    assert_eq!(delay, Duration::from_millis(expected_poll));
                    sleeps.push(now.get());
                    now.set(now.get() + expected_poll);
                },
            );
            if available_at == 250 {
                let accepted = 250_u64.div_ceil(expected_poll) * expected_poll;
                assert_eq!(ready, Some(accepted));
                assert_eq!(probes.split_last(), Some((&accepted, sleeps.as_slice())));
            } else {
                assert_eq!(ready, None);
                assert_eq!(now.get(), 10_000);
                assert_eq!(probes, sleeps);
            }
        }
    }
}

#[test]
fn wake_trigger_only_queues_and_unregistering_discards_pending_work() {
    let (send, receive) = std::sync::mpsc::channel();
    let active = Rc::new(Cell::new(true));
    let cancelled = Rc::clone(&active);
    let (registration, trigger) = WakeRegistration::new(
        move || {
            let _ = send.send(());
        },
        move || cancelled.set(false),
    );
    let calls = Rc::new(Cell::new(0));
    let seen = Rc::clone(&calls);
    let ui_thread = std::thread::current().id();
    let callback = move || {
        assert_eq!(std::thread::current().id(), ui_thread);
        seen.set(seen.get() + 1);
    };
    std::thread::spawn({
        let trigger = trigger.clone();
        move || trigger.trigger()
    })
    .join()
    .unwrap();
    assert_eq!(calls.get(), 0, "posting never calls inline");
    receive.try_recv().unwrap();
    if active.get() {
        callback();
    }
    assert_eq!(calls.get(), 1);
    trigger.trigger();
    drop(registration);
    receive.try_recv().unwrap();
    if active.get() {
        callback();
    }
    trigger.trigger();
    assert!(receive.try_recv().is_err());
    assert_eq!(calls.get(), 1);
}
