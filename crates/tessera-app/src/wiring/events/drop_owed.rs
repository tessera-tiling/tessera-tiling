// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use crate::wiring::session_helpers::scripted_session;
use crate::wiring::{App, Input};
use std::time::Duration;
use tessera_app_test_support::native_drag::{Rig, window_info};
use tessera_backend::{BackendEvent, DropTarget};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

const A: WindowId = WindowId::new(1);
const B: WindowId = WindowId::new(2);

fn right() -> Rect {
    Rect::new(500, 0, 500, 700).unwrap()
}

fn push(rig: &Rig, event: BackendEvent) {
    rig.script.events.lock().unwrap().push(event);
}

/// A session over two tiled windows whose `A` was just released, so its drop is pending.
macro_rules! pending_drop {
    () => {{
        let (rig, factory) = tessera_app_test_support::native_drag_rig!(true);
        let left = Rect::new(0, 0, 500, 700).unwrap();
        *rig.script.windows.lock().unwrap() = vec![window_info(A, left), window_info(B, right())];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "layouts: [tall]\nmouse-swaps-windows: true\n").unwrap();
        let mut session = scripted_session(path, factory);
        let clock = FakeClock::new();
        session.set_clock(Box::new(clock.clone()));
        session.observe_backend().unwrap();
        session.frames.take_owed();
        push(
            rig,
            BackendEvent::WindowDropped {
                window: A,
                target: DropTarget::Position { x: 5000, y: 5000 },
            },
        );
        tick(&mut session);
        (dir, session, rig, clock)
    }};
}

fn tick(session: &mut App) {
    session.handle(Input::Tick).result.unwrap();
}

#[test]
fn frame_changes_of_the_pending_window_owe_no_relayout() {
    let (_dir, mut session, rig, _clock) = pending_drop!();
    assert_eq!(
        session.frames.take_owed(),
        None,
        "the drop owes nothing yet"
    );

    let tiler = Rect::new(0, 0, 400, 700).unwrap();
    push(
        rig,
        BackendEvent::WindowFrameChanged {
            window: A,
            frame: tiler,
        },
    );
    tick(&mut session);
    assert_eq!(
        session.frames.take_owed(),
        None,
        "the tiler's write is not answered"
    );

    push(
        rig,
        BackendEvent::WindowFrameChanged {
            window: B,
            frame: right(),
        },
    );
    tick(&mut session);
    assert_eq!(
        session.frames.take_owed(),
        Some(RelayoutCause::WindowTopology),
        "another window's change still does"
    );
}

#[test]
fn the_flush_of_a_drop_pays_the_relayout_it_owes() {
    let (_dir, mut session, _rig, clock) = pending_drop!();
    clock.advance(Duration::from_secs(1));
    tick(&mut session);

    assert!(session.state().window(A).unwrap().is_floating());
    assert_eq!(
        session.frames.take_owed(),
        None,
        "the relayout ran in the flush"
    );
}

#[test]
fn the_conciliator_sends_nothing_to_the_pending_window() {
    let (_dir, mut session, rig, clock) = pending_drop!();
    // The startup orders are past their settle: reconciling resends them.
    clock.advance(Duration::from_secs(60));
    rig.requests.lock().unwrap().clear();
    assert!(session.reconcile_now().is_ok());
    let sent = rig.requests.lock().unwrap().clone();
    assert!(sent.contains(&B), "the other window is corrected: {sent:?}");
    assert!(
        !sent.contains(&A),
        "the pending window is left alone: {sent:?}"
    );
}
