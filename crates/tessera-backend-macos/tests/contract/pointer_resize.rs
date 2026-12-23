// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::drag_hover::*;

#[test]
fn a_pointer_resize_reports_its_final_frame_at_the_release() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(0, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("initial drain");

    let resized = Rect::new(0, 0, 1100, 1000).expect("resized");
    client.set_pointer(true, 1100, 500);
    client.add_window(make_test_window(id, resized, true, true));
    client.emit(AxNotification::WindowResized(id, resized));
    let mut released = session.events().expect("resize");
    client.set_pointer(false, 1100, 500);
    released.extend(session.events().expect("release"));
    assert!(session.reports_mouse_resize());
    assert!(released.contains(&BackendEvent::WindowResizedByMouse {
        window: id,
        frame: resized
    }));
    assert!(
        !released
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowDropped { .. }))
    );
}

/// AX notifications can trail a live resize: the last one seen is not the frame the
/// window has when the button is released, and the report must carry the latter.
#[test]
fn a_pointer_resize_reports_the_frame_the_window_has_at_the_release() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(0, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("initial drain");

    let notified = Rect::new(0, 0, 1000, 1000).expect("last notified");
    let released_at = Rect::new(0, 0, 1100, 1000).expect("final");
    client.set_pointer(true, 1000, 500);
    client.emit(AxNotification::WindowResized(id, notified));
    session.events().expect("resize");
    client.add_window(make_test_window(id, released_at, true, true));
    client.set_pointer(false, 1100, 500);
    let released = session.events().expect("release");
    assert!(
        released.contains(&BackendEvent::WindowResizedByMouse {
            window: id,
            frame: released_at
        }),
        "{released:?}"
    );
}

/// A left-edge resize notifies a resize and then a move of the same size; read in one
/// batch, the trailing move must not turn the resize into a drop.
#[test]
fn a_resize_whose_last_notification_in_a_batch_is_a_move_is_still_a_resize() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((1, 500))));
    client.set_pointer(true, 1, 500);
    client.emit(AxNotification::WindowResized(
        id,
        Rect::new(0, 0, 1000, 1000).expect("resized"),
    ));
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(-100, 0, 1000, 1000).expect("moved"),
    ));
    let mut released = session.events().expect("drag");
    client.add_window(make_test_window(
        id,
        Rect::new(-100, 0, 1000, 1000).expect("final"),
        true,
        true,
    ));
    client.set_pointer(false, -100, 500);
    released.extend(session.events().expect("release"));
    assert!(dropped(&released).is_empty(), "{released:?}");
    assert!(
        released
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. })),
        "{released:?}"
    );
}

/// The neighbours follow a resize while the button is still down: every change of the
/// held window's frame is reported at once, and the release reports the final frame again
/// so the window, left alone during the drag, is re-tiled.
#[test]
fn a_pointer_resize_is_reported_live_while_the_button_is_down() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((900, 500))));
    client.set_pointer(true, 1000, 500);
    let first = Rect::new(0, 0, 1000, 1000).expect("first");
    client.emit(AxNotification::WindowResized(id, first));
    let live = session.events().expect("first tick");
    assert!(
        live.contains(&BackendEvent::WindowResizedByMouse {
            window: id,
            frame: first
        }),
        "{live:?}"
    );
    // Nothing changed: nothing more is reported.
    let quiet = session.events().expect("quiet tick");
    assert!(
        !quiet
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. })),
        "{quiet:?}"
    );
    let second = Rect::new(0, 0, 1100, 1000).expect("second");
    client.emit(AxNotification::WindowResized(id, second));
    let live = session.events().expect("second tick");
    assert!(
        live.contains(&BackendEvent::WindowResizedByMouse {
            window: id,
            frame: second
        }),
        "{live:?}"
    );
    // The release reports the final frame even when it was already reported live.
    client.add_window(make_test_window(id, second, true, true));
    client.emit(AxNotification::LeftButtonUp);
    client.set_pointer(false, 1100, 500);
    let released = session.events().expect("release");
    assert!(
        released.contains(&BackendEvent::WindowResizedByMouse {
            window: id,
            frame: second
        }),
        "{released:?}"
    );
}

