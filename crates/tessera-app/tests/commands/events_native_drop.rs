// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::atomic::Ordering;
use std::time::Duration;
use tessera_app::wiring::{App, Input};
use tessera_app_test_support::native_drag::{Rig, RigFactory, window_info};
use tessera_backend::{BackendEvent, BackendRegistry, DropTarget};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::timing::NATIVE_TILE_SETTLE;

const A: WindowId = WindowId::new(1);
const B: WindowId = WindowId::new(2);
const C: WindowId = WindowId::new(3);
/// Far outside every work area: a drop here floats the window.
const OUTSIDE: DropTarget = DropTarget::Position { x: 5000, y: 5000 };

fn left() -> Rect {
    Rect::new(0, 0, 500, 700).unwrap()
}

fn right() -> Rect {
    Rect::new(500, 0, 500, 700).unwrap()
}

/// A session over two tiled windows, loaded once, on a clock the test moves.
fn rig_session(
    rig: &'static Rig,
    factory: &'static RigFactory,
) -> (tempfile::TempDir, App, &'static Rig, FakeClock) {
    *rig.script.windows.lock().unwrap() = vec![window_info(A, left()), window_info(B, right())];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\nmouse-swaps-windows: true\n").unwrap();
    let registry = BackendRegistry::new().register(factory);
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    assert!(session.state().window(A).is_some());
    rig.snapshots.store(0, Ordering::SeqCst);
    (dir, session, rig, clock)
}

/// A [`rig_session`] on a backend of its own: the statics belong to the one test.
macro_rules! rig {
    ($native:expr) => {{
        let (rig, factory) = tessera_app_test_support::native_drag_rig!($native);
        rig_session(rig, factory)
    }};
}

fn tick(session: &mut App) {
    session.handle(Input::Tick).result.unwrap();
}

fn release(rig: &Rig, session: &mut App, window: WindowId) {
    rig.script
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window,
            target: OUTSIDE,
        });
    tick(session);
}

fn floating(session: &App, window: WindowId) -> bool {
    session.state().window(window).unwrap().is_floating()
}

fn reads(rig: &Rig) -> usize {
    rig.reads()
}

/// No drop is held any more: a long wait and a tick read no inventory for one.
fn assert_nothing_pending(rig: &Rig, session: &mut App, clock: &FakeClock) {
    let before = reads(rig);
    clock.advance(Duration::from_secs(10));
    tick(session);
    assert_eq!(reads(rig), before, "a drop was still held");
}

#[test]
fn a_drop_waits_for_the_tiler_and_is_handled_at_its_deadline() {
    let (_dir, mut session, rig, clock) = rig!(true);

    release(rig, &mut session, A);
    assert!(!floating(&session, A), "held back at the release");

    clock.advance(NATIVE_TILE_SETTLE - Duration::from_millis(1));
    tick(&mut session);
    assert!(!floating(&session, A), "still settling");

    clock.advance(Duration::from_millis(1));
    tick(&mut session);
    assert!(floating(&session, A), "handled at the deadline");
    assert_nothing_pending(rig, &mut session, &clock);
}

#[test]
fn a_drop_is_handled_at_the_release_without_native_tiling() {
    let (_dir, mut session, rig, clock) = rig!(false);
    release(rig, &mut session, A);
    assert!(floating(&session, A));
    assert_nothing_pending(rig, &mut session, &clock);
}

#[test]
fn a_drop_of_another_window_flushes_the_pending_one_first() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    clock.advance(Duration::from_millis(100));
    release(rig, &mut session, B);
    assert!(floating(&session, A), "the older drop is handled first");
    assert!(!floating(&session, B), "the newer one waits");
    assert_eq!(reads(rig), 1);

    clock.advance(Duration::from_secs(1));
    tick(&mut session);
    assert!(floating(&session, B));
}

#[test]
fn a_second_drop_of_the_same_window_replaces_the_pending_one() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    clock.advance(Duration::from_millis(200));
    release(rig, &mut session, A);

    clock.advance(Duration::from_millis(250));
    tick(&mut session);
    assert!(
        !floating(&session, A),
        "the first deadline no longer applies"
    );
    assert_eq!(reads(rig), 0);

    clock.advance(Duration::from_millis(200));
    tick(&mut session);
    assert!(floating(&session, A));
    assert_eq!(reads(rig), 1, "one drop handled");
}

#[test]
fn a_pending_drop_is_discarded_when_the_window_is_grabbed_again() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    clock.advance(Duration::from_millis(100));
    rig.script
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: A,
            frame: left(),
        });
    tick(&mut session);
    assert_nothing_pending(rig, &mut session, &clock);
    clock.advance(Duration::from_secs(1));
    tick(&mut session);
    assert!(
        !floating(&session, A),
        "no drop is handled under the pointer"
    );
    assert_eq!(reads(rig), 0);

    // Its own release is a drop of its own.
    release(rig, &mut session, A);
    clock.advance(Duration::from_secs(1));
    tick(&mut session);
    assert!(floating(&session, A));
    assert_eq!(reads(rig), 1);
}

/// A window the backend cannot read right now is reported as held, which says nothing about
/// the pointer: its drop is still handled.
#[test]
fn a_pending_drop_of_a_window_the_backend_holds_for_another_reason_is_handled() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    rig.held.lock().unwrap().push(A);
    clock.advance(Duration::from_secs(1));
    tick(&mut session);
    assert!(floating(&session, A));
    assert_nothing_pending(rig, &mut session, &clock);
}

