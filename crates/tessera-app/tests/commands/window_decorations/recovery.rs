// SPDX-License-Identifier: GPL-3.0-or-later
//! A bare window that leaves the tiling or the inventory, and a new session
//! recovering the windows a crashed one left undecorated.

use crate::window_decorations::common::{self, Shared, rect};
use crate::window_decorations::fake::{Decor, EXTENTS, framed, id, inside};
use crate::window_decorations::fixture::{
    Fixture, HIDE_TILED, KEEP, fixture, fixture_with, hides, restores, set_modal,
};
use std::sync::Arc;
use std::time::Duration;
use tessera_app::wiring::Input;
use tessera_backend::{BackendEvent, DecorationRefusal, FrameExtents, WindowInfo};
use tessera_core::geometry::Rect;

#[test]
fn a_bare_window_that_leaves_the_inventory_gets_its_decorations_back() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    assert!(fx.decor.is_hidden(id(2)));
    fx.decor.take();

    // Window 2 still exists, but it became fixed-size: the inventory no
    // longer lists it, and its hints still say "no decorations".
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|info| info.window != id(2));
    fx.decor.unlisted.lock().unwrap().insert(id(2));
    fx.tick();

    assert!(!fx.decor.is_hidden(id(2)), "the window is decorated again");
    assert_eq!(restores(&fx.decor.take()), vec![2]);
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert!(fx.decor.take().is_empty(), "it is asked once");
}

/// Window 2 of [`HIDE_TILED`] leaves the tiling (it turns modal) while bare.
/// Returns the fixture and the bare frame it had in its tile.
fn bare_window_leaving_the_tiling() -> (Fixture, Rect) {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(2)));
    let bare = fx.window(id(2)).frame;
    assert_eq!(fx.window(id(2)).extents, Some(FrameExtents::default()));
    fx.shared.take();
    fx.decor.take();
    set_modal(&fx.shared, id(2), true);
    fx.tick();
    (fx, bare)
}

fn geometry_of(log: &[String], window: u64) -> Vec<String> {
    let prefix = format!("geometry:{window}:");
    log.iter()
        .filter(|entry| entry.starts_with(&prefix))
        .cloned()
        .collect()
}

#[test]
fn a_bare_window_that_leaves_the_tiling_is_held_inside_the_frame_it_had() {
    let (fx, bare) = bare_window_leaving_the_tiling();

    // The restore grew the frame around the client; the hold asked for the
    // frame the window had, so the client shrank inside it.
    let log = fx.shared.take();
    assert_eq!(
        geometry_of(&log, 2),
        vec![format!(
            "geometry:2:{},{},{}x{}",
            bare.x(),
            bare.y(),
            bare.width(),
            bare.height()
        )],
        "{log:?}"
    );
    assert_eq!(fx.window(id(2)).frame, bare);
    assert_eq!(fx.window(id(2)).client, inside(bare, EXTENTS));
    assert_eq!(fx.window(id(2)).extents, Some(EXTENTS));
}

#[test]
fn the_held_frame_is_sent_once_and_the_next_plan_drops_it() {
    let (mut fx, bare) = bare_window_leaving_the_tiling();
    let log = fx.shared.take();
    assert_eq!(geometry_of(&log, 2).len(), 1, "the hold sent it: {log:?}");

    // Idle, for a long while, it sends nothing more: the window sits where
    // the hold put it, and any retry budget is whole again.
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert!(geometry_of(&fx.shared.take(), 2).is_empty());

    // The user moves it: the order is gone, so the move is adopted and the
    // held frame is not sent again.
    let moved = rect(bare.x() + 100, bare.y() + 100, bare.width(), bare.height());
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|info| info.window == id(2))
        .map(|info| {
            info.frame = moved;
            info.client = inside(moved, EXTENTS);
        })
        .unwrap();
    for _ in 0..2 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let log = fx.shared.take();
    assert!(geometry_of(&log, 2).is_empty(), "{log:?}");
    assert_eq!(fx.window(id(2)).frame, moved);
}