/// A move is not a resize: nothing is reported until the drop.
#[test]
fn a_pointer_move_reports_nothing_live() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    client.emit(AxNotification::LeftButtonDown(Some((100, 20))));
    client.set_pointer(true, 400, 220);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(300, 200, 900, 1000).expect("moved"),
    ));
    let live = session.events().expect("drag");
    assert!(
        !live
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. })),
        "{live:?}"
    );
}

/// A resize whose press came from the mouse-down notification stays held through every frame,
/// even while the polled button state reads up, and its end is reported once, at the mouse-up
/// notification.
#[test]
fn a_notified_pointer_resize_is_held_until_the_mouse_up() {
    use tessera_backend::SessionDriver;
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    client.add_window(make_test_window(
        id,
        Rect::new(0, 0, 900, 1000).expect("tile"),
        true,
        true,
    ));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("initial drain");

    client.set_pointer(false, 899, 500);
    client.emit(AxNotification::LeftButtonDown(Some((899, 500))));
    let mut frame = Rect::new(0, 0, 900, 1000).expect("tile");
    for width in [950, 1000, 1050, 1100] {
        frame = Rect::new(0, 0, width, 1000).expect("resized");
        client.add_window(make_test_window(id, frame, true, true));
        client.emit(AxNotification::WindowResized(id, frame));
        session.events().expect("live resize");
        assert!(
            session.held_windows().contains(&id),
            "held at width {width}"
        );
    }
    session.events().expect("idle tick");
    assert!(
        session.held_windows().contains(&id),
        "a tick with nothing new keeps the drag"
    );

    client.emit(AxNotification::LeftButtonUp);
    let released = session.events().expect("release");
    assert_eq!(
        released
            .iter()
            .filter(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. }))
            .collect::<Vec<_>>(),
        [&BackendEvent::WindowResizedByMouse { window: id, frame }]
    );
    assert!(!session.held_windows().contains(&id));
    assert!(
        !session
            .events()
            .expect("after")
            .iter()
            .any(|e| matches!(e, BackendEvent::WindowResizedByMouse { .. })),
        "reported once"
    );
}

/// A double click on the title bar zooms the window while the button is down. The frame change
/// is reported, so the window goes back to its tile, but no edge was dragged.
#[test]
fn a_zoom_by_a_title_bar_double_click_is_no_pointer_resize() {
    use tessera_backend_macos::client::AxNotification;

    let client = Arc::new(MockAxClient::observable());
    let id = WindowId::new(7);
    let tile = Rect::new(0, 0, 900, 1000).expect("tile");
    client.add_window(make_test_window(id, tile, true, true));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    session.events().expect("initial drain");

    client.set_pointer(true, 450, 14);
    client.emit(AxNotification::WindowMoved(id, tile));
    client.emit(AxNotification::LeftButtonDown(Some((450, 14))));
    let zoomed = Rect::new(0, 0, 1920, 1055).expect("zoomed");
    client.add_window(make_test_window(id, zoomed, true, true));
    client.emit(AxNotification::WindowResized(id, zoomed));
    let mut heard = session.events().expect("zoom");
    client.set_pointer(false, 450, 14);
    client.emit(AxNotification::LeftButtonUp);
    heard.extend(session.events().expect("release"));
    clock.advance(tessera_core::ops::LATE_MOVE_GRACE);
    heard.extend(session.events().expect("after the grace"));

    assert!(heard.contains(&BackendEvent::WindowFrameChanged {
        window: id,
        frame: zoomed
    }));
    assert!(
        !heard.iter().any(|event| matches!(
            event,
            BackendEvent::WindowResizedByMouse { .. } | BackendEvent::WindowDropped { .. }
        )),
        "{heard:?}"
    );
}
