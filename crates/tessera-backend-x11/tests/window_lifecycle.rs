// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Debounced Map/Unmap/Destroy lifecycle.

use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_backend_x11::client::controller::{
    LifecycleState, LifecycleTransition, WindowLifecycle,
};
use tessera_core::ops::LIFECYCLE_DEBOUNCE;

fn ms(base: Instant, millis: u64) -> Instant {
    base + Duration::from_millis(millis)
}

#[test]
fn map_settles_only_after_the_debounce_interval() {
    let t0 = Instant::now();
    let w = WindowId::new(10);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);

    lifecycle.on_map(w, t0);
    assert!(lifecycle.has_pending());
    assert!(lifecycle.poll(ms(t0, 29)).is_empty());
    assert_eq!(lifecycle.state(w), Some(LifecycleState::Unmapped));

    assert_eq!(
        lifecycle.poll(ms(t0, 30)),
        vec![LifecycleTransition::Mapped(w)]
    );
    assert_eq!(lifecycle.state(w), Some(LifecycleState::Mapped));
    assert!(!lifecycle.has_pending());
    assert!(lifecycle.poll(ms(t0, 500)).is_empty(), "reported only once");
}

#[test]
fn unmap_then_quick_remap_is_a_flap_and_reports_nothing() {
    let t0 = Instant::now();
    let w = WindowId::new(11);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    lifecycle.on_map(w, t0);
    lifecycle.poll(ms(t0, 40));

    lifecycle.on_unmap(w, ms(t0, 100));
    lifecycle.on_map(w, ms(t0, 110));
    assert!(!lifecycle.has_pending());
    assert!(lifecycle.poll(ms(t0, 300)).is_empty());
    assert_eq!(lifecycle.state(w), Some(LifecycleState::Mapped));
}

#[test]
fn stable_unmap_is_reported_as_unmapped_not_destroyed() {
    let t0 = Instant::now();
    let w = WindowId::new(12);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    lifecycle.on_map(w, t0);
    lifecycle.poll(ms(t0, 40));

    lifecycle.on_unmap(w, ms(t0, 100));
    assert_eq!(
        lifecycle.poll(ms(t0, 130)),
        vec![LifecycleTransition::Unmapped(w)]
    );
    assert_eq!(lifecycle.state(w), Some(LifecycleState::Unmapped));
}

#[test]
fn map_cancelled_by_an_immediate_unmap_never_appears() {
    let t0 = Instant::now();
    let w = WindowId::new(13);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    lifecycle.on_map(w, t0);
    lifecycle.on_unmap(w, ms(t0, 5));
    assert!(lifecycle.poll(ms(t0, 200)).is_empty());
}

#[test]
fn repeated_identical_events_do_not_restart_the_debounce_clock() {
    let t0 = Instant::now();
    let w = WindowId::new(14);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    lifecycle.on_map(w, t0);
    lifecycle.on_map(w, ms(t0, 25));
    assert_eq!(
        lifecycle.poll(ms(t0, 30)),
        vec![LifecycleTransition::Mapped(w)]
    );
}

#[test]
fn destroy_is_immediate_and_clears_pending_state() {
    let t0 = Instant::now();
    let w = WindowId::new(15);
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    assert_eq!(lifecycle.on_destroy(w), None, "unknown windows are ignored");

    lifecycle.on_map(w, t0);
    assert_eq!(
        lifecycle.on_destroy(w),
        Some(LifecycleTransition::Destroyed(w))
    );
    assert!(!lifecycle.has_pending());
    assert!(lifecycle.poll(ms(t0, 500)).is_empty());
    assert_eq!(lifecycle.state(w), None);
}

#[test]
fn settled_transitions_are_ordered_by_window_id() {
    let t0 = Instant::now();
    let mut lifecycle = WindowLifecycle::new(LIFECYCLE_DEBOUNCE);
    for raw in [30, 10, 20] {
        lifecycle.on_map(WindowId::new(raw), t0);
    }
    assert_eq!(
        lifecycle.poll(ms(t0, 50)),
        vec![
            LifecycleTransition::Mapped(WindowId::new(10)),
            LifecycleTransition::Mapped(WindowId::new(20)),
            LifecycleTransition::Mapped(WindowId::new(30)),
        ]
    );
}

#[test]
fn zero_debounce_settles_on_the_next_poll() {
    let t0 = Instant::now();
    let w = WindowId::new(16);
    let mut lifecycle = WindowLifecycle::new(Duration::ZERO);
    lifecycle.on_map(w, t0);
    assert_eq!(lifecycle.poll(t0), vec![LifecycleTransition::Mapped(w)]);
}
