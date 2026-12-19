// SPDX-License-Identifier: GPL-3.0-or-later
//! The wake-up state machine and the readiness step: pure, no runtime.

use std::time::{Duration, Instant};
use tessera_app::runtime::daemon::{ReadinessEvent, ReadinessState, readiness_step};
use tessera_app::runtime::wakeup::machine::{
    WakeEffect, WakeEvent, WakeState, next_wake, wake_step,
};
use tessera_core::timing::HEARTBEAT;

#[test]
fn with_nothing_due_the_loop_sleeps_until_the_heartbeat() {
    let started = Instant::now();
    let now = started + Duration::from_millis(5);
    assert_eq!(next_wake(started, now, None), HEARTBEAT);
    assert_eq!(
        next_wake(started, now, Some(now + Duration::from_secs(5))),
        HEARTBEAT,
        "a far deadline still waits for the heartbeat"
    );
}

#[test]
fn a_deadline_the_tick_set_or_that_is_ahead_wakes_the_loop_then() {
    let started = Instant::now();
    let now = started + Duration::from_millis(5);
    assert_eq!(
        next_wake(started, now, Some(started + Duration::from_millis(1))),
        Duration::ZERO,
        "set during the tick: due at once"
    );
    assert_eq!(
        next_wake(started, now, Some(now + Duration::from_millis(30))),
        Duration::from_millis(30)
    );
}

#[test]
fn a_deadline_that_passed_before_the_tick_began_is_ignored() {
    let started = Instant::now() + Duration::from_millis(10);
    let now = started + Duration::from_millis(5);
    assert_eq!(next_wake(started, now, Some(started)), HEARTBEAT);
    assert_eq!(
        next_wake(started, now, Some(started - Duration::from_millis(10))),
        HEARTBEAT
    );
}

#[test]
fn readable_runs_the_tick_only_for_the_current_watch() {
    let mut state = WakeState::default();
    let old = state.next_watch();
    let current = state.next_watch();
    assert_eq!(
        wake_step(
            state,
            WakeEvent::Readable {
                generation: current
            }
        )
        .1,
        WakeEffect::RunTick
    );
    assert_eq!(
        wake_step(state, WakeEvent::Readable { generation: old }).1,
        WakeEffect::EndWatch,
        "a replaced backend's descriptor ends its watch"
    );
}

#[test]
fn watch_failed_falls_back_to_the_poll_and_retires_the_watch() {
    let mut state = WakeState::default();
    let generation = state.next_watch();
    let (state, effect) = wake_step(state, WakeEvent::WatchFailed);
    assert_eq!(effect, WakeEffect::FallBackToPoll);
    assert_eq!(
        wake_step(state, WakeEvent::Readable { generation }).1,
        WakeEffect::EndWatch
    );
}

#[test]
fn a_deadline_runs_the_tick_once_and_a_replaced_timer_does_nothing() {
    let now = Instant::now();
    let mut state = WakeState::default();
    let first = state.arm(now + Duration::from_secs(5)).unwrap();
    let second = state.arm(now + Duration::from_secs(1)).unwrap();
    assert_eq!(
        wake_step(state, WakeEvent::Deadline { generation: first }).1,
        WakeEffect::Ignore
    );
    assert_eq!(
        wake_step(state, WakeEvent::Deadline { generation: second }).1,
        WakeEffect::RunTick
    );
}

#[test]
fn arming_keeps_the_earlier_timer() {
    let now = Instant::now();
    let mut state = WakeState::default();
    assert!(state.arm(now + Duration::from_secs(1)).is_some());
    assert!(
        state.arm(now + Duration::from_secs(2)).is_none(),
        "a later deadline keeps the armed timer"
    );
    assert!(
        state.arm(now + Duration::from_millis(10)).is_some(),
        "an earlier deadline replaces it"
    );
}

#[test]
fn stop_releases_and_silences_every_later_event() {
    let now = Instant::now();
    let mut state = WakeState::default();
    let timer = state.arm(now).unwrap();
    let watch = state.next_watch();
    let (state, effect) = wake_step(state, WakeEvent::Stop);
    assert_eq!(effect, WakeEffect::Release);
    assert!(state.stopped());
    assert_eq!(
        wake_step(state, WakeEvent::Deadline { generation: timer }).1,
        WakeEffect::Ignore
    );
    assert_eq!(
        wake_step(state, WakeEvent::Readable { generation: watch }).1,
        WakeEffect::EndWatch
    );
}

#[test]
fn readiness_notifies_once_and_retries_after_a_failed_send() {
    use ReadinessState::{Declared, Pending};
    assert_eq!(
        readiness_step(Pending, ReadinessEvent::Layout),
        (Pending, true)
    );
    assert_eq!(
        readiness_step(Pending, ReadinessEvent::SendFailed),
        (Pending, false)
    );
    assert_eq!(
        readiness_step(Pending, ReadinessEvent::Sent),
        (Declared, false)
    );
    assert_eq!(
        readiness_step(Declared, ReadinessEvent::Layout),
        (Declared, false)
    );
}
