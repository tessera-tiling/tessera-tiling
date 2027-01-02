// SPDX-License-Identifier: GPL-3.0-or-later
//! The event intake of the session: drags, drops, lost queues and shell restarts.

use std::collections::HashSet;
use std::sync::Arc;

use tessera_backend::{BackendEvent, DropTarget, SessionDriver, SessionInvalidation};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Point;

use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::types::{
    Hwnd, MonitorInfoRecord, RawRect, Win32WindowRecord, WinEvent,
};
use tessera_backend_windows::{Win32Client, WindowsUser32Session};

const HWND: Hwnd = Hwnd::new(7);

fn session_with_window() -> (Arc<FakeWin32Client>, WindowsUser32Session<FakeWin32Client>) {
    let client = Arc::new(FakeWin32Client::new());
    let rect = RawRect::new(10, 20, 410, 320);
    client.insert_window(Win32WindowRecord {
        hwnd: HWND,
        title: "App".into(),
        class_name: "AppClass".into(),
        process_id: 7000,
        is_visible: true,
        is_minimized: false,
        is_maximized: false,
        window_rect: rect,
        extended_frame_bounds: rect,
        desktop_id: tessera_core::observed::Observed::Known(None),
        monitor_id: 1,
    });
    client.insert_monitor(MonitorInfoRecord {
        edid: None,
        monitor_id: 1,
        name: "M".into(),
        friendly_name: None,
        monitor_rect: RawRect::new(0, 0, 1920, 1080),
        work_area: RawRect::new(0, 0, 1920, 1080),
        is_primary: true,
        dpi_x: 96,
        dpi_y: 96,
        size_mm: None,
    });
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));
    (client, session)
}

#[test]
fn a_drag_reports_motion_and_drop_position_then_releases_the_window() {
    let (client, session) = session_with_window();
    client.set_cursor(Point::new(300, 250));
    client.push_event(WinEvent::DragStarted(HWND));
    client.push_event(WinEvent::Moved(HWND));
    let during = session.events().expect("events");
    assert_eq!(session.held_windows(), HashSet::from([HWND.to_window_id()]));
    assert!(during.iter().any(|event| matches!(event, BackendEvent::WindowDragged { window, .. } if *window == HWND.to_window_id())), "{during:?}");
    client.push_event(WinEvent::DragEnded(HWND));
    let after = session.events().expect("events");
    assert!(session.held_windows().is_empty());
    assert!(after.iter().any(|event| matches!(event, BackendEvent::WindowDropped { window, target: DropTarget::Position { x: 300, y: 250 } } if *window == HWND.to_window_id())), "{after:?}");
}

#[test]
fn a_move_without_drag_remains_a_frame_change_and_unreadable_pointer_makes_drop_unknown() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Moved(HWND));
    assert!(session.events().unwrap().iter().any(|event| matches!(event, BackendEvent::WindowFrameChanged { window, .. } if *window == HWND.to_window_id())));
    client.set_cursor(Point::new(-1, -1));
    client.push_event(WinEvent::DragStarted(HWND));
    client.push_event(WinEvent::DragEnded(HWND));
    assert!(session.events().unwrap().iter().any(|event| matches!(event, BackendEvent::WindowDropped { window, target: DropTarget::Unknown } if *window == HWND.to_window_id())));
}

#[test]
fn a_destroyed_window_or_a_lost_queue_releases_the_drag() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::DragStarted(HWND));
    client.push_event(WinEvent::DragStarted(Hwnd::new(8)));
    session.events().expect("events");
    assert_eq!(session.held_windows().len(), 2);

    client.push_event(WinEvent::Destroyed(HWND));
    session.events().expect("events");
    assert_eq!(
        session.held_windows(),
        HashSet::from([Hwnd::new(8).to_window_id()])
    );

    client.push_event(WinEvent::Lost);
    session.events().expect("events");
    assert!(session.held_windows().is_empty());
}

#[test]
fn new_session_uses_core_initial_epoch() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Lost);
    let drained = session.events().expect("events");
    assert!(
        drained.iter().any(|event| matches!(event, BackendEvent::SessionInvalidated { epoch, .. } if *epoch == tessera_core::handle::SessionEpoch::initial())),
        "{drained:?}"
    );
}

