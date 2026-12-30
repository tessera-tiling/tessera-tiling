// SPDX-License-Identifier: GPL-3.0-or-later
//! The settle of requests in flight, through the same scripted X server:
//! one window that cannot be read while its frame settles never costs the
//! others their outcome, and a property change of the window never costs its
//! own.

use crate::scripted_x::*;
use tessera_backend_x11::client::controller::XSession;

#[test]
fn a_held_button_does_not_send_an_x11_warp_request() {
    use tessera_backend::facets::WindowFocusRequest;

    let script = Script {
        pointer_mask: 1 << 8,
        window_manager: true,
        ..Script::default()
    };
    let (session, _, server, thread) = clocked_session(script);
    let window = WindowId::new(0x0060_0005);
    session.focus(window).expect("focus request");
    session.warp_pointer(window).expect("warp request");
    let server = server.lock().expect("server");
    assert_eq!(
        server.log.iter().filter(|&&op| op == X_SEND_EVENT).count(),
        1
    );
    assert_eq!(
        server
            .log
            .iter()
            .filter(|&&op| op == X_WARP_POINTER)
            .count(),
        0
    );
    drop(server);
    drop(session);
    thread.join().expect("scripted server");
}
#[test]
fn an_ewmh_property_read_requests_the_neutral_payload_limit() {
    let (session, _, server, thread) = clocked_session(Script::default());
    tessera_backend_x11::xfwm4::ewmh::read_property(
        &session.connection,
        ROOT,
        session.atoms.net_wm_state,
    )
    .expect("property read");
    assert_eq!(
        server.lock().unwrap().property_lengths.last(),
        Some(&u32::try_from(tessera_backend::limits::MAX_PROPERTY_PAYLOAD_BYTES / 4).unwrap())
    );
    drop(session);
    thread.join().expect("scripted server");
}
#[test]
fn a_decoration_restore_reads_frame_extents_once_and_keeps_missing_or_zero_frames_partial() {
    use tessera_backend::{DecorationFacet, OperationResult};

    let (session, _, server, thread) = clocked_session(Script::default());
    let window = 0x0060_0005_u32;
    let id = WindowId::new(u64::from(window));
    let motif = session.atoms.motif_wm_hints;
    {
        let mut server = server.lock().unwrap();
        server
            .script
            .properties
            .insert((ROOT, "_NET_CLIENT_LIST".to_owned()), vec![window]);
        server.script.properties.insert(
            (window, "_TESSERA_SAVED_MOTIF_WM_HINTS".to_owned()),
            vec![1, motif, 0, 0, 0, 0, 0],
        );
        server
            .script
            .properties
            .insert((window, "_MOTIF_WM_HINTS".to_owned()), vec![2, 0, 0, 0, 0]);
    }

    for extents in [None, Some(vec![0, 0, 0, 0])] {
        let mut guard = server.lock().unwrap();
        if let Some(extents) = extents {
            guard
                .script
                .properties
                .insert((window, "_NET_FRAME_EXTENTS".to_owned()), extents);
        } else {
            guard
                .script
                .properties
                .remove(&(window, "_NET_FRAME_EXTENTS".to_owned()));
        }
        guard.property_reads.clear();
        drop(guard);

        let results = session.restore_all(&[id]);
        assert!(
            matches!(
                results.as_slice(),
                [Ok(OperationResult::Partial { observed: None, .. })]
            ),
            "unexpected restore result: {results:?}"
        );
        let server = server.lock().unwrap();
        assert_eq!(
            server
                .property_reads
                .iter()
                .filter(|&&(read_window, atom)| {
                    read_window == window && atom == session.atoms.net_frame_extents
                })
                .count(),
            1
        );
    }
    drop(session);
    thread.join().expect("scripted server");
}

