// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::ops::{GRAB_MARGIN, STALE_HOLD_LIMIT};

#[test]
fn a_pointer_drag_holds_the_window_and_its_release_is_a_drop_at_the_pointer() {
    use tessera_backend::DropTarget;
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    let tile = Rect::new(0, 0, 900, 1000).expect("tile");
    client.add_window(make_test_window(id, tile, true, true));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");

    // Our own request is never taken for a drag, even under a pressed button.
    let placed = Rect::new(900, 0, 900, 500).expect("placed");
    session.request(id, placed).expect("request");
    client.set_pointer(true, 950, 20);
    client.emit(AxNotification::WindowMoved(id, placed));
    session.events().expect("own move");
    assert!(session.held_windows().is_empty());
    // Every change inside the write's settle deadline is its own.
    let past_deadline = tessera_backend::timing::FRAME_SETTLE_TIMEOUT + Duration::from_millis(20);
    clock.advance(past_deadline);
    session.events().expect("settled");
    clock.advance(past_deadline);

    // The user drags it: held while the button is down, so the controller does not fight it.
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 500).expect("drag"),
    ));
    let drag_events = session.events().expect("drag");
    assert_eq!(session.held_windows(), HashSet::from([id]));
    let dragged = Rect::new(300, 200, 900, 500).expect("drag");
    assert!(
        drag_events.contains(&BackendEvent::WindowDragged {
            window: id,
            frame: dragged,
        }),
        "live preview event during the drag"
    );

    client.set_pointer(false, 1500, 800);
    let released = session.events().expect("release");
    assert!(session.held_windows().is_empty());
    assert!(released.contains(&BackendEvent::WindowDropped {
        window: id,
        target: DropTarget::Position { x: 1500, y: 800 },
    }));
    assert!(
        !released
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowDragged { .. })),
        "no drag preview after the release"
    );
}

/// A second drop inside the tiler's settle span is reported as well: each release is a drop.
#[test]
fn native_drag_tiling_reports_every_drop_at_its_release() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    client.set_native_drag_tiling(true);
    let (a, b) = (WindowId::new(7), WindowId::new(8));
    let ra = Rect::new(0, 0, 500, 500).expect("a");
    let rb = Rect::new(1000, 0, 500, 500).expect("b");
    client.add_window(make_test_window(a, ra, true, true));
    client.add_window(make_test_window(b, rb, true, true));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");

    let mut events = Vec::new();
    for (id, from, x) in [(a, ra, 100), (b, rb, 1100)] {
        client.set_pointer(true, x, 100);
        client.emit(AxNotification::WindowMoved(
            id,
            Rect::new(from.x() + 50, 50, 500, 500).expect("dragged"),
        ));
        session.events().expect("drag");
        client.set_pointer(false, x, 100);
        events.extend(session.events().expect("release"));
        clock.advance(Duration::from_millis(100));
    }
    clock.advance(Duration::from_millis(500));
    events.extend(session.events().expect("settled"));
    let mut got = dropped(&events);
    got.sort_by_key(|w| format!("{w:?}"));
    assert_eq!(got, [a, b], "{events:?}");
}