#[test]
fn a_snapshot_lost_during_the_hold_is_a_warning_and_the_cycle_goes_on() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    let bare = fx.window(id(2)).frame;
    let client = fx.window(id(2)).client;
    fx.shared.take();
    fx.decor.take();
    *fx.decor.lose_snapshot_after_restore.lock().unwrap() = true;
    set_modal(&fx.shared, id(2), true);

    // The tick still succeeds: the restore stands and the hold is skipped.
    let ((), printed) = common::capture_logs("warn", || fx.tick());

    assert!(
        printed.contains("frames not held after restoring decorations")
            && printed.contains("mock inventory lost"),
        "{printed}"
    );
    assert_eq!(restores(&fx.decor.take()), vec![2]);
    assert!(!fx.decor.is_hidden(id(2)));
    let log = fx.shared.take();
    assert!(geometry_of(&log, 2).is_empty(), "{log:?}");
    // The frame grew around the client, which stayed where it was.
    assert_eq!(fx.window(id(2)).client, client);
    assert_eq!(fx.window(id(2)).frame, framed(client, EXTENTS));
    assert_ne!(fx.window(id(2)).frame, bare);

    // Nothing orders the frame later: the window is left as it is.
    fx.tick();
    fx.tick();
    assert!(geometry_of(&fx.shared.take(), 2).is_empty());
}

#[test]
fn startup_recovers_windows_left_undecorated_by_a_crash() {
    // A crashed session left windows 1 (tiled) and 3 (floating) bare: their
    // memento is on the window, and nothing is in memory.
    let left_bare = |_: &Arc<Shared>, decor: &Arc<Decor>| {
        decor.hidden.lock().unwrap().extend([id(1), id(3)]);
    };
    let bare = |shared: &Arc<Shared>| {
        let mut inventory = shared.inventory.lock().unwrap();
        for info in &mut inventory.as_mut().unwrap().windows {
            if [1, 3].contains(&info.window.raw()) {
                info.extents = Some(FrameExtents::default());
                info.frame = info.client;
            }
        }
    };

    // With `keep`, every window is restored, in one batch.
    let mut fx = fixture_with(KEEP, |shared, decor| {
        left_bare(shared, decor);
        bare(shared);
    });
    fx.tick();
    let calls = fx.decor.take();
    assert_eq!(calls, vec!["restore:1,2,3".to_owned()], "{calls:?}");
    assert!(fx.decor.hidden.lock().unwrap().is_empty());

    // With `hide-tiled`, the tiled window stays bare and the floating one is
    // restored.
    let mut fx = fixture_with(HIDE_TILED, |shared, decor| {
        left_bare(shared, decor);
        bare(shared);
    });
    fx.tick();
    let calls = fx.decor.take();
    assert_eq!(hides(&calls), vec![1, 2], "{calls:?}");
    assert_eq!(restores(&calls), vec![3], "{calls:?}");
    assert!(fx.decor.is_hidden(id(1)) && !fx.decor.is_hidden(id(3)));
}

#[test]
fn a_window_refused_while_it_has_a_memento_gets_its_decorations_back() {
    // A crashed session left window 1 bare; it draws its own title bar now,
    // so a hide is refused, and the leftover memento would keep it bare.
    let mut fx = fixture_with(HIDE_TILED, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        decor
            .refuse
            .lock()
            .unwrap()
            .insert(id(1), DecorationRefusal::ClientSide);
        let mut inventory = shared.inventory.lock().unwrap();
        let info = &mut inventory.as_mut().unwrap().windows[0];
        info.extents = Some(FrameExtents::default());
        info.frame = info.client;
    });

    for _ in 0..30 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }

    let calls = fx.decor.take();
    let mut asked = restores(&calls);
    asked.sort_unstable();
    assert_eq!(asked, vec![1, 3], "once, not on every tick: {calls:?}");
    assert!(!fx.decor.is_hidden(id(1)), "the memento is gone");
}