#[test]
fn the_x11_session_advertises_mouse_resize_events() {
    let (session, _, _, thread) = clocked_session(Script::default());
    assert!(session.reports_mouse_resize());
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_window_gone_while_its_frame_settles_does_not_cost_the_others_their_outcome() {
    let (gone, kept) = (0x0060_0005_u32, 0x0060_0006_u32);
    let (session, clock, server, thread) = clocked_session(Script::default());
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    {
        let mut inner = session.inner.borrow_mut();
        for window in [gone, kept] {
            let pending = inner
                .controller
                .submit(
                    XSession {
                        connection: &session.connection,
                        root: ROOT,
                        atoms: &session.atoms,
                    },
                    window,
                    WindowId::new(u64::from(window)),
                    target,
                    clock.now(),
                )
                .expect("the request is sent");
            assert!(pending.is_none(), "the request awaits the window manager");
        }
    }
    // One client is destroyed before the window manager answered; the other
    // never moves, so its settle deadline reports it.
    server.lock().unwrap().script.gone.insert(gone);
    clock.advance(
        tessera_backend_x11::session_internals::SETTLE_DEADLINE
            + std::time::Duration::from_millis(20),
    );

    let settled = session
        .inner
        .borrow_mut()
        .controller
        .settle(&session.connection, ROOT, &session.atoms, clock.now())
        .expect("a vanished window is not a settle failure");

    let windows: Vec<WindowId> = settled.iter().map(|outcome| outcome.window).collect();
    assert_eq!(windows, vec![WindowId::new(u64::from(kept))]);
    let inner = session.inner.borrow();
    assert!(
        !inner.controller.is_pending(WindowId::new(u64::from(gone))),
        "the vanished window's request is forgotten"
    );
    drop(inner);
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_malformed_frame_read_while_settling_does_not_cost_the_others_their_outcome() {
    let (malformed, kept) = (0x0060_0007_u32, 0x0060_0008_u32);
    let (session, clock, server, thread) = clocked_session(Script::default());
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    {
        let mut inner = session.inner.borrow_mut();
        for window in [malformed, kept] {
            inner
                .controller
                .submit(
                    XSession {
                        connection: &session.connection,
                        root: ROOT,
                        atoms: &session.atoms,
                    },
                    window,
                    WindowId::new(u64::from(window)),
                    target,
                    clock.now(),
                )
                .expect("the request is sent");
        }
    }
    // The client rewrites its extents with two items instead of four.
    server
        .lock()
        .unwrap()
        .script
        .properties
        .insert((malformed, "_NET_FRAME_EXTENTS".to_owned()), vec![1, 2]);
    clock.advance(
        tessera_backend_x11::session_internals::SETTLE_DEADLINE
            + std::time::Duration::from_millis(20),
    );

    let settled = session
        .inner
        .borrow_mut()
        .controller
        .settle(&session.connection, ROOT, &session.atoms, clock.now())
        .expect("a malformed read is not a settle failure");

    let windows: Vec<WindowId> = settled.iter().map(|outcome| outcome.window).collect();
    assert_eq!(windows, vec![WindowId::new(u64::from(kept))]);
    assert!(
        !session
            .inner
            .borrow()
            .controller
            .is_pending(WindowId::new(u64::from(malformed))),
        "the unreadable window's request is forgotten"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// A frame read the server refuses with a refusal other than `BadWindow` is
/// not a vanished window: the settle reports it instead of losing the
/// request in flight.
#[test]
fn a_refused_frame_read_while_settling_is_reported() {
    let window = 0x0060_000f_u32;
    let (session, clock, server, thread) = clocked_session(Script::default());
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    {
        let mut inner = session.inner.borrow_mut();
        inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                WindowId::new(u64::from(window)),
                target,
                clock.now(),
            )
            .expect("the request is sent");
    }
    // The server refuses the property read of that client: the window is
    // there, the read failed.
    server.lock().unwrap().script.refused.insert(window);
    clock.advance(
        tessera_backend_x11::session_internals::SETTLE_DEADLINE
            + std::time::Duration::from_millis(20),
    );

    let settled = session.inner.borrow_mut().controller.settle(
        &session.connection,
        ROOT,
        &session.atoms,
        clock.now(),
    );
    assert!(
        matches!(settled, Err(tessera_backend::BackendError::Protocol { .. })),
        "{settled:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// The drain decodes a client's `PropertyNotify` before it settles. xfwm4
/// sends one when it handles the unmaximize of a tile (`_NET_WM_STATE`), so
/// the notification lands between the submit and the settle. It invalidates
/// the remembered rejection only: the request in flight is still answered.
#[test]
fn a_property_change_while_a_request_is_in_flight_does_not_cost_its_outcome() {
    let window = 0x0060_000a_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is sent");
        assert!(immediate.is_none(), "the request awaits the window manager");
    }
    // The window never moves, so the settle deadline reports it.
    clock.advance(
        tessera_backend_x11::session_internals::SETTLE_DEADLINE
            + std::time::Duration::from_millis(20),
    );

    let events = drain(
        &session,
        &server,
        vec![EventSpec::Property(window, "_NET_WM_STATE")],
    );

    let answers: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) if outcome.window == id => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(answers.len(), 1, "the request is answered once: {events:?}");
    assert_eq!(answers[0].requested, target);
    assert_eq!(answers[0].status, GeometryStatus::Rejected);
    assert!(
        !session.inner.borrow().controller.is_pending(id),
        "the answered request is no longer in flight"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// When a geometry request is rejected by the window manager, an identical
/// follow-up submit is suppressed to avoid redundant round trips. A client
/// `PropertyNotify` (e.g. unmaximize) invalidates that memory via
/// `forget_rejection`, allowing the identical request to be submitted again.
#[test]
fn a_property_change_clears_the_remembered_rejection_for_resubmission() {
    let window = 0x0060_000d_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();

    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is sent");
        assert!(immediate.is_none());
    }

    // Let the request reach its settle deadline and settle to Rejected.
    clock.advance(
        tessera_backend_x11::session_internals::SETTLE_DEADLINE
            + std::time::Duration::from_millis(20),
    );
    let settled = session
        .inner
        .borrow_mut()
        .controller
        .settle(&session.connection, ROOT, &session.atoms, clock.now())
        .expect("settle");
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].status, GeometryStatus::Rejected);

    // Immediate identical resubmit is suppressed.
    {
        let mut inner = session.inner.borrow_mut();
        let suppressed = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("resubmit");
        assert_eq!(
            suppressed.map(|outcome| outcome.status),
            Some(GeometryStatus::Suppressed),
            "identical resubmit must be suppressed while rejection is remembered"
        );
    }

    // A PropertyNotify arrives (e.g. client handles unmaximize).
    let _ = drain(
        &session,
        &server,
        vec![EventSpec::Property(window, "_NET_WM_STATE")],
    );

    // After the property change, the rejection is forgotten: identical request can be sent again.
    {
        let mut inner = session.inner.borrow_mut();
        let resubmit = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("resubmit after property change");
        assert!(
            resubmit.is_none(),
            "after PropertyNotify, the request must be in flight again (not suppressed): got {resubmit:?}"
        );
        assert!(
            inner.controller.is_pending(id),
            "the request is pending again"
        );
    }
    drop(session);
    thread.join().expect("the scripted server");
}

/// P5: A frame request for a CSD window that just left fullscreen is held because
/// its extents read as zero. When the client republishes its extents (via `PropertyNotify`
/// of `_GTK_FRAME_EXTENTS`), the hold is released. If the restored geometry already
/// matches the requested tile, `settle` emits exactly one `GeometryReconciled` with
/// `Applied` status and clears the pending state.
#[test]
fn a_held_csd_request_that_becomes_satisfied_on_extents_change_emits_applied_completion() {
    let window = 0x0060_000e_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    // Fake server reports 400x300 at origin (0,0).
    // When extents are [20; 4], frame_of(400x300 at 0,0) = (20, 20, 360, 260).
    // So the target that is satisfied once extents become [20; 4] is (20, 20, 360, 260):
    let target = tessera_core::geometry::Rect::new(20, 20, 360, 260).unwrap();
    script
        .properties
        .insert((window, "_GTK_FRAME_EXTENTS".to_owned()), vec![0, 0, 0, 0]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);

    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        // Mark that window just left fullscreen:
        inner.controller.on_left_fullscreen(id, clock.now());

        // Submit: must be held (returns Ok(None)) and recorded as pending/held:
        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is processed");
        assert!(
            immediate.is_none(),
            "request must be held, awaiting extents"
        );
        assert!(
            inner.controller.is_pending(id),
            "window must report is_pending while held"
        );
        assert!(
            inner.controller.is_held(id),
            "window must report is_held while held"
        );
        assert!(
            !server.lock().unwrap().log.contains(&X_SEND_EVENT),
            "the held request must not be sent to the server prematurely before extents republish"
        );
    }

    // A PropertyNotify of _NET_FRAME_EXTENTS can arrive before _GTK_FRAME_EXTENTS.
    // The controller must revalidate shape and keep holding because client extents are still zero.
    let events_net = drain(
        &session,
        &server,
        vec![EventSpec::Property(window, "_NET_FRAME_EXTENTS")],
    );
    assert!(
        events_net
            .iter()
            .all(|e| !matches!(e, BackendEvent::GeometryReconciled(_))),
        "must not release held request on _NET_FRAME_EXTENTS while extents are still zero: {events_net:?}"
    );
    assert!(
        session.inner.borrow().controller.is_pending(id),
        "request must remain held after _NET_FRAME_EXTENTS"
    );
    assert!(
        !server.lock().unwrap().log.contains(&X_SEND_EVENT),
        "must not send frame request to server on _NET_FRAME_EXTENTS"
    );

    // Now client republishes _GTK_FRAME_EXTENTS (e.g. 20 on each side) and window is on tile:
    server.lock().unwrap().script.properties.insert(
        (window, "_GTK_FRAME_EXTENTS".to_owned()),
        vec![20, 20, 20, 20],
    );

    // Drain the PropertyNotify of _GTK_FRAME_EXTENTS: the extents just changed,
    // so the request is still held until they have been quiet.
    let early = drain(
        &session,
        &server,
        vec![EventSpec::Property(window, "_GTK_FRAME_EXTENTS")],
    );
    assert!(
        early
            .iter()
            .all(|e| !matches!(e, BackendEvent::GeometryReconciled(_))),
        "a request must not complete while the extents are still changing: {early:?}"
    );
    clock
        .advance(tessera_backend::timing::CSD_EXTENTS_QUIET + std::time::Duration::from_millis(20));
    let events = drain(&session, &server, vec![]);

    // Verify: exactly one GeometryReconciled with Applied status emitted for id:
    let answers: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) if outcome.window == id => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(
        answers.len(),
        1,
        "must emit exactly one completion for held request: {events:?}"
    );
    assert_eq!(answers[0].requested, target);
    assert_eq!(answers[0].effective, target);
    assert_eq!(answers[0].status, GeometryStatus::Applied);

    // Controller must no longer be pending:
    assert!(
        !session.inner.borrow().controller.is_pending(id),
        "the satisfied request must no longer be pending"
    );

    drop(session);
    thread.join().expect("the scripted server");
}

