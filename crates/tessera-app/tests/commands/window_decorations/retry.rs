// SPDX-License-Identifier: GPL-3.0-or-later
//! Refusals, failures and the backoff the session waits before it asks a
//! window again.

use crate::window_decorations::fake::{EXTENTS, framed, id};
use crate::window_decorations::fixture::{Fixture, HIDE_TILED, fixture, fixture_with, hides};
use std::time::Duration;
use tessera_app::wiring::Input;
use tessera_backend::{BackendEvent, DecorationRefusal};

#[test]
fn a_permanent_refusal_is_asked_once_and_a_transient_one_after_a_backoff() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        decor.refuse.lock().unwrap().extend([
            (id(1), DecorationRefusal::ClientSide),
            (id(2), DecorationRefusal::Fullscreen),
        ]);
    });
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);

    // Neither is asked on every tick.
    for _ in 0..20 {
        fx.tick();
    }
    assert!(fx.decor.calls().is_empty(), "{:?}", fx.decor.calls());

    // The fullscreen refusal is asked again later; the client-side one never.
    fx.decor.refuse.lock().unwrap().remove(&id(2));
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert_eq!(hides(&fx.decor.take()), vec![2]);
    assert!(fx.decor.is_hidden(id(2)) && !fx.decor.is_hidden(id(1)));
}

#[test]
fn a_failed_change_is_retried_with_a_backoff_and_a_vanished_window_is_forgotten() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        decor.fail.lock().unwrap().insert(id(1));
    });
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2]);
    for _ in 0..20 {
        fx.tick();
    }
    assert!(fx.decor.calls().is_empty(), "no retry on every tick");

    fx.decor.fail.lock().unwrap().clear();
    fx.clock.advance(Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(hides(&fx.decor.take()), vec![1]);
    assert!(fx.decor.is_hidden(id(1)));

    // A window that goes away bare is asked one restore, since it might
    // still exist outside the inventory; the adapter answers that it is
    // gone, and it is never asked about again.
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|info| info.window != id(2));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(id(2)));
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert_eq!(fx.decor.take(), vec!["restore:2".to_owned()]);
    fx.session.handle(Input::Shutdown).result.unwrap();
    assert_eq!(fx.decor.take(), vec!["restore:1".to_owned()]);
}

#[test]
fn a_client_that_decorates_itself_again_is_hidden_again_with_a_backoff() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    fx.decor.take();
    let redecorate = |fx: &Fixture| {
        // The client rewrote its own hints: xfwm4 draws the frame again.
        fx.decor.hidden.lock().unwrap().remove(&id(1));
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .as_mut()
            .unwrap()
            .windows
            .iter_mut()
            .find(|info| info.window == id(1))
            .unwrap();
        info.extents = Some(EXTENTS);
        info.frame = framed(info.client, EXTENTS);
    };

    fx.clock.advance(Duration::from_secs(5));
    redecorate(&fx);
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1], "hidden again");
    fx.tick();

    // It does it again at once: the next hide waits for the backoff.
    redecorate(&fx);
    for _ in 0..20 {
        fx.tick();
    }
    assert!(fx.decor.calls().is_empty(), "{:?}", fx.decor.calls());
    fx.clock.advance(Duration::from_secs(5));
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1]);
}