/// With the system's edge-drag tiling on, a drop is followed by the tiler's own resize. The
/// session reports the drop at the release and the tiler's writes as frame changes; holding
/// the drop for the tiler is the app's.
#[test]
fn native_drag_tiling_reports_the_drop_at_the_release_and_the_tilers_writes() {
    use tessera_backend::DropTarget;
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    client.set_native_drag_tiling(true);
    assert!(
        client.native_drag_tiling_enabled(),
        "the setting is detected"
    );
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(900, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");

    // The user drags the tile to the left edge and lets go.
    client.set_pointer(true, 400, 300);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(0, 100, 900, 1000).expect("dragged"),
    ));
    session.events().expect("drag");
    client.set_pointer(false, 5, 300);
    let released = session.events().expect("release");
    assert_eq!(
        released,
        [BackendEvent::WindowDropped {
            window: id,
            target: DropTarget::Position { x: 5, y: 300 },
        }],
        "the drop is reported at the release"
    );
    assert!(session.held_windows().is_empty());

    // The tiler resizes it to the left half in two steps.
    client.emit(AxNotification::WindowResized(
        id,
        Rect::new(0, 0, 700, 1000).expect("tiler step"),
    ));
    client.emit(AxNotification::WindowResized(
        id,
        Rect::new(0, 0, 900, 1000).expect("tiler half"),
    ));
    let during = session.events().expect("tiler");
    assert_eq!(
        during,
        [
            BackendEvent::WindowFrameChanged {
                window: id,
                frame: Rect::new(0, 0, 700, 1000).expect("tiler step"),
            },
            BackendEvent::WindowFrameChanged {
                window: id,
                frame: Rect::new(0, 0, 900, 1000).expect("tiler half"),
            },
        ],
        "the tiler's writes are reported as they are: the app decides what to hold"
    );
    assert!(session.held_windows().is_empty());

    // The drop is not held back: nothing more is reported when the tiler settles.
    clock.advance(Duration::from_millis(500));
    let settled = session.events().expect("settled");
    assert!(settled.is_empty(), "{settled:?}");
    assert!(session.held_windows().is_empty());
    let slot = Rect::new(0, 0, 900, 500).expect("slot");
    session.request(id, slot).expect("one correction");
    let writes = client.write_count();
    client.emit(AxNotification::WindowResized(id, slot));
    let after = session.events().expect("own write");
    assert_eq!(
        after
            .iter()
            .filter(|e| matches!(e, BackendEvent::WindowDropped { .. }))
            .count(),
        0
    );
    assert!(session.held_windows().is_empty());
    clock.advance(Duration::from_secs(1));
    assert!(session.events().expect("quiet").is_empty());
    assert_eq!(
        client.write_count(),
        writes,
        "no further write: no oscillation"
    );
}

/// The system tiler's settle is the app's to hold: the session reports the drop at the release
/// and has no deadline of its own for it.
#[test]
fn the_native_tiler_settle_is_not_a_session_deadline() {
    use tessera_backend::DropTarget;
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    client.set_native_drag_tiling(true);
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(900, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");
    assert_eq!(session.next_deadline(), None, "nothing pending");

    client.emit(AxNotification::LeftButtonDown(Some((1000, 20))));
    client.set_pointer(true, 400, 300);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(0, 100, 900, 1000).expect("dragged"),
    ));
    session.events().expect("drag");
    assert_eq!(session.next_deadline(), None, "still dragging");

    client.emit(AxNotification::LeftButtonUp);
    client.set_pointer(false, 5, 300);
    assert_eq!(
        session.events().expect("release"),
        [BackendEvent::WindowDropped {
            window: id,
            target: DropTarget::Position { x: 5, y: 300 },
        }]
    );
    assert_eq!(session.next_deadline(), None, "the app holds the settle");
    clock.advance(Duration::from_secs(1));
    assert!(session.events().expect("quiet").is_empty());
}

/// The session says whether the system tiles by itself, as the client detects it.
#[test]
fn the_session_reports_the_native_drag_tiling_setting() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    assert!(!session.native_drag_tiling());
    client.set_native_drag_tiling(true);
    assert!(session.native_drag_tiling());
}

/// With native tiling on, a window grabbed again after its drop is held again, reports no drop
/// while grabbed, and its next release is a drop of its own.
#[test]
fn native_drag_regrab_holds_again_before_the_next_drop() {
    use tessera_backend::DropTarget;
    use tessera_backend_macos::client::AxNotification;

    let (client, session, clock, id) = drag_rig();
    client.set_native_drag_tiling(true);

    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.set_pointer(true, 100, 20);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 1000).expect("first drag"),
    ));
    session.events().expect("first drag");
    client.emit(AxNotification::LeftButtonUp);
    client.set_pointer(false, 400, 220);
    let first = session.events().expect("first release");
    assert_eq!(dropped(&first), vec![id], "{first:?}");
    assert!(session.held_windows().is_empty());

    clock.advance(Duration::from_millis(100));
    client.emit(AxNotification::LeftButtonDown(Some((400, 220))));
    client.set_pointer(true, 400, 220);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(500, 300, 900, 1000).expect("second drag"),
    ));
    let during = session.events().expect("second drag");
    assert_eq!(session.held_windows(), HashSet::from([id]));
    assert!(dropped(&during).is_empty(), "{during:?}");

    client.emit(AxNotification::LeftButtonUp);
    client.set_pointer(false, 600, 320);
    assert_eq!(
        session.events().expect("second release"),
        [BackendEvent::WindowDropped {
            window: id,
            target: DropTarget::Position { x: 600, y: 320 },
        }]
    );
}