/// P5: If a held CSD request is ready to be dispatched but the window is actively
/// being dragged by the user, the controller suppresses the request rather than
/// repositioning the window out from under the user cursor.
#[test]
fn a_held_csd_request_is_suppressed_if_window_is_dragged_when_extents_arrive() {
    let window = 0x0060_000f_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    let target = tessera_core::geometry::Rect::new(20, 20, 360, 260).unwrap();
    script
        .properties
        .insert((window, "_GTK_FRAME_EXTENTS".to_owned()), vec![0, 0, 0, 0]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);

    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        inner.controller.on_left_fullscreen(id, clock.now());

        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is processed");
        assert!(immediate.is_none());
        assert!(inner.controller.is_held(id));
    }

    // While request is held, user starts dragging the window:
    let frame = tessera_core::geometry::Rect::new(0, 0, 400, 300).unwrap();
    {
        // The user grabs the window: the shared tracker holds it.
        let mut inner = session.inner.borrow_mut();
        let inner = &mut *inner;
        inner.frames.insert(id, frame);
        inner.drag.external_change(id, None, frame);
        inner
            .drag
            .poll(true, || None, &inner.frames, std::time::Instant::now());
    }
    server.lock().unwrap().log.clear();

    // Now client republishes _GTK_FRAME_EXTENTS:
    server.lock().unwrap().script.properties.insert(
        (window, "_GTK_FRAME_EXTENTS".to_owned()),
        vec![20, 20, 20, 20],
    );

    let events = {
        let mut inner = session.inner.borrow_mut();
        let held = inner.drag.held_window();
        inner.controller.set_dragged(held);
        inner
            .controller
            .settle(&session.connection, ROOT, &session.atoms, clock.now())
            .expect("the scripted settle succeeds")
    };

    assert!(
        !server.lock().unwrap().log.contains(&X_SEND_EVENT),
        "the held request must not be sent to reposition a dragged window"
    );

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].window, id);
    assert_eq!(events[0].requested, target);
    assert_eq!(events[0].status, GeometryStatus::Suppressed);
    assert!(!session.inner.borrow().controller.is_pending(id));
    drop(session);
    thread.join().expect("the scripted server");
}