#[test]
fn a_shell_restart_starts_a_new_epoch_and_leads_the_drain() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Moved(HWND));
    client.push_event(WinEvent::ShellRestarted);
    client.push_event(WinEvent::Uncloaked(HWND));
    let drained = session.events().expect("events");
    let restarted = tessera_core::handle::SessionEpoch::initial()
        .next_after(0)
        .expect("the next epoch");
    // What the old shell queued is dropped; the restart leads and the epoch moved.
    assert_eq!(
        drained,
        vec![
            BackendEvent::SessionInvalidated {
                epoch: restarted,
                reason: SessionInvalidation::SessionRestarted,
            },
            BackendEvent::WindowAppeared(HWND.to_window_id()),
        ]
    );
}

#[test]
fn cloaked_window_maps_to_disappear() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Cloaked(HWND));
    assert_eq!(
        session.events().expect("events"),
        vec![BackendEvent::WindowDisappeared(HWND.to_window_id())]
    );
}

#[test]
fn uncloaked_window_maps_to_appear() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Uncloaked(HWND));
    assert_eq!(
        session.events().expect("events"),
        vec![BackendEvent::WindowAppeared(HWND.to_window_id())]
    );
}

#[test]
fn lost_event_maps_to_session_lost() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::Lost);
    let events = session.events().expect("events");
    assert!(
        matches!(
            events.as_slice(),
            [BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::EventLoss,
                ..
            }]
        ),
        "{events:?}"
    );
}

fn started() -> (Arc<FakeWin32Client>, WindowsUser32Session<FakeWin32Client>) {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::DragStarted(HWND));
    assert!(session.events().unwrap().is_empty());
    (client, session)
}

fn motion(client: &FakeWin32Client, rect: RawRect) {
    client.set_window_pos(HWND, rect).unwrap();
    client.push_event(WinEvent::Moved(HWND));
}

#[test]
fn mouse_resize_is_available_in_preferences() {
    assert!(session_with_window().1.reports_mouse_resize());
}

#[test]
fn both_edges_resize_live_and_release_without_a_drop() {
    for rect in [
        RawRect::new(110, 20, 410, 320),
        RawRect::new(10, 20, 310, 320),
    ] {
        let (client, session) = started();
        motion(&client, rect);
        let during = session.events().unwrap();
        assert!(
            matches!(during.as_slice(), [BackendEvent::WindowResizedByMouse { window, frame }]
            if *window == HWND.to_window_id() && frame.x() == rect.left && frame.width() == 300),
            "{during:?}"
        );
        assert!(session.held_windows().contains(&HWND.to_window_id()));
        // Returning through the starting size must not turn the resize into a drop.
        motion(&client, RawRect::new(10, 20, 410, 320));
        assert!(matches!(
            session.events().unwrap().as_slice(),
            [BackendEvent::WindowResizedByMouse { .. }]
        ));
        client.push_event(WinEvent::DragEnded(HWND));
        assert!(
            matches!(session.events().unwrap().as_slice(), [BackendEvent::WindowResizedByMouse { frame, .. }] if frame.width() == 400)
        );
        assert!(session.held_windows().is_empty());
    }
}

#[test]
fn moving_then_snapping_at_release_is_still_a_drop() {
    let (client, session) = started();
    motion(&client, RawRect::new(110, 120, 510, 420));
    assert!(matches!(
        session.events().unwrap().as_slice(),
        [BackendEvent::WindowDragged { .. }]
    ));
    motion(&client, RawRect::new(0, 0, 960, 1080));
    client.push_event(WinEvent::DragEnded(HWND));
    let released = session.events().unwrap();
    assert!(
        released
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowDropped { .. }))
    );
    assert!(
        !released
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. }))
    );
}