/// Two tiles side by side under one app (pid 12345), and a hover session over them.
pub(crate) fn hover_fixture() -> (
    Arc<MockAxClient>,
    MacOsAxSession<MockAxClient>,
    Arc<FakeClock>,
) {
    let client = Arc::new(MockAxClient::observable());
    let left = Rect::new(0, 0, 900, 1000).expect("left");
    let right = Rect::new(900, 0, 900, 1000).expect("right");
    client.add_window(make_test_window(WindowId::new(1), left, true, true));
    client.add_window(make_test_window(WindowId::new(2), right, true, true));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");
    client.set_screen_windows(vec![
        ScreenWindow {
            pid: 12345,
            frame: left,
        },
        ScreenWindow {
            pid: 12345,
            frame: right,
        },
    ]);
    (client, session, clock)
}

/// The pointer moves to `(x, y)` and rests there; what the session reports meanwhile.
pub(crate) fn rest_at(
    client: &MockAxClient,
    session: &MacOsAxSession<MockAxClient>,
    clock: &FakeClock,
    (x, y): (i32, i32),
) -> Vec<BackendEvent> {
    client.set_pointer(false, x, y);
    let moving = session.events().expect("move");
    assert!(
        moving.is_empty(),
        "a moving pointer enters nothing: {moving:?}"
    );
    clock.advance(Duration::from_millis(100));
    session.events().expect("rest")
}

#[test]
fn a_resting_pointer_enters_the_window_on_top_under_it() {
    let (client, session, clock) = hover_fixture();
    assert_eq!(
        rest_at(&client, &session, &clock, (1200, 400)),
        [BackendEvent::PointerEntered(WindowId::new(2))]
    );
    // Resting again on the same window announces nothing.
    clock.advance(Duration::from_millis(100));
    assert!(session.events().expect("same").is_empty());
    assert_eq!(
        rest_at(&client, &session, &clock, (300, 400)),
        [BackendEvent::PointerEntered(WindowId::new(1))]
    );
}

#[test]
fn a_held_button_defers_the_hover_entry_until_release() {
    let (client, session, clock) = hover_fixture();
    client.set_pointer(true, 1200, 400);
    assert!(session.events().expect("press").is_empty());
    clock.advance(Duration::from_millis(100));
    assert!(session.events().expect("held rest").is_empty());

    client.set_pointer(false, 1200, 400);
    assert_eq!(
        session.events().expect("released rest"),
        [BackendEvent::PointerEntered(WindowId::new(2))]
    );
}

#[test]
fn a_window_covered_by_another_app_is_not_entered() {
    let (client, session, clock) = hover_fixture();
    let cover = Rect::new(1000, 100, 400, 400).expect("cover");
    client.set_screen_windows(vec![
        ScreenWindow {
            pid: 999,
            frame: cover,
        },
        ScreenWindow {
            pid: 12345,
            frame: Rect::new(900, 0, 900, 1000).expect("right"),
        },
    ]);
    assert!(rest_at(&client, &session, &clock, (1200, 300)).is_empty());
}

#[test]
fn a_pressed_button_or_an_unlistable_screen_enters_nothing() {
    let (client, session, clock) = hover_fixture();
    client.set_pointer(true, 1200, 400);
    session.events().expect("move");
    clock.advance(Duration::from_millis(100));
    assert!(session.events().expect("drag").is_empty());

    let (client, session, clock) = {
        let client = Arc::new(MockAxClient::observable());
        client.add_window(make_test_window(
            WindowId::new(1),
            Rect::new(0, 0, 900, 1000).expect("tile"),
            true,
            true,
        ));
        let clock = Arc::new(FakeClock::new());
        let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
        session.events().expect("initial drain");
        (client, session, clock)
    };
    assert!(rest_at(&client, &session, &clock, (100, 100)).is_empty());
}

pub(crate) fn tick_until_listed(session: &MacOsAxSession<MockAxClient>, id: WindowId) {
    common::tick_until(session, |tick| {
        tick.snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.windows.iter().any(|w| w.window == id))
    });
}