/// P5: If reading the outer frame fails transitively (e.g. malformed read),
/// the held request is preserved in the controller rather than forgotten.
#[test]
fn a_held_csd_request_is_preserved_when_outer_frame_read_fails_transitively() {
    let window = 0x0060_0010_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    let target = tessera_core::geometry::Rect::new(20, 20, 360, 260).unwrap();
    script
        .properties
        .insert((window, "_GTK_FRAME_EXTENTS".to_owned()), vec![0, 0, 0, 0]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);

    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        inner.controller.on_left_fullscreen(id, clock.now());

        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is processed");
        assert!(immediate.is_none());
        assert!(inner.controller.is_held(id));
    }

    // Client republishes _GTK_FRAME_EXTENTS:
    server.lock().unwrap().script.properties.insert(
        (window, "_GTK_FRAME_EXTENTS".to_owned()),
        vec![20, 20, 20, 20],
    );

    // But server returns a 1-byte malformed _NET_FRAME_EXTENTS:
    server
        .lock()
        .unwrap()
        .script
        .properties
        .insert((window, "_NET_FRAME_EXTENTS".to_owned()), vec![1]);

    let events = session
        .inner
        .borrow_mut()
        .controller
        .settle(&session.connection, ROOT, &session.atoms, clock.now())
        .expect("a malformed read is not a settle failure");

    // No completion emitted because the read failed transitively:
    assert!(
        events.is_empty(),
        "must not emit completion when frame read fails transitively"
    );

    // Crucial check: held request must be PRESERVED (still pending and held)!
    assert!(
        session.inner.borrow().controller.is_held(id),
        "held request must be preserved after transient failure"
    );
    assert!(
        session.inner.borrow().controller.is_pending(id),
        "request must remain pending after transient failure"
    );

    // Now restore valid frame property on server:
    server
        .lock()
        .unwrap()
        .script
        .properties
        .insert((window, "_NET_FRAME_EXTENTS".to_owned()), vec![0, 0, 0, 0]);

    // Next settle succeeds:
    let events2 = session
        .inner
        .borrow_mut()
        .controller
        .settle(&session.connection, ROOT, &session.atoms, clock.now())
        .expect("settle after valid property");
    assert_eq!(events2.len(), 1);
    assert_eq!(events2[0].status, GeometryStatus::Applied);
    assert!(!session.inner.borrow().controller.is_pending(id));
    drop(session);
    thread.join().expect("the scripted server");
}

