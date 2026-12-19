// SPDX-License-Identifier: GPL-3.0-or-later
//! The settle time: a hide xfwm4 has not applied yet is restored only once it
//! has, and a frame that has not come back is asked for again.

use crate::window_decorations::common::apply_change;
use crate::window_decorations::fake::{EXTENTS, id};
use crate::window_decorations::fixture::{HIDE_TILED, fixture, fixture_with, hides, restores};
use std::time::Duration;
use tessera_app::wiring::{Clock, Input};
use tessera_backend::FrameExtents;
use tessera_core::timing::HIDE_SETTLE;
use tessera_settings::WindowDecorations;
use tessera_ui::PreferencesChange;

/// A window manager that applies a hide this long after it is sent.
const SLOW: Duration = Duration::from_secs(10);

#[test]
fn an_unconfirmed_hide_is_restored_only_after_the_settle_time() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| *decor.lazy.lock().unwrap() = SLOW);
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);
    assert_eq!(
        fx.window(id(1)).extents,
        Some(EXTENTS),
        "xfwm4 has not applied the hide yet"
    );

    // The user turns the preference off at once: a restore that reaches
    // xfwm4 before the hide would read the old extents and drop the frame.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
    )
    .unwrap();
    for _ in 0..4 {
        fx.clock.advance(Duration::from_millis(100));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    let calls = fx.decor.take();
    assert!(
        restores(&calls).iter().all(|window| *window == 3),
        "no restore before the hide settled: {calls:?}"
    );

    // Past the settle time, the hide is taken as done and restored in one
    // batch, whether or not the frame ever showed bare.
    fx.clock.advance(Duration::from_millis(200));
    fx.session.handle(Input::Tick).result.unwrap();
    let calls = fx.decor.take();
    assert_eq!(restores(&calls), vec![1, 2], "{calls:?}");
}

#[test]
fn a_confirmed_hide_is_restored_without_waiting_for_the_settle_time() {
    // The hide shows after 30 ms: the next inventory confirms it.
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        *decor.lazy.lock().unwrap() = Duration::from_millis(30);
    });
    fx.tick();
    fx.tick();
    fx.tick();
    assert_eq!(fx.window(id(1)).extents, Some(FrameExtents::default()));
    fx.decor.take();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
    )
    .unwrap();

    let calls = fx.decor.take();
    assert_eq!(calls, vec!["restore:1,2".to_owned()], "{calls:?}");
}

/// The adapter never waits for the frame: a restore that finds none yet
/// answers `Partial` at once, and the policy asks again on the first tick
/// that reads the frame back, which finishes it.
#[test]
fn a_restore_that_finds_no_frame_yet_is_asked_again_on_the_tick_that_reads_it() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        *decor.frame_lag.lock().unwrap() = Duration::from_millis(30);
    });
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    fx.decor.take();

    let before = fx.clock.now();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
    )
    .unwrap();
    assert_eq!(
        fx.decor.take(),
        vec!["restore:1,2".to_owned()],
        "one call, no wait inside it"
    );
    assert_eq!(fx.clock.now(), before, "the restore paused nobody");
    assert!(
        fx.decor.is_hidden(id(1)),
        "the frame is not back: the memento stays"
    );

    // The frame shows 30 ms after the request; the tick that reads it asks
    // again, and not before.
    let mut asked = Vec::new();
    for _ in 0..4 {
        fx.tick();
        asked.extend(restores(&fx.decor.take()));
        if !asked.is_empty() {
            break;
        }
    }
    assert_eq!(asked, vec![1, 2]);
    assert!(!fx.decor.is_hidden(id(1)) && !fx.decor.is_hidden(id(2)));
    assert_eq!(fx.window(id(1)).extents, Some(EXTENTS));

    fx.tick();
    assert!(
        fx.decor.take().is_empty(),
        "a finished restore is not asked again"
    );
}

#[test]
fn a_clean_shutdown_waits_out_the_rest_of_the_settle_time_but_no_longer() {
    // xfwm4 applies the hide 300 ms after it is sent.
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        *decor.lazy.lock().unwrap() = Duration::from_millis(300);
    });
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);
    let before = fx.clock.now();

    // The hide has not reached the frame: restoring now would drop it.
    fx.session.handle(Input::Shutdown).result.unwrap();

    let waited = fx.clock.now() - before;
    assert!(
        waited > Duration::ZERO && waited <= HIDE_SETTLE,
        "waited {waited:?}: the rest of the settle time, bounded"
    );
    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()]);
    assert!(!fx.decor.is_hidden(id(1)) && !fx.decor.is_hidden(id(2)));
}

#[test]
fn a_clean_shutdown_does_not_wait_for_a_confirmed_hide() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    fx.tick();
    fx.decor.take();
    let before = fx.clock.now();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(
        fx.clock.now(),
        before,
        "the frames are bare: nothing to wait"
    );
    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()]);
}