/// Windows gives a maximized or snapped window its earlier size back while the button is down.
#[test]
fn a_window_restored_by_a_title_bar_drag_is_dropped_and_not_resized() {
    for start in [
        RawRect::new(0, 0, 1920, 1080),
        RawRect::new(0, 0, 960, 1080),
    ] {
        let (client, session) = session_with_window();
        client.set_window_pos(HWND, start).unwrap();
        client.push_event(WinEvent::DragStarted(HWND));
        assert!(session.events().unwrap().is_empty());
        assert!(client.mouse_button_down());
        for (left, top) in [(100, 5), (500, 200), (0, 0)] {
            motion(&client, RawRect::new(left, top, left + 800, top + 600));
            let during = session.events().unwrap();
            assert!(
                matches!(during.as_slice(), [BackendEvent::WindowDragged { .. }]),
                "{start:?} at {left},{top}: {during:?}"
            );
        }
        client.push_event(WinEvent::DragEnded(HWND));
        let released = session.events().unwrap();
        assert!(
            matches!(released.as_slice(), [BackendEvent::WindowDropped { .. }]),
            "{start:?}: {released:?}"
        );
    }
}

#[test]
fn dpi_change_during_a_move_is_not_a_resize() {
    let (client, session) = started();
    let bounds = RawRect::new(1920, 0, 4800, 1620);
    client.insert_monitor(MonitorInfoRecord {
        monitor_id: 2,
        name: "Second".into(),
        monitor_rect: bounds,
        work_area: bounds,
        is_primary: false,
        dpi_x: 144,
        dpi_y: 144,
        friendly_name: None,
        edid: None,
        size_mm: None,
    });
    client.push_event(WinEvent::DisplayChanged);
    session.events().unwrap();
    // The application rounds its suggested 600 x 450 size to a character grid.
    motion(&client, RawRect::new(2000, 120, 2620, 570));
    assert!(matches!(
        session.events().unwrap().as_slice(),
        [BackendEvent::WindowDragged { .. }]
    ));
    client.push_event(WinEvent::DragEnded(HWND));
    assert!(matches!(
        session.events().unwrap().as_slice(),
        [BackendEvent::WindowDropped { .. }]
    ));
}

#[test]
fn minimize_or_close_cancels_a_resize_even_without_a_release() {
    for event in [WinEvent::StateChanged(HWND), WinEvent::Destroyed(HWND)] {
        let (client, session) = started();
        motion(&client, RawRect::new(10, 20, 310, 320));
        session.events().unwrap();
        if event == WinEvent::StateChanged(HWND) {
            client.show_window_minimize(HWND).unwrap();
        }
        client.push_event(event);
        session.events().unwrap();
        assert!(session.held_windows().is_empty(), "{event:?}");
        client.push_event(WinEvent::DragEnded(HWND));
        assert!(session.events().unwrap().is_empty());
    }
}

#[test]
fn hook_frame_survives_start_and_motion_drained_together() {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::DragStartedAt(
        HWND,
        RawRect::new(10, 20, 410, 320),
        None,
    ));
    motion(&client, RawRect::new(10, 20, 310, 320));
    assert!(
        matches!(session.events().unwrap().as_slice(), [BackendEvent::WindowResizedByMouse { frame, .. }] if frame.width() == 300)
    );
    client
        .set_window_pos(HWND, RawRect::new(10, 20, 290, 320))
        .unwrap();
    client.push_event(WinEvent::DragEnded(HWND));
    assert!(
        matches!(session.events().unwrap().as_slice(), [BackendEvent::WindowResizedByMouse { frame, .. }] if frame.width() == 280)
    );
}

fn completed_gesture(pointer: Option<Point>, end: RawRect) -> Vec<BackendEvent> {
    let (client, session) = session_with_window();
    client.push_event(WinEvent::DragStartedAt(
        HWND,
        RawRect::new(10, 20, 410, 320),
        pointer,
    ));
    motion(&client, end);
    client.push_event(WinEvent::DragEnded(HWND));
    assert!(!client.mouse_button_down());
    let events = session.events().unwrap();
    assert!(session.held_windows().is_empty());
    events
}