/// GTK animates its shadow back in after a fullscreen leave and republishes
/// `_GTK_FRAME_EXTENTS` at every frame (smoke csd-giveup-fix: 10 -> 26 px over
/// ~190 ms). A request held until the extents are merely non-zero is encoded
/// for one animation step and lands off the tile at the next, which the
/// conciliator reads as a refusal and gives up on. The request must wait
/// until the extents stop changing, and then be encoded for the final ones.
#[test]
fn a_held_csd_request_waits_until_the_extents_stop_changing() {
    let window = 0x0060_0011_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    let target = tessera_core::geometry::Rect::new(20, 20, 360, 260).unwrap();
    script
        .properties
        .insert((window, "_GTK_FRAME_EXTENTS".to_owned()), vec![0, 0, 0, 0]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(window);
    {
        let mut inner = session.inner.borrow_mut();
        inner.observed.insert(id, info);
        inner.controller.on_left_fullscreen(id, clock.now());
        let immediate = inner
            .controller
            .submit(
                XSession {
                    connection: &session.connection,
                    root: ROOT,
                    atoms: &session.atoms,
                },
                window,
                id,
                target,
                clock.now(),
            )
            .expect("the request is processed");
        assert!(immediate.is_none() && inner.controller.is_held(id));
    }
    // The animation: each step is non-zero, none is final.
    for step in [10_u32, 14, 19] {
        server.lock().unwrap().script.properties.insert(
            (window, "_GTK_FRAME_EXTENTS".to_owned()),
            vec![step, step, step, step],
        );
        drain(
            &session,
            &server,
            vec![EventSpec::Property(window, "_GTK_FRAME_EXTENTS")],
        );
        assert!(
            session.inner.borrow().controller.is_held(id),
            "extents still moving ({step}): the request must stay held"
        );
        assert!(
            !server.lock().unwrap().log.contains(&X_SEND_EVENT),
            "a request encoded for the animation step {step} must not be sent"
        );
    }
    // The animation ends: a quiet period later the request goes out.
    clock
        .advance(tessera_backend::timing::CSD_EXTENTS_QUIET + std::time::Duration::from_millis(20));
    drain(&session, &server, vec![]);
    assert!(
        server.lock().unwrap().log.contains(&X_SEND_EVENT),
        "the request is sent once the extents are steady"
    );
    assert!(!session.inner.borrow().controller.is_held(id));
    drop(session);
    thread.join().expect("the scripted server");
}

/// The button is already down when Tessera's own request reaches the window
/// manager (the user grabbed one window while a layout action tiled the
/// others). The configure that applies the request is not the user's drag: the
/// drag the session reports belongs to the window the pointer really moves.
#[test]
fn a_configure_applying_our_own_request_is_not_the_users_drag() {
    use x11rb::protocol::xproto::ConfigureNotifyEvent;
    let (tiled, grabbed) = (0x0060_0011_u32, 0x0060_0012_u32);
    let mut script = Script::default();
    script_desktops(&mut script, &[tiled, grabbed]);
    let (session, clock, _server, thread) = clocked_session(script);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    for window in [tiled, grabbed] {
        let (id, info) = observed(window);
        session.inner.borrow_mut().observed.insert(id, info);
    }
    let (tiled_id, grabbed_id) = (
        WindowId::new(u64::from(tiled)),
        WindowId::new(u64::from(grabbed)),
    );
    session
        .inner
        .borrow_mut()
        .controller
        .submit(
            XSession {
                connection: &session.connection,
                root: ROOT,
                atoms: &session.atoms,
            },
            tiled,
            tiled_id,
            target,
            clock.now(),
        )
        .expect("the request is sent");

    // `x`, `y`, `width`, `height` of the frame window that carries `window`.
    let applied = |window: u32, frame: tessera_core::geometry::Rect| ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: ROOT,
        window: window + 1,
        above_sibling: 0,
        x: i16::try_from(frame.x()).unwrap(),
        y: i16::try_from(frame.y()).unwrap(),
        width: u16::try_from(frame.width()).unwrap(),
        height: u16::try_from(frame.height()).unwrap(),
        border_width: 0,
        override_redirect: false,
    };
    let mut drain = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };

    // The window manager applies our request: the button is down, but the
    // frame is the one Tessera asked for.
    session.handle_configure_notify(tiled_id, &applied(tiled, target), &mut drain);
    assert_eq!(
        session.inner.borrow().drag.held_window(),
        None,
        "our own request started a drag"
    );

    // The pointer moves the other window.
    let moved = tessera_core::geometry::Rect::new(40, 28, 400, 300).unwrap();
    session.handle_configure_notify(grabbed_id, &applied(grabbed, moved), &mut drain);
    assert_eq!(session.inner.borrow().drag.held_window(), Some(grabbed_id));
    drop(session);
    thread.join().expect("the scripted server");
}

