// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows that are minimized or fullscreen: they are left as they are until
//! they return, and the exit still reaches them.

use crate::window_decorations::common::apply_change;
use crate::window_decorations::fake::{EXTENTS, id};
use crate::window_decorations::fixture::{
    Fixture, HIDE_TILED, KEEP, fixture, fixture_with, hides, left_bare_fixture_with, restores,
    set_fullscreen, set_minimized,
};
use std::time::Duration;
use tessera_app::wiring::Input;
use tessera_settings::WindowDecorations;
use tessera_ui::PreferencesChange;

fn advance_hour(fx: &mut Fixture) {
    for _ in 0..360 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
}

#[test]
fn a_fullscreen_window_with_a_memento_is_left_alone_until_it_returns() {
    // A crashed session left window 1 bare; it is fullscreen now, so it has
    // no extents whatever its hints say, and restoring it cannot succeed.
    let mut fx = fixture_with(KEEP, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        set_fullscreen(shared, id(1), true);
    });

    // The first sight asks every window, the
    // fullscreen one too, in one batch; its restore fails. Then an hour of
    // ticks: it is not asked again.
    fx.tick();
    assert_eq!(fx.decor.take(), vec!["restore:1,2,3".to_owned()]);
    advance_hour(&mut fx);
    let calls = fx.decor.take();
    assert!(calls.is_empty(), "the fullscreen window waits: {calls:?}");
    assert!(fx.decor.is_hidden(id(1)), "its memento stays");

    // It leaves fullscreen: asked once, and restored.
    set_fullscreen(&fx.shared, id(1), false);
    advance_hour(&mut fx);
    assert_eq!(restores(&fx.decor.take()), vec![1], "asked once");
    assert!(!fx.decor.is_hidden(id(1)));
}

#[test]
fn a_failed_change_on_a_window_that_turns_fullscreen_is_not_retried() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        decor.fail.lock().unwrap().insert(id(1));
    });
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);

    set_fullscreen(&fx.shared, id(1), true);
    advance_hour(&mut fx);

    let calls = fx.decor.take();
    assert!(
        !hides(&calls).contains(&1) && !restores(&calls).contains(&1),
        "{calls:?}"
    );
}

#[test]
fn a_clean_shutdown_leaves_a_fullscreen_window_for_the_next_session() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    set_fullscreen(&fx.shared, id(1), true);
    fx.tick();
    fx.decor.take();

    // The exit asks the fullscreen window too. Its
    // restore cannot finish (no extents), so the shutdown reports no error
    // for it and the next session finishes the cleanup.
    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()]);
    assert!(fx.decor.is_hidden(id(1)), "the memento stays");
    assert!(!fx.decor.is_hidden(id(2)));
}

#[test]
fn a_hidden_window_that_turns_fullscreen_or_minimized_is_restored_once_it_returns() {
    for minimized in [false, true] {
        let mut fx = fixture(HIDE_TILED);
        fx.tick();
        fx.tick();
        assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
        let leave = |fx: &Fixture| {
            if minimized {
                set_minimized(&fx.shared, id(1), false);
            } else {
                set_fullscreen(&fx.shared, id(1), false);
            }
        };
        if minimized {
            set_minimized(&fx.shared, id(1), true);
        } else {
            set_fullscreen(&fx.shared, id(1), true);
        }
        fx.tick();
        fx.decor.take();

        // The preference goes off while window 1 is away.
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
        )
        .unwrap();
        advance_hour(&mut fx);
        let calls = fx.decor.take();
        assert_eq!(
            restores(&calls),
            vec![2],
            "minimized {minimized}: the window away is left as it is: {calls:?}"
        );
        assert!(fx.decor.is_hidden(id(1)));

        // It comes back: asked once, and restored.
        leave(&fx);
        advance_hour(&mut fx);
        assert_eq!(
            restores(&fx.decor.take()),
            vec![1],
            "minimized {minimized}: asked once"
        );
        assert!(!fx.decor.is_hidden(id(1)));
    }
}