/// An observed session with one window `A` (id 7) at (0,0) 900x1000 and its client.
pub(crate) fn drag_rig() -> (
    Arc<MockAxClient>,
    MacOsAxSession<MockAxClient>,
    Arc<FakeClock>,
    WindowId,
) {
    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(0, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");
    (client, session, clock, id)
}

pub(crate) fn dropped(events: &[BackendEvent]) -> Vec<WindowId> {
    events
        .iter()
        .filter_map(|e| match e {
            BackendEvent::WindowDropped { window, .. } => Some(*window),
            _ => None,
        })
        .collect()
}

#[test]
fn a_window_moved_while_the_press_started_elsewhere_is_not_held() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    // Mouse-down over the desktop, not over the window; something else moves the window.
    client.emit(AxNotification::LeftButtonDown(Some((2000, 2000))));
    client.set_pointer(true, 2000, 2000);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 1000).expect("moved"),
    ));
    session.events().expect("move");
    assert!(session.held_windows().is_empty());
    client.set_pointer(false, 2000, 2000);
    let released = session.events().expect("release");
    assert!(dropped(&released).is_empty(), "{released:?}");
}

/// Whether a window dragged under a press at `point` is held: the press grabbed it.
/// The rig window sits at (0, 0) and is 900x1000.
fn press_at_grabs(point: (i32, i32)) -> bool {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some(point)));
    client.set_pointer(true, point.0, point.1);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 1000).expect("moved"),
    ));
    session.events().expect("drag");
    session.held_windows() == HashSet::from([id])
}

/// The press grab slack is `GRAB_MARGIN` around the frame: inside at the margin, outside one
/// pixel past it, and the right/bottom edge is exclusive (`<`), so the last grabbing pixel is
/// `margin - 1` past.
#[test]
fn a_press_grabs_the_window_up_to_the_margin_on_every_side() {
    let (w, h) = (900, 1000);
    let (mid_x, mid_y) = (w / 2, h / 2);
    // Left: x0 - margin grabs, one pixel further does not.
    assert!(press_at_grabs((-GRAB_MARGIN, mid_y)));
    assert!(!press_at_grabs((-GRAB_MARGIN - 1, mid_y)));
    // Top: y0 - margin grabs, one pixel further does not.
    assert!(press_at_grabs((mid_x, -GRAB_MARGIN)));
    assert!(!press_at_grabs((mid_x, -GRAB_MARGIN - 1)));
    // Right: x0 + w + margin - 1 grabs, x0 + w + margin does not.
    assert!(press_at_grabs((w + GRAB_MARGIN - 1, mid_y)));
    assert!(!press_at_grabs((w + GRAB_MARGIN, mid_y)));
    // Bottom: y0 + h + margin - 1 grabs, y0 + h + margin does not.
    assert!(press_at_grabs((mid_x, h + GRAB_MARGIN - 1)));
    assert!(!press_at_grabs((mid_x, h + GRAB_MARGIN)));
}

/// The corners follow the same margin on both axes at once.
#[test]
fn a_press_grabs_the_window_at_the_margin_corners() {
    let (right, bottom) = (900 + GRAB_MARGIN - 1, 1000 + GRAB_MARGIN - 1);
    assert!(press_at_grabs((-GRAB_MARGIN, -GRAB_MARGIN)));
    assert!(!press_at_grabs((-GRAB_MARGIN - 1, -GRAB_MARGIN)));
    assert!(!press_at_grabs((-GRAB_MARGIN, -GRAB_MARGIN - 1)));
    assert!(press_at_grabs((right, bottom)));
    assert!(!press_at_grabs((right + 1, bottom)));
    assert!(!press_at_grabs((right, bottom + 1)));
}

/// A window whose AX read fails is not judged: it is held, so the conciliator neither corrects
/// nor gives up on the last known frame, and released once the read recovers.
#[test]
fn a_window_whose_ax_read_failed_is_held_until_the_read_recovers() {
    let (client, session, _, id) = drag_rig();
    assert!(session.held_windows().is_empty());

    client.set_window_read_failing(id, true);
    session.tick().expect("read fails");
    assert_eq!(session.held_windows(), HashSet::from([id]));

    client.set_window_read_failing(id, false);
    session.tick().expect("read recovers");
    assert!(session.held_windows().is_empty());
}