/// xfwm4 also reports the applied request on the client window, with the
/// client area (no decoration). It never carries the frame Tessera asked for,
/// and it is never a drag: the relayout is refreshed, nothing is marked moved.
#[test]
fn the_client_window_configure_after_our_own_request_is_not_a_drag() {
    use x11rb::protocol::xproto::ConfigureNotifyEvent;

    let tiled = 0x0060_0011_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[tiled]);
    let (session, clock, _server, thread) = clocked_session(script);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    let (id, info) = observed(tiled);
    session.inner.borrow_mut().observed.insert(id, info);
    let tiled_id = WindowId::new(u64::from(tiled));
    session
        .inner
        .borrow_mut()
        .controller
        .submit(
            XSession {
                connection: &session.connection,
                root: ROOT,
                atoms: &session.atoms,
            },
            tiled,
            tiled_id,
            target,
            clock.now(),
        )
        .expect("the request is sent");

    // The client area inside the 5/5/29/5 decoration of the frame asked for.
    let client_event = ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: tiled,
        window: tiled,
        above_sibling: 0,
        x: 15,
        y: 39,
        width: 490,
        height: 366,
        border_width: 0,
        override_redirect: false,
    };
    let mut drain = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(tiled_id, &client_event, &mut drain);
    assert_eq!(
        session.inner.borrow().drag.held_window(),
        None,
        "our own relayout marked a move"
    );
    assert!(drain.refresh, "the relayout was not refreshed");
    drop(session);
    thread.join().expect("the scripted server");
}