/// Recovery gives the decorations back to every
/// window with a memento, minimized too. Only the hint changes: the window
/// stays minimized, and neither its place nor its client moves.
#[test]
fn startup_recovers_a_minimized_window_left_undecorated_by_a_crash() {
    for config in [KEEP, HIDE_TILED] {
        let (mut fx, original_client) = left_bare_fixture_with(config, true, false);

        fx.tick();

        let calls = fx.decor.take();
        assert!(restores(&calls).contains(&1), "{config}: {calls:?}");
        assert!(!fx.decor.is_hidden(id(1)), "{config}: the memento is gone");
        let window = fx.window(id(1));
        assert_eq!(window.extents, Some(EXTENTS), "{config}");
        assert!(
            window.state.iconic.is_known_true(),
            "{config}: it stays minimized"
        );
        assert_eq!(window.client, original_client, "{config}");
        let log = fx.shared.take();
        assert!(
            !log.iter().any(|entry| entry.starts_with("geometry:1:")),
            "{config}: {log:?}"
        );
    }
}

/// A recovered window is one more minimized window to the policy: with
/// `hide-tiled` it goes bare again once it is back.
#[test]
fn a_recovered_minimized_window_is_hidden_again_when_it_returns() {
    let (mut fx, _) = left_bare_fixture_with(HIDE_TILED, true, false);
    fx.tick();
    assert!(!fx.decor.is_hidden(id(1)));
    fx.decor.take();

    set_minimized(&fx.shared, id(1), false);
    fx.tick();

    assert_eq!(hides(&fx.decor.take()), vec![1]);
    assert!(fx.decor.is_hidden(id(1)));
}

/// The first attempt is the only one the session makes for a window away:
/// a failed recovery waits for the window to return, or for the shutdown.
#[test]
fn a_failed_recovery_of_a_minimized_window_is_not_retried_until_the_shutdown() {
    let (mut fx, _) = left_bare_fixture_with(KEEP, true, true);
    fx.tick();
    assert!(restores(&fx.decor.take()).contains(&1), "asked once");

    advance_hour(&mut fx);
    let calls = fx.decor.take();
    assert!(!restores(&calls).contains(&1), "{calls:?}");
    assert!(fx.decor.is_hidden(id(1)));

    fx.decor.fail_restore.lock().unwrap().clear();
    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(restores(&fx.decor.take()), vec![1]);
    assert!(!fx.decor.is_hidden(id(1)));
}

/// The exit gives the decorations back to a minimized
/// window, which keeps waiting during the session.
#[test]
fn a_clean_shutdown_restores_a_minimized_window() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    set_minimized(&fx.shared, id(1), true);
    fx.tick();
    fx.decor.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(fx.decor.take(), vec!["restore:1,2".to_owned()]);
    assert!(!fx.decor.is_hidden(id(1)));
    assert!(
        fx.window(id(1)).state.iconic.is_known_true(),
        "it stays minimized"
    );
}

/// The other half of the decision: while the session runs, a window it hid
/// and that is minimized now is not touched, whatever the policy wants, until
/// it comes back.
#[test]
fn during_a_session_a_minimized_window_is_left_untouched_until_it_returns() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    set_minimized(&fx.shared, id(1), true);
    fx.tick();
    fx.decor.take();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
    )
    .unwrap();
    advance_hour(&mut fx);

    let calls = fx.decor.take();
    assert_eq!(restores(&calls), vec![2], "{calls:?}");
    assert!(fx.decor.is_hidden(id(1)), "its memento waits");

    set_minimized(&fx.shared, id(1), false);
    fx.tick();
    assert_eq!(restores(&fx.decor.take()), vec![1], "asked when it returns");
    assert!(!fx.decor.is_hidden(id(1)));
}

/// The fullscreen half of the decision. A crash left the window bare; while
/// it stays fullscreen its restore cannot finish, but the exit must still
/// reach it: `MWM_DECOR_ALL` gives the frame back when it leaves fullscreen,
/// and the next session finishes the cleanup. A shutdown reports no error
/// for it.
#[test]
fn a_clean_shutdown_reaches_a_fullscreen_window_a_crash_left_bare() {
    let mut fx = fixture_with(KEEP, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        set_fullscreen(shared, id(1), true);
    });
    fx.tick();
    fx.decor.take();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(
        fx.decor.take(),
        vec!["restore:1".to_owned()],
        "the first attempt failed and the exit asks again"
    );
}