/// Makes window 2 leave the inventory while the session is invalidated, so
/// the capture that forgets it is not followed by a decoration step.
fn forget_window_2_without_an_apply(fx: &mut Fixture) -> WindowInfo {
    for _ in 0..4 {
        fx.tick();
    }
    assert!(fx.decor.is_hidden(id(2)));
    fx.decor.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: tessera_core::SessionEpoch::initial(),
            reason: tessera_backend::SessionInvalidation::IntegrationLost,
        });
    let info = fx.window(id(2));
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|window| window.window != id(2));
    fx.decor.unlisted.lock().unwrap().insert(id(2));
    fx.tick();
    assert!(
        fx.decor.take().is_empty(),
        "precondition: no decoration step ran"
    );
    info
}

#[test]
fn a_window_forgotten_without_an_apply_is_restored_at_shutdown() {
    let mut fx = fixture(HIDE_TILED);
    forget_window_2_without_an_apply(&mut fx);

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert!(restores(&fx.decor.take()).contains(&2));
    assert!(!fx.decor.is_hidden(id(2)), "no window is left bare");
}

#[test]
fn a_forgotten_window_that_is_back_is_not_restored_and_hidden_again() {
    let mut fx = fixture(HIDE_TILED);
    let info = forget_window_2_without_an_apply(&mut fx);

    fx.decor.unlisted.lock().unwrap().remove(&id(2));
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(info);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SnapshotReady {
            epoch: tessera_core::SessionEpoch::initial(),
            sequence: 1,
        });
    fx.tick();

    let calls = fx.decor.take();
    assert!(!restores(&calls).contains(&2), "{calls:?}");
}

/// Makes window `raw` of the fake inventory bare, as the user or the
/// application did: no frame, and no memento of Tessera on it.
fn bare_by_the_user(shared: &Shared, raw: u64) {
    let mut inventory = shared.inventory.lock().unwrap();
    let info = inventory
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|info| info.window == id(raw))
        .unwrap();
    info.extents = Some(FrameExtents::default());
    info.frame = info.client;
}

#[test]
fn a_window_the_user_left_bare_is_never_given_decorations() {
    for config in [KEEP, HIDE_TILED] {
        // Window 3 floats under both policies; window 2 also tiles under `keep`.
        let mut fx = fixture_with(config, |shared, _| {
            bare_by_the_user(shared, 2);
            bare_by_the_user(shared, 3);
        });
        for _ in 0..10 {
            fx.clock.advance(Duration::from_secs(10));
            fx.session.handle(Input::Tick).result.unwrap();
        }
        fx.session.handle(Input::Shutdown).result.unwrap();

        if config == KEEP {
            assert_eq!(fx.window(id(2)).extents, Some(FrameExtents::default()));
        }
        assert_eq!(
            fx.window(id(3)).extents,
            Some(FrameExtents::default()),
            "{config}: Tessera never decorates a window it did not make bare"
        );
    }
}

#[test]
fn a_new_window_reusing_the_id_of_a_window_tessera_made_bare_keeps_the_users_choice() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    assert!(
        fx.decor.is_hidden(id(2)),
        "precondition: Tessera hid window 2"
    );

    // Window 2 closes: its memento goes with it.
    let info = fx.window(id(2));
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .retain(|window| window.window != id(2));
    fx.decor.hidden.lock().unwrap().remove(&id(2));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(id(2)));
    fx.tick();

    // A new floating window takes id 2, bare by the user's choice.
    fx.shared.metadata.lock().unwrap().insert(
        id(2),
        tessera_backend::facets::WindowMetadata {
            instance: "org.test.Float".into(),
            class: "org.test.Float".into(),
            ..Default::default()
        },
    );
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(info);
    bare_by_the_user(&fx.shared, 2);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(id(2)));
    for _ in 0..10 {
        fx.clock.advance(Duration::from_secs(10));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(
        fx.window(id(2)).extents,
        Some(FrameExtents::default()),
        "the new window keeps the bare frame the user chose"
    );
}