/// The window manager clamps Tessera's request to the client's size hints and
/// applies it while the button is down. The clamped frame is not the one asked
/// for, but it answers the request in flight: it is not the user's drag.
#[test]
fn clamped_configure_while_button_down_emits_no_resize() {
    use x11rb::protocol::xproto::ConfigureNotifyEvent;
    let tiled = 0x0060_0011_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[tiled]);
    let (session, clock, _server, thread) = clocked_session(script);
    let (id, info) = observed(tiled);
    session.inner.borrow_mut().observed.insert(id, info);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    session
        .inner
        .borrow_mut()
        .controller
        .submit(
            XSession {
                connection: &session.connection,
                root: ROOT,
                atoms: &session.atoms,
            },
            tiled,
            id,
            target,
            clock.now(),
        )
        .expect("the request is sent");

    clock.advance(std::time::Duration::from_millis(5));
    let clamped = ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: ROOT,
        window: tiled + 1,
        above_sibling: 0,
        x: 10,
        y: 10,
        width: 480,
        height: 380,
        border_width: 0,
        override_redirect: false,
    };
    let mut drain = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(id, &clamped, &mut drain);
    assert_eq!(
        session.inner.borrow().drag.held_window(),
        None,
        "the clamped answer to our request started a drag"
    );
    assert!(
        !drain
            .events
            .iter()
            .any(|event| matches!(event, BackendEvent::WindowResizedByMouse { .. })),
        "the clamped answer to our request was reported as a mouse resize"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// Once the request is settled and its deadline is over, a frame Tessera did
/// not ask for while the button is down is the user's drag again.
#[test]
fn user_drag_after_settle_deadline_is_still_held() {
    use x11rb::protocol::xproto::ConfigureNotifyEvent;
    let tiled = 0x0060_0011_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[tiled]);
    let (session, clock, server, thread) = clocked_session(script);
    let (id, info) = observed(tiled);
    session.inner.borrow_mut().observed.insert(id, info);
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).unwrap();
    session
        .inner
        .borrow_mut()
        .controller
        .submit(
            XSession {
                connection: &session.connection,
                root: ROOT,
                atoms: &session.atoms,
            },
            tiled,
            id,
            target,
            clock.now(),
        )
        .expect("the request is sent");
    let past_deadline = tessera_backend_x11::session_internals::SETTLE_DEADLINE
        + std::time::Duration::from_millis(20);
    clock.advance(past_deadline);
    drain(&session, &server, vec![]);
    assert!(!session.inner.borrow().controller.is_pending(id));
    clock.advance(past_deadline);

    let dragged = ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: ROOT,
        window: tiled + 1,
        above_sibling: 0,
        x: 60,
        y: 44,
        width: 500,
        height: 400,
        border_width: 0,
        override_redirect: false,
    };
    let mut drain = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(id, &dragged, &mut drain);
    assert_eq!(session.inner.borrow().drag.held_window(), Some(id));
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn an_inventory_refresh_does_not_replace_the_held_resize_frame() {
    use tessera_core::geometry::Rect;
    use x11rb::protocol::xproto::ConfigureNotifyEvent;

    let client = 0x0060_0011;
    let id = WindowId::new(u64::from(client));
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    script.frames.insert(client, [10, 20, 400, 300]);
    let (session, _, server, thread) = clocked_session(script);
    let refresh = || vec![EventSpec::Property(ROOT, "_NET_CLIENT_LIST")];
    drain(&session, &server, refresh());
    assert_eq!(
        session.inner.borrow().frames[&id],
        Rect::new(10, 20, 400, 300).unwrap()
    );

    server.lock().unwrap().script.pointer_mask = 1 << 8;
    let frame = Rect::new(10, 20, 480, 300).unwrap();
    let mut pressed = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(
        id,
        &ConfigureNotifyEvent {
            response_type: 22,
            event: ROOT,
            window: client + 1,
            x: 10,
            y: 20,
            width: 480,
            height: 300,
            ..Default::default()
        },
        &mut pressed,
    );
    assert_eq!(session.inner.borrow().drag.held_window(), Some(id));

    // The inventory sees a newer size without a notification from the frame window.
    let polled = Rect::new(10, 20, 520, 300).unwrap();
    server
        .lock()
        .unwrap()
        .script
        .frames
        .insert(client, [10, 20, 520, 300]);
    // The client notification invalidates the read cache but does not carry the outer frame.
    let mut updates = vec![EventSpec::Configure(client)];
    updates.extend(refresh());
    let during = drain(&session, &server, updates);
    assert!(!during.iter().any(|event| matches!(event, BackendEvent::WindowFrameChanged { window, .. } if *window == id)), "{during:?}");
    assert_eq!(session.inner.borrow().observed[&id].frame, polled);
    assert_eq!(session.inner.borrow().frames[&id], frame);

    server.lock().unwrap().script.pointer_mask = 0;
    let released = drain(&session, &server, vec![]);
    assert_eq!(
        released
            .into_iter()
            .filter(|event| names_window(event, id))
            .collect::<Vec<_>>(),
        [BackendEvent::WindowResizedByMouse {
            window: id,
            frame: polled
        }],
    );
    assert_eq!(session.inner.borrow().frames[&id], polled);
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_resize_release_reports_the_frame_the_window_has_at_the_release() {
    use tessera_core::geometry::Rect;
    use x11rb::protocol::xproto::ConfigureNotifyEvent;

    let client = 0x0060_0011;
    let id = WindowId::new(u64::from(client));
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    script.frames.insert(client, [10, 20, 400, 300]);
    let (session, _, server, thread) = clocked_session(script);
    let refresh = || vec![EventSpec::Property(ROOT, "_NET_CLIENT_LIST")];
    drain(&session, &server, refresh());

    server.lock().unwrap().script.pointer_mask = 1 << 8;
    let mut pressed = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(
        id,
        &ConfigureNotifyEvent {
            response_type: 22,
            event: ROOT,
            window: client + 1,
            x: 10,
            y: 20,
            width: 480,
            height: 300,
            ..Default::default()
        },
        &mut pressed,
    );

    // The window is resized after the last notification: the read sees the newer frame.
    let at_release = Rect::new(10, 20, 520, 300).unwrap();
    server
        .lock()
        .unwrap()
        .script
        .frames
        .insert(client, [10, 20, 520, 300]);

    server.lock().unwrap().script.pointer_mask = 0;
    let released = drain(&session, &server, vec![]);
    assert_eq!(
        released
            .into_iter()
            .filter(|event| names_window(event, id))
            .collect::<Vec<_>>(),
        [BackendEvent::WindowResizedByMouse {
            window: id,
            frame: at_release
        }],
    );
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_resize_release_falls_back_to_the_notification_when_the_read_fails() {
    use std::collections::HashMap;
    use tessera_core::geometry::Rect;

    // A window the tracker holds but the X server does not have: the release read cannot
    // answer, so the release reports the notification.
    let client = 0x0060_0011_u32;
    let gone = 0x0060_0099_u32;
    let id = WindowId::new(u64::from(gone));
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    // Destroyed on the server: GetGeometry answers BadDrawable, so the release read
    // cannot answer and the release reports the notification.
    script.gone.insert(gone);
    let (session, clock, server, thread) = clocked_session(script);
    let refresh = || vec![EventSpec::Property(ROOT, "_NET_CLIENT_LIST")];
    drain(&session, &server, refresh());

    let tracked = Rect::new(10, 20, 400, 300).unwrap();
    session.inner.borrow_mut().frames.insert(id, tracked);

    server.lock().unwrap().script.pointer_mask = 1 << 8;
    let notified = Rect::new(10, 20, 480, 300).unwrap();
    {
        let mut inner = session.inner.borrow_mut();
        let inner = &mut *inner;
        // A resize starts on the border: an interior press with a size change is
        // ignored as a zoom or self-resize, so the press sits on the resize band.
        inner
            .drag
            .press(Some((407, 150)), &HashMap::from([(id, tracked)]));
        inner.drag.external_change(id, Some(tracked), notified);
        inner.frames.insert(id, notified);
        let frames = std::mem::take(&mut inner.frames);
        inner
            .drag
            .poll(true, || Some((50, 50)), &frames, clock.now());
        inner.frames = frames;
    }
    assert_eq!(
        session.inner.borrow().drag.held_window(),
        Some(id),
        "the tracker holds the window the read cannot answer for"
    );

    server.lock().unwrap().script.pointer_mask = 0;
    // The mouse-up notification: a direct press pins the button down, so the
    // release drain below would report live instead of ending the drag.
    session.inner.borrow_mut().drag.release();

    let released = drain(&session, &server, vec![]);
    assert_eq!(
        released
            .iter()
            .filter(|event| {
                matches!(event, BackendEvent::WindowResizedByMouse { window: w, .. } if *w == id)
            })
            .copied()
            .collect::<Vec<_>>(),
        [BackendEvent::WindowResizedByMouse {
            window: id,
            frame: notified
        }],
        "a read that cannot answer reports the notification: {released:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_frame_change_outside_the_press_target_requests_inventory_refresh() {
    use std::collections::HashMap;
    use x11rb::protocol::xproto::ConfigureNotifyEvent;

    let first = 0x0060_0011_u32;
    let second = 0x0060_0021_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[first, second]);
    let (session, _clock, _server, thread) = clocked_session(script);
    let (first_id, first_info) = observed(first);
    let (second_id, second_info) = observed(second);
    let first_frame = first_info.frame;
    let second_frame = second_info.frame;
    session
        .inner
        .borrow_mut()
        .observed
        .insert(first_id, first_info);
    session
        .inner
        .borrow_mut()
        .observed
        .insert(second_id, second_info);
    session
        .inner
        .borrow_mut()
        .frames
        .insert(first_id, first_frame);
    session
        .inner
        .borrow_mut()
        .frames
        .insert(second_id, second_frame);
    session.inner.borrow_mut().drag.press(
        Some((first_frame.x() + 50, first_frame.y() + 50)),
        &HashMap::from([(first_id, first_frame)]),
    );
    let changed = tessera_core::geometry::Rect::new(
        second_frame.x() + 20,
        second_frame.y(),
        second_frame.width(),
        second_frame.height(),
    )
    .unwrap();
    let event = ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: ROOT,
        window: second + 1,
        above_sibling: 0,
        x: changed.x() as i16,
        y: changed.y() as i16,
        width: changed.width() as u16,
        height: changed.height() as u16,
        border_width: 0,
        override_redirect: false,
    };
    let mut drain = tessera_backend_x11::session_internals::EventDrain {
        button_mask: 1 << 8,
        ..Default::default()
    };
    session.handle_configure_notify(second_id, &event, &mut drain);
    assert!(drain.refresh);
    assert_eq!(session.inner.borrow().drag.held_window(), None);
    drop(session);
    thread.join().expect("the scripted server");
}