/// A failed inventory read does not lose the drop: it is handled on the state as it is and
/// the failure is reported by the tick.
#[test]
fn a_drop_is_handled_when_the_inventory_read_fails() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    rig.fail_snapshot.store(true, Ordering::SeqCst);
    clock.advance(Duration::from_secs(1));
    assert!(session.handle(Input::Tick).result.is_err());
    assert!(floating(&session, A));
    assert_nothing_pending(rig, &mut session, &clock);
}

#[test]
fn a_flush_refreshes_the_frames_before_handling_the_drop() {
    let (_dir, mut session, rig, clock) = rig!(true);
    release(rig, &mut session, A);
    assert_eq!(reads(rig), 0);

    // The tiler placed the window; the ticks since carried no inventory.
    let placed = Rect::new(0, 0, 400, 700).unwrap();
    *rig.script.windows.lock().unwrap() = vec![window_info(A, placed), window_info(B, right())];
    clock.advance(Duration::from_secs(1));
    tick(&mut session);

    assert_eq!(reads(rig), 1, "one inventory read for the drop");
    let window = session.state().window(A).unwrap();
    assert_eq!(window.observed.frame, Some(placed));
    assert!(window.is_floating());
}

/// The system may still place `A` after its release, so a window that opened during the drag
/// waits for the settled drop too.
#[test]
fn a_window_that_opens_during_a_drag_is_arranged_when_the_drop_settles() {
    let (_dir, mut session, rig, clock) = rig!(true);
    rig.inventory_in_ticks.store(true, Ordering::SeqCst);
    rig.moves_windows.store(true, Ordering::SeqCst);
    let push = |event| rig.script.events.lock().unwrap().push(event);
    let orders = || std::mem::take(&mut *rig.requests.lock().unwrap());
    // The orders of the session start come again after their wait, and the windows follow them.
    clock.advance(Duration::from_millis(500));
    for _ in 0..3 {
        tick(&mut session);
    }
    orders();
    tick(&mut session);
    assert_eq!(orders(), [], "A and B are at rest");

    rig.held.lock().unwrap().push(A);
    push(BackendEvent::WindowDragged {
        window: A,
        frame: left(),
    });
    tick(&mut session);
    // Larger than a window that floats because it is small.
    let opened = Rect::new(20, 20, 600, 600).unwrap();
    rig.script
        .windows
        .lock()
        .unwrap()
        .push(window_info(C, opened));
    push(BackendEvent::WindowAppeared(C));
    tick(&mut session);
    assert_eq!(orders(), [], "the pointer has A");

    rig.held.lock().unwrap().clear();
    push(BackendEvent::WindowDropped {
        window: A,
        target: DropTarget::Position { x: 750, y: 350 },
    });
    tick(&mut session);
    clock.advance(NATIVE_TILE_SETTLE - Duration::from_millis(1));
    tick(&mut session);
    assert_eq!(orders(), [], "the drop is still settling");

    clock.advance(Duration::from_millis(1));
    tick(&mut session);
    let state = session.state();
    let output = state.ordered_outputs()[0];
    assert_eq!(state.area_members(state.workspace, output), [B, A, C]);
    // A window can wait until another one has left its place.
    for _ in 0..8 {
        clock.advance(Duration::from_millis(50));
        tick(&mut session);
    }
    orders();
    tick(&mut session);
    assert_eq!(orders(), [], "the windows are at rest");
    let windows = rig.script.windows.lock().unwrap();
    let frame = |id: WindowId| windows.iter().find(|info| info.window == id).unwrap().frame;
    let rect = |x, y, width, height| Rect::new(x, y, width, height).unwrap();
    assert_eq!(
        [B, A, C].map(frame),
        [
            rect(0, 0, 512, 768),
            rect(512, 0, 512, 384),
            rect(512, 384, 512, 384)
        ],
        "each window has a place of its own"
    );
}

/// A drop of `A` at the point finds `B` (frame 500x700 at (500, 0)) as its target or not: a
/// found target swaps the two in the window order.
macro_rules! drop_slack_edge {
    ($name:ident, ($x:expr, $y:expr), $finds:expr) => {
        #[test]
        fn $name() {
            let (_dir, mut session, rig, _clock) = rig!(false);
            rig.script
                .events
                .lock()
                .unwrap()
                .push(BackendEvent::WindowDropped {
                    window: A,
                    target: DropTarget::Position { x: $x, y: $y },
                });
            tick(&mut session);
            let state = session.state();
            let output = state.ordered_outputs()[0];
            let order = state.area_members(state.workspace, output);
            assert_eq!(order == [B, A], $finds, "{order:?}");
        }
    };
}

// The slack is 10 px around the target's frame; the right/bottom edge is exclusive.
drop_slack_edge!(
    a_drop_at_the_left_slack_edge_finds_the_target,
    (490, 350),
    true
);
drop_slack_edge!(
    a_drop_past_the_left_slack_edge_finds_nothing,
    (489, 350),
    false
);
drop_slack_edge!(
    a_drop_at_the_top_slack_edge_finds_the_target,
    (750, -10),
    true
);
drop_slack_edge!(
    a_drop_past_the_top_slack_edge_finds_nothing,
    (750, -11),
    false
);
drop_slack_edge!(
    a_drop_at_the_right_slack_edge_finds_the_target,
    (1009, 350),
    true
);
drop_slack_edge!(
    a_drop_past_the_right_slack_edge_finds_nothing,
    (1010, 350),
    false
);
drop_slack_edge!(
    a_drop_at_the_bottom_slack_edge_finds_the_target,
    (750, 709),
    true
);
drop_slack_edge!(
    a_drop_past_the_bottom_slack_edge_finds_nothing,
    (750, 710),
    false
);
