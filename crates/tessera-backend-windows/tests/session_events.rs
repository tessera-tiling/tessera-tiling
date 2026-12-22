// SPDX-License-Identifier: GPL-3.0-or-later
//! The event intake of the session: drags, drops, lost queues and shell restarts.

use std::collections::HashSet;
use std::sync::Arc;

use tessera_backend::{BackendEvent, DropTarget, SessionDriver, SessionInvalidation};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Point;

use tessera_backend_windows::WindowsUser32Session;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::types::{
    Hwnd, MonitorInfoRecord, RawRect, Win32WindowRecord, WinEvent,
};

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
        identity: None,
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