/// The windows a tick reports as read-failing for good.
pub(crate) fn unreadable_reports(session: &MacOsAxSession<MockAxClient>) -> Vec<String> {
    session
        .tick()
        .expect("tick")
        .failures
        .into_iter()
        .filter(|failure| failure.stage == ObservationStage::WindowRead)
        .map(|failure| failure.detail)
        .collect()
}

/// A read that fails for good cannot hold the window forever: past the hold limit the window
/// is judged on its last known state again, and the session reports it so the app can warn the
/// user (once per window, which the app owns). Not before the limit.
#[test]
fn a_window_whose_ax_read_never_recovers_is_released_and_reported() {
    let (client, session, clock, id) = drag_rig();
    let limit = STALE_HOLD_LIMIT;

    client.set_window_read_failing(id, true);
    assert!(unreadable_reports(&session).is_empty());
    assert_eq!(session.held_windows(), HashSet::from([id]));

    clock.advance(limit - Duration::from_millis(1));
    assert_eq!(session.held_windows(), HashSet::from([id]));
    assert!(unreadable_reports(&session).is_empty());

    clock.advance(Duration::from_millis(1));
    assert!(session.held_windows().is_empty());
    assert_eq!(unreadable_reports(&session), ["7"]);
    // Still unreadable: still reported, still released.
    clock.advance(limit);
    assert!(session.held_windows().is_empty());
    assert_eq!(unreadable_reports(&session), ["7"]);

    // A read that comes back forgets the report.
    client.set_window_read_failing(id, false);
    assert!(session.held_windows().is_empty());
    assert!(unreadable_reports(&session).is_empty());
}

/// The hold counts from the tick that first sees the read fail, and the release is reported by
/// ticks alone: an app that reconciles only on events never asks `held_windows` while the
/// window sits idle, and must still hear the release within one idle interval of the limit.
#[test]
fn a_failing_read_is_released_by_ticks_alone_within_the_limit() {
    let (client, session, clock, id) = drag_rig();
    let step = Duration::from_secs(1);

    client.set_window_read_failing(id, true);
    let mut elapsed = Duration::ZERO;
    let released_at = loop {
        if !unreadable_reports(&session).is_empty() {
            break elapsed;
        }
        assert!(elapsed <= STALE_HOLD_LIMIT * 2, "never released");
        clock.advance(step);
        elapsed += step;
    };
    assert!(
        released_at >= STALE_HOLD_LIMIT && released_at <= STALE_HOLD_LIMIT + step,
        "released after {released_at:?}"
    );
    assert!(session.held_windows().is_empty());
}

/// A read that recovers within the limit is never reported, and a later failure starts a
/// fresh count.
#[test]
fn a_window_whose_ax_read_recovers_in_time_is_not_reported() {
    let (client, session, clock, id) = drag_rig();

    client.set_window_read_failing(id, true);
    session.tick().expect("read fails");
    clock.advance(STALE_HOLD_LIMIT - Duration::from_secs(1));
    assert_eq!(session.held_windows(), HashSet::from([id]));

    client.set_window_read_failing(id, false);
    session.tick().expect("read recovers");
    assert!(session.held_windows().is_empty());

    client.set_window_read_failing(id, true);
    session.tick().expect("read fails again");
    clock.advance(STALE_HOLD_LIMIT - Duration::from_secs(1));
    assert_eq!(session.held_windows(), HashSet::from([id]));
    assert!(unreadable_reports(&session).is_empty());
}

#[test]
fn only_the_window_under_the_mouse_down_is_the_dragged_one() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, a) = drag_rig();
    let b = WindowId::new(8);
    client.add_window(make_test_window(
        b,
        Rect::new(1000, 0, 900, 1000).expect("b"),
        true,
        true,
    ));
    session.events().expect("b appears");
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.set_pointer(true, 100, 20);
    client.emit(AxNotification::WindowMoved(
        a,
        Rect::new(300, 200, 900, 1000).expect("a dragged"),
    ));
    // A second window moves under the same press: not the dragged one, and not a swap of it.
    client.emit(AxNotification::WindowMoved(
        b,
        Rect::new(1100, 100, 900, 1000).expect("b moved"),
    ));
    session.events().expect("drag");
    assert_eq!(session.held_windows(), HashSet::from([a]));
    client.emit(AxNotification::LeftButtonUp);
    client.set_pointer(false, 400, 220);
    let released = session.events().expect("release");
    assert_eq!(dropped(&released), vec![a]);
}