#[test]
fn the_same_logical_pull_at_two_dpis_depends_on_the_pressed_edge() {
    use tessera_core::geometry::Rect;

    let run = |dpi: i32, border: bool| {
        let (client, session) = session_with_window();
        let physical = |logical| logical * dpi / 96;
        let raw = |left, top, right, bottom| {
            RawRect::new(
                physical(left),
                physical(top),
                physical(right),
                physical(bottom),
            )
        };
        {
            let monitor = &mut client.monitors.lock().unwrap()[0];
            monitor.dpi_x = dpi as u32;
            monitor.dpi_y = dpi as u32;
        }
        let start = raw(10, 20, 410, 320);
        let end = raw(110, 20, 410, 320);
        let pointer = Point::new(physical(if border { 10 } else { 200 }), physical(150));
        client.set_window_pos(HWND, start).unwrap();
        client.set_cursor(pointer);
        client.push_event(WinEvent::DragStartedAt(HWND, start, Some(pointer)));
        motion(&client, end);
        client.push_event(WinEvent::DragEnded(HWND));
        assert!(
            !client.mouse_button_down(),
            "the whole gesture precedes the drain"
        );
        session.events().unwrap()
    };

    for border in [false, true] {
        let events = run(96, border);
        assert_eq!(events, run(144, border));
        let window = HWND.to_window_id();
        let frame = Rect::new(110, 20, 300, 300).unwrap();
        if border {
            assert_eq!(
                events,
                [BackendEvent::WindowResizedByMouse { window, frame }; 2]
            );
        } else {
            assert_eq!(
                events,
                [
                    BackendEvent::WindowDragged { window, frame },
                    BackendEvent::WindowDropped {
                        window,
                        target: DropTarget::Position { x: 200, y: 150 }
                    },
                ]
            );
        }
    }
}

#[test]
fn quick_edge_pull_reports_the_final_resize_in_one_drain() {
    for (pointer, end) in [
        (Point::new(6, 150), RawRect::new(110, 20, 410, 320)),
        (Point::new(10, 150), RawRect::new(110, 20, 410, 320)),
        (Point::new(409, 150), RawRect::new(10, 20, 310, 320)),
        (Point::new(414, 150), RawRect::new(10, 20, 310, 320)),
        (Point::new(200, 319), RawRect::new(10, 20, 410, 220)),
    ] {
        let events = completed_gesture(Some(pointer), end);
        assert!(!events.is_empty());
        assert!(
            events.iter().all(|event| matches!(event,
                BackendEvent::WindowResizedByMouse { window, frame }
                    if *window == HWND.to_window_id() && frame.x() == end.left
                        && frame.y() == end.top && frame.width() == end.right.abs_diff(end.left)
                        && frame.height() == end.bottom.abs_diff(end.top)
            )),
            "{pointer:?}: {events:?}"
        );
    }
}

#[test]
fn quick_title_bar_snap_stays_a_drop_in_one_drain() {
    for pointer in [Some(Point::new(200, 35)), Some(Point::new(200, 20)), None] {
        let events = completed_gesture(pointer, RawRect::new(0, 0, 960, 1080));
        assert!(
            matches!(events.last(), Some(BackendEvent::WindowDropped { window, .. })
            if *window == HWND.to_window_id()),
            "{pointer:?}: {events:?}"
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. }))
        );
    }
}

#[test]
fn border_release_without_motion_still_requires_a_changed_size() {
    for width in [300, 400] {
        let (client, session) = session_with_window();
        client.push_event(WinEvent::DragStartedAt(
            HWND,
            RawRect::new(10, 20, 410, 320),
            Some(Point::new(410, 150)),
        ));
        client
            .set_window_pos(HWND, RawRect::new(10, 20, 10 + width, 320))
            .unwrap();
        client.push_event(WinEvent::DragEnded(HWND));
        let events = session.events().unwrap();
        if width == 300 {
            assert!(
                matches!(events.as_slice(), [BackendEvent::WindowResizedByMouse { frame, .. }] if frame.width() == 300)
            );
        } else {
            assert!(matches!(
                events.as_slice(),
                [BackendEvent::WindowDropped { .. }]
            ));
        }
        assert!(session.held_windows().is_empty());
    }
}
