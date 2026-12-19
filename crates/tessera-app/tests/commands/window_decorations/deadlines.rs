// SPDX-License-Identifier: GPL-3.0-or-later
//! The decoration jobs are timed deadlines of the session, and a tick with
//! nothing due never calls the facet.

use crate::window_decorations::fake::id;
use crate::window_decorations::fixture::{
    HIDE_TILED, KEEP, fixture, fixture_with, hides, set_fullscreen,
};
use std::time::Duration;
use tessera_app::wiring::{Clock, Input};

/// The decoration jobs are timed, and no backend event announces them: the
/// loop must wake at their own deadline, not at the 1 s heartbeat.
/// A failed hide is retried at `retry_at`, and the session reports exactly
/// that instant once nothing else is outstanding.
#[test]
fn a_decoration_retry_is_a_session_deadline() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        decor.fail.lock().unwrap().insert(id(1));
    });
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);
    fx.decor.fail.lock().unwrap().clear();
    // Let every frame order settle, without reaching the retry.
    for _ in 0..3 {
        fx.tick();
    }
    assert!(
        !hides(&fx.decor.take()).contains(&1),
        "precondition: the retry is not due yet"
    );

    let deadline = fx
        .session
        .next_deadline()
        .expect("the failed hide's retry is a deadline");
    let now = fx.clock.now();
    assert!(deadline > now, "the retry is still ahead");
    fx.clock.advance(deadline - now);
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(
        hides(&fx.decor.take()),
        vec![1],
        "the hide is retried at the deadline the session reported"
    );
}

/// A fullscreen window whose restore failed is `Failed` + keep: the policy
/// never asks it again, so it must not keep a deadline in the past.
#[test]
fn a_window_the_policy_leaves_alone_holds_no_deadline_in_the_past() {
    let mut fx = fixture_with(KEEP, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        set_fullscreen(shared, id(1), true);
    });
    fx.tick();
    fx.tick();
    // The failed restore's retry instant is now in the past, and the policy
    // never asks the window again, so the instant stays there.
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    let now = fx.clock.now();
    assert!(
        fx.session
            .next_deadline()
            .is_none_or(|deadline| deadline > now),
        "a stale decoration deadline: {:?}",
        fx.session.next_deadline()
    );
}

#[test]
fn idle_ticks_never_call_the_decorations_facet() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(!fx.decor.take().is_empty());

    for _ in 0..200 {
        fx.clock.advance(Duration::from_millis(250));
        fx.session.handle(Input::Tick).result.unwrap();
    }

    assert!(fx.decor.calls().is_empty(), "{:?}", fx.decor.calls());
}