#[test]
fn a_move_reported_after_the_release_still_ends_the_drag() {
    use tessera_backend::DropTarget;
    use tessera_backend_macos::client::AxNotification;

    let (client, session, clock, id) = drag_rig();
    // A fast drag: the button is already up when AX reports the move.
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.set_pointer(false, 1500, 800);
    client.emit(AxNotification::LeftButtonUp);
    assert!(dropped(&session.events().expect("release")).is_empty());
    clock.advance(Duration::from_millis(100));
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(1200, 700, 900, 1000).expect("late move"),
    ));
    let events = session.events().expect("late move");
    assert!(events.contains(&BackendEvent::WindowDropped {
        window: id,
        target: DropTarget::Position { x: 1500, y: 800 },
    }));

    // Past the grace a lone move is nobody's drag.
    client.emit(AxNotification::LeftButtonDown(Some((1300, 720))));
    client.emit(AxNotification::LeftButtonUp);
    session.events().expect("second release");
    clock.advance(Duration::from_millis(400));
    session.events().expect("grace over");
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(0, 0, 900, 1000).expect("much later"),
    ));
    assert!(dropped(&session.events().expect("late")).is_empty());
}

#[cfg(unix)]
#[test]
fn a_mouse_up_wakes_the_loop() {
    use std::os::fd::AsFd;

    let (client, session, _, _) = drag_rig();
    let fd = session.wake_fd().expect("wake fd");
    let dup = fd.as_fd().try_clone_to_owned().expect("dup");
    let mut stream = std::os::unix::net::UnixStream::from(dup);
    stream.set_nonblocking(true).expect("nonblocking");
    session.events().expect("drain");
    let mut buf = [0_u8; 1];
    assert!(std::io::Read::read(&mut stream, &mut buf).is_err(), "quiet");

    client.emit(tessera_backend_macos::client::AxNotification::LeftButtonUp);
    assert_eq!(
        std::io::Read::read(&mut stream, &mut buf).expect("woken"),
        1
    );
}

/// A frame write is size, then position, then size again. Its first step reports the new
/// size at the old origin: a frame nobody asked for, but the write's own. With the button
/// down on the window (an edge drag ending as Tessera retiles) it is neither a mouse resize
/// nor a drag.
#[test]
fn intermediate_frame_of_own_write_is_not_external() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.set_pointer(true, 100, 20);
    let target = Rect::new(900, 0, 900, 500).expect("target");
    session.request(id, target).expect("request");
    client.emit(AxNotification::WindowResized(
        id,
        Rect::new(0, 0, 900, 500).expect("new size at the old origin"),
    ));
    client.emit(AxNotification::WindowMoved(id, target));
    let events = session.events().expect("own write");
    assert!(session.held_windows().is_empty(), "{events:?}");
    client.set_pointer(false, 100, 20);
    let released = session.events().expect("release");
    assert!(
        !events.iter().chain(&released).any(|e| matches!(
            e,
            BackendEvent::WindowResizedByMouse { .. } | BackendEvent::WindowDragged { .. }
        )),
        "{events:?} {released:?}"
    );
}

/// Once the write is settled and its deadline is over, a frame Tessera did not ask for under
/// a pressed button is the user's drag again.
#[test]
fn user_drag_after_own_write_settles_is_held() {
    use tessera_backend::timing::FRAME_SETTLE_TIMEOUT;
    use tessera_backend_macos::client::AxNotification;

    let (client, session, clock, id) = drag_rig();
    let target = Rect::new(900, 0, 900, 500).expect("target");
    session.request(id, target).expect("request");
    client.emit(AxNotification::WindowMoved(id, target));
    session.events().expect("own write");
    clock.advance(FRAME_SETTLE_TIMEOUT + Duration::from_millis(20));
    session.events().expect("settled");
    clock.advance(FRAME_SETTLE_TIMEOUT + Duration::from_millis(20));

    client.emit(AxNotification::LeftButtonDown(Some((950, 20))));
    client.set_pointer(true, 950, 20);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 500).expect("drag"),
    ));
    session.events().expect("drag");
    assert_eq!(session.held_windows(), HashSet::from([id]));
}

#[test]
fn only_a_tracked_click_surviving_the_drag_grace_is_reported() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, clock, id) = drag_rig();
    let click = BackendEvent::WindowClicked(id);
    for (press, (point, tracked, change, expected)) in (1..).zip([
        ((100, 20), false, None, false),
        ((100, 20), true, None, true),
        (
            (100, 20),
            true,
            Some(AxNotification::WindowMoved(
                id,
                Rect::new(10, 0, 900, 1000).unwrap(),
            )),
            false,
        ),
        (
            (909, 400),
            true,
            Some(AxNotification::WindowResized(
                id,
                Rect::new(10, 0, 800, 1000).unwrap(),
            )),
            false,
        ),
    ]) {
        client.emit(AxNotification::LeftButtonDown(Some(point)));
        if tracked {
            client.emit(hit_answer(press, id));
        }
        assert!(!session.events().unwrap().contains(&click));
        client.emit(AxNotification::LeftButtonUp);
        assert!(!session.events().unwrap().contains(&click));
        if let Some(change) = change {
            client.emit(change);
        }
        clock.advance(Duration::from_millis(400));
        assert_eq!(session.events().unwrap().contains(&click), expected);
        assert!(!session.events().unwrap().contains(&click));
    }
}

fn hit_answer(press: u64, id: WindowId) -> tessera_backend_macos::client::AxNotification {
    tessera_backend_macos::client::AxNotification::PressTarget(press, id)
}

#[test]
fn hit_after_release_uses_the_original_grace_deadline() {
    use tessera_backend_macos::client::AxNotification;
    use tessera_core::ops::LATE_MOVE_GRACE;

    let (client, session, clock, id) = drag_rig();
    let click = BackendEvent::WindowClicked(id);
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.emit(AxNotification::LeftButtonUp);
    assert!(!session.events().unwrap().contains(&click));
    clock.advance(LATE_MOVE_GRACE / 2);
    client.emit(hit_answer(1, id));
    assert!(!session.events().unwrap().contains(&click));
    clock.advance(LATE_MOVE_GRACE / 2);
    assert!(session.events().unwrap().contains(&click));
    assert!(!session.events().unwrap().contains(&click));
}

#[test]
fn older_hit_cannot_target_the_next_press() {
    use tessera_backend_macos::client::AxNotification;
    use tessera_core::ops::LATE_MOVE_GRACE;

    let (client, session, clock, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.emit(AxNotification::LeftButtonUp);
    session.events().unwrap();
    client.emit(AxNotification::LeftButtonDown(Some((110, 20))));
    client.emit(hit_answer(1, id));
    client.emit(AxNotification::LeftButtonUp);
    session.events().unwrap();
    clock.advance(LATE_MOVE_GRACE);
    assert!(
        !session
            .events()
            .unwrap()
            .contains(&BackendEvent::WindowClicked(id))
    );
}

#[test]
fn hit_at_deadline_cannot_revive_a_click_before_the_next_poll() {
    use tessera_backend_macos::client::AxNotification;
    use tessera_core::ops::LATE_MOVE_GRACE;

    let (client, session, clock, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.emit(AxNotification::LeftButtonUp);
    session.events().unwrap();
    clock.advance(LATE_MOVE_GRACE);
    client.emit(hit_answer(1, id));
    assert!(
        !session
            .events()
            .unwrap()
            .contains(&BackendEvent::WindowClicked(id))
    );
}

#[test]
fn timely_hit_before_release_does_not_turn_a_late_move_into_a_click() {
    use tessera_backend_macos::client::AxNotification;
    use tessera_core::ops::LATE_MOVE_GRACE;

    let (client, session, clock, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.emit(hit_answer(1, id));
    client.emit(AxNotification::LeftButtonUp);
    session.events().unwrap();
    clock.advance(LATE_MOVE_GRACE / 2);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(10, 0, 900, 1000).unwrap(),
    ));
    let events = session.events().unwrap();
    assert_eq!(dropped(&events), [id]);
    assert!(!events.contains(&BackendEvent::WindowClicked(id)));
}
