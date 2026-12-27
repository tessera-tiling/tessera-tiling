// SPDX-License-Identifier: GPL-3.0-or-later
//! The event drain of `Xfwm4Session` against a scripted X server (see `scripted_x`).

use crate::scripted_x::*;

#[test]
fn a_root_configure_in_the_drain_makes_the_next_tick_read_the_outputs() {
    let mut script = Script::default();
    script_desktops(&mut script, &[]);
    let (session, server, thread) = session(script);
    let reads = Cell::new(0);
    cached_read(&session, &reads);
    cached_read(&session, &reads);
    assert_eq!(reads.get(), 1, "precondition: the outputs are cached");

    // A client window's configure keeps the cache.
    drain(&session, &server, vec![EventSpec::Configure(0x0060_0001)]);
    cached_read(&session, &reads);
    assert_eq!(reads.get(), 1, "a client configure keeps the outputs");

    // `xrandr --setmonitor` sends only this: the drain must forget the
    // outputs before any decoder runs, so the next read is a real one.
    let events = drain(&session, &server, vec![EventSpec::ConfigureRoot]);
    assert!(events.contains(&BackendEvent::OutputsChanged), "{events:?}");
    cached_read(&session, &reads);
    assert_eq!(reads.get(), 2, "the root configure invalidated the outputs");

    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn events_about_windows_the_session_never_saw_produce_nothing() {
    let foreign = 0x0060_0002_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[]);
    let (session, server, thread) = session(script);

    let events = drain(
        &session,
        &server,
        vec![
            EventSpec::Configure(foreign),
            EventSpec::Property(foreign, "WM_NAME"),
            EventSpec::Unmap(foreign),
            EventSpec::Destroy(foreign),
        ],
    );
    let foreign = WindowId::new(u64::from(foreign));
    assert!(
        !events.iter().any(|event| names_window(event, foreign)),
        "{events:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn destroy_unmap_and_focus_keep_their_protocol_order() {
    let (gone, unmapped) = (0x0060_0003_u32, 0x0060_0004_u32);
    let mut script = Script::default();
    // After the drain the window manager lists only the unmapped window, and
    // makes it active.
    script_desktops(&mut script, &[unmapped]);
    script
        .properties
        .insert((ROOT, "_NET_ACTIVE_WINDOW".to_owned()), vec![unmapped]);
    let (session, server, thread) = session(script);
    {
        let mut inner = session.inner.borrow_mut();
        for window in [gone, unmapped] {
            let (id, info) = observed(window);
            inner.observed.insert(id, info);
        }
    }

    let events = drain(
        &session,
        &server,
        vec![
            EventSpec::Unmap(unmapped),
            EventSpec::Property(ROOT, "_NET_ACTIVE_WINDOW"),
            EventSpec::Destroy(gone),
        ],
    );
    let (gone, unmapped) = (
        WindowId::new(u64::from(gone)),
        WindowId::new(u64::from(unmapped)),
    );
    let focus = events
        .iter()
        .position(|event| *event == BackendEvent::ActiveWindowChanged(Some(unmapped)));
    let destroyed: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, event)| **event == BackendEvent::WindowDisappeared(gone))
        .map(|(index, _)| index)
        .collect();
    assert!(focus.is_some(), "the focus change is reported: {events:?}");
    assert_eq!(destroyed.len(), 1, "one disappearance: {events:?}");
    assert!(
        focus < destroyed.first().copied(),
        "the focus change came first on the wire: {events:?}"
    );
    // An unmap is not a withdrawal: the debounce decides, later.
    assert!(
        !events.contains(&BackendEvent::WindowDisappeared(unmapped)),
        "{events:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn submit_of_the_dragged_window_is_answered_suppressed_without_repositioning_it() {
    let window = 0x0060_0009_u32;
    let (session, server, thread) = session(Script::default());
    let id = WindowId::new(u64::from(window));
    // The scripted server reports a 400×300 client at the origin.
    let frame = tessera_core::geometry::Rect::new(0, 0, 400, 300).expect("frame");
    let target = tessera_core::geometry::Rect::new(10, 10, 500, 400).expect("target");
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

    session
        .submit(id, target)
        .expect("the refusal is not an error");

    assert!(
        !server.lock().unwrap().log.contains(&X_CONFIGURE_WINDOW),
        "the held window is not repositioned"
    );
    let queued = session.inner.borrow_mut().take_retained_events();
    assert_eq!(
        queued.len(),
        1,
        "the request is answered exactly once: {queued:?}"
    );
    let BackendEvent::GeometryReconciled(outcome) = &queued[0] else {
        panic!("the answer is a geometry reconciliation, got {queued:?}");
    };
    assert_eq!(outcome.window, id);
    assert_eq!(outcome.requested, target);
    assert_eq!(outcome.status, GeometryStatus::Suppressed);
    assert_eq!(
        outcome.effective, frame,
        "the answer reports the frame the server has"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// Audit F3a: xfwm4 re-reads a client's struts when its
/// `_NET_WM_STRUT_PARTIAL` changes and moves the work area
/// (events.c:1743-1749), but a panel is never a tiled window, so
/// `decode_property_event` (drain.rs:172-187) drops the change and no
/// `OutputsChanged` re-tiles the windows the panel now covers.
#[test]
fn a_panel_strut_change_reports_outputs_changed() {
    let panel = 0x0060_0005_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[panel]);
    let (session, server, thread) = session(script);

    let events = drain(
        &session,
        &server,
        vec![EventSpec::Property(panel, "_NET_WM_STRUT_PARTIAL")],
    );
    assert!(events.contains(&BackendEvent::OutputsChanged), "{events:?}");
    drop(session);
    thread.join().expect("the scripted server");
}

/// Any X client may write `_NET_NUMBER_OF_DESKTOPS` on the root; the count
/// sizes the workspace list of every snapshot, so an absurd one is refused
/// before anything is allocated.
#[test]
fn an_absurd_desktop_count_is_malformed_not_allocated() {
    let mut script = Script::default();
    script_desktops(&mut script, &[]);
    let (session, server, thread) = session(script);
    let set_count = |count: u32| {
        server
            .lock()
            .unwrap()
            .script
            .properties
            .insert((ROOT, "_NET_NUMBER_OF_DESKTOPS".to_owned()), vec![count]);
    };
    let read = || {
        tessera_backend_x11::xfwm4::ewmh::read_desktop_count(
            &session.connection,
            ROOT,
            &session.atoms,
        )
    };

    set_count(u32::MAX);
    assert!(matches!(
        read(),
        Err(tessera_backend::BackendError::Malformed { .. })
    ));
    set_count(4096);
    assert_eq!(read().expect("a large but plausible count"), 4096);
    set_count(4097);
    assert!(matches!(
        read(),
        Err(tessera_backend::BackendError::Malformed { .. })
    ));
    set_count(100_000);
    assert!(session.workspace_data(&session.connection).is_err());
    drop(session);
    thread.join().expect("the scripted server");
}

#[test]
fn a_malformed_client_property_removes_only_that_client_from_inventory() {
    let (bad, good) = (0x0060_0008_u32, 0x0060_0009_u32);
    let mut script = Script::default();
    script_desktops(&mut script, &[bad, good]);
    script.properties.insert(
        (bad, "WM_NORMAL_HINTS".to_owned()),
        vec![(1 << 4) | (1 << 5)],
    );
    let (session, _server, thread) = session(script);

    let snapshot = session
        .snapshot()
        .expect("a single malformed client leaves the rest of the inventory intact");
    let ids: Vec<WindowId> = snapshot.windows.iter().map(|w| w.window).collect();
    assert_eq!(ids, vec![WindowId::new(u64::from(good))]);
    drop(session);
    thread.join().expect("the scripted server");
}
/// The pointer entering a child of a client sends the client `LeaveNotify`
/// with detail `Inferior`, and no `EnterNotify` follows while it rests there
/// (the child selects no crossing events; observed live on Xvfb). The pointer
/// is still over the client, so the hover candidate must survive it.
#[test]
fn the_pointer_entering_a_child_window_keeps_the_hover_candidate() {
    let client = 0x0060_0010_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    let (session, server, thread) = session(script);

    drain(
        &session,
        &server,
        vec![
            EventSpec::Enter(client),
            EventSpec::Leave(client, NotifyDetail::INFERIOR),
        ],
    );
    assert_eq!(
        session.inner.borrow().mouse.candidate(),
        Some(WindowId::new(u64::from(client)))
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// Control: leaving for a sibling or the root does drop the candidate.
#[test]
fn the_pointer_leaving_the_window_drops_the_hover_candidate() {
    let client = 0x0060_0011_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    let (session, server, thread) = session(script);

    drain(
        &session,
        &server,
        vec![
            EventSpec::Enter(client),
            EventSpec::Leave(client, NotifyDetail::NONLINEAR),
        ],
    );
    assert_eq!(session.inner.borrow().mouse.candidate(), None);
    drop(session);
    thread.join().expect("the scripted server");
}

/// The hovered window can die between its `EnterNotify` and the metadata read
/// (`BadWindow`): that is a vanished hover target, not a failed tick.
#[test]
fn a_hovered_window_that_dies_does_not_fail_the_drain() {
    let client = 0x0060_0012_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    script.gone.insert(client);
    let (session, server, thread) = session(script);
    let (id, info) = observed(client);
    session.inner.borrow_mut().observed.insert(id, info);

    let events = drain(&session, &server, vec![EventSpec::Enter(client)]);
    assert!(!events.iter().any(|event| names_window(event, id)));
    assert_eq!(session.inner.borrow().mouse.candidate(), None);
    drop(session);
    thread.join().expect("the scripted server");
}

/// Control: a refusal that is not `BadWindow` is the server's fault, not the client's
/// disappearance, so the tick fails instead of forgetting the hover target.
#[test]
fn a_refused_hover_read_fails_the_drain() {
    let client = 0x0060_0013_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    script.refused.insert(client);
    let (session, server, thread) = session(script);
    let (id, info) = observed(client);
    session.inner.borrow_mut().observed.insert(id, info);

    server.lock().unwrap().script.events = vec![EventSpec::Enter(client)];
    let error = session
        .events()
        .expect_err("a refused read is not a vanished window");
    assert!(
        matches!(error, tessera_backend::BackendError::Protocol { .. }),
        "{error:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// How many `QueryTree` requests the drain sent for these notifications about
/// a window the session never inventoried.
fn query_trees_for(events: Vec<EventSpec>) -> usize {
    let mut script = Script::default();
    script_desktops(&mut script, &[]);
    let (session, server, thread) = session(script);
    server.lock().unwrap().log.clear();
    drain(&session, &server, events);
    let sent = server
        .lock()
        .unwrap()
        .log
        .iter()
        .filter(|&&opcode| opcode == X_QUERY_TREE)
        .count();
    drop(session);
    thread.join().expect("the scripted server");
    sent
}

/// Menus, tooltips and drag icons are override-redirect: the window manager
/// never frames them, so resolving them to a client costs a `QueryTree` and a
/// `GetProperty` per event for nothing (a drag icon configures at pointer
/// speed). xfwm4's own frames are not override-redirect (`src/client.c:1914`,
/// checked live), so the flag does not hide a managed window.
#[test]
fn override_redirect_windows_are_not_resolved_against_the_server() {
    let window = 0x0060_0020_u32;
    let managed_like = query_trees_for(vec![
        EventSpec::Map(window, false),
        EventSpec::ConfigureOr(window, false),
    ]);
    assert!(
        managed_like > 0,
        "control: a window that may be a frame is resolved"
    );
    let override_redirect = query_trees_for(vec![
        EventSpec::Map(window, true),
        EventSpec::ConfigureOr(window, true),
    ]);
    assert_eq!(
        override_redirect, 0,
        "no round trip for an override-redirect window"
    );
}

/// A client whose event mask the server refuses, listed by the window manager
/// right after the drain's client-list notification.
fn refused_mask_session(client: u32) -> (Xfwm4Session, Arc<Mutex<Server>>, JoinHandle<()>) {
    let mut script = Script::default();
    script_desktops(&mut script, &[client]);
    script.refused_masks.insert(client);
    session(script)
}

fn mask_failures(failures: &[tessera_backend::ObservationFailure]) -> usize {
    failures
        .iter()
        .filter(|failure| {
            failure.stage == tessera_backend::ObservationStage::WindowMetadata
                && failure.detail.contains("ChangeWindowAttributes")
        })
        .count()
}

/// The drain's own refresh reads the inventory, so it is the read that asks
/// for the mask: a refusal found there must reach the caller of `events()`,
/// not be overwritten when the drain hands its failures back.
#[test]
fn a_mask_refused_during_the_drain_refresh_is_kept_by_events() {
    let client = 0x0060_0020_u32;
    let (session, server, thread) = refused_mask_session(client);
    let _ = drain(
        &session,
        &server,
        vec![EventSpec::Property(ROOT, "_NET_CLIENT_LIST")],
    );
    let failures = session.inner.borrow().observation_failures.clone();
    assert_eq!(mask_failures(&failures), 1, "{failures:?}");
    drop(session);
    thread.join().expect("the scripted server");
}

/// The same refusal on an event-driven tick, which reuses the snapshot the
/// drain read: the tick must still report it.
#[test]
fn a_mask_refused_during_the_drain_refresh_is_reported_by_the_tick() {
    let client = 0x0060_0021_u32;
    let (session, server, thread) = refused_mask_session(client);
    server.lock().unwrap().script.events = vec![EventSpec::Property(ROOT, "_NET_CLIENT_LIST")];
    let tick = session.tick().expect("the tick");
    assert_eq!(mask_failures(&tick.failures), 1, "{:?}", tick.failures);
    drop(session);
    thread.join().expect("the scripted server");
}

/// What the live transport answers to one mask request.
fn mask_reply(script: Script, window: u32) -> tessera_backend_x11::client::batch::Reply {
    use tessera_backend_x11::client::batch::Transport as _;
    let (session, _server, thread) = session(script);
    let mut transport = tessera_backend_x11::client::batch::X11Transport::new(&session.connection);
    transport
        .send(tessera_backend_x11::client::batch::Request::Mask { window })
        .expect("the request is sent");
    let mut replies = transport.resolve();
    drop(transport);
    drop(session);
    thread.join().expect("the scripted server");
    assert_eq!(replies.len(), 1, "{replies:?}");
    replies.remove(0)
}

/// The mask is a void request: only `check()` reads its outcome, so a
/// transport that dropped it would report every refusal as an acceptance.
#[test]
fn the_live_transport_reports_a_refused_mask() {
    let client = 0x0060_0030_u32;
    let mut script = Script::default();
    script.refused_masks.insert(client);
    match mask_reply(script, client) {
        tessera_backend_x11::client::batch::Reply::Mask(Err(
            tessera_backend::BackendError::Protocol { .. },
        )) => {}
        other => panic!("a refused mask is a protocol failure: {other:?}"),
    }
}

#[test]
fn the_live_transport_reports_an_accepted_mask() {
    let client = 0x0060_0031_u32;
    match mask_reply(Script::default(), client) {
        tessera_backend_x11::client::batch::Reply::Mask(Ok(())) => {}
        other => panic!("an accepted mask is Ok: {other:?}"),
    }
}

/// A client destroyed between the list and the mask is gone, not a failure the
/// tick reports.
#[test]
fn the_live_transport_reports_a_destroyed_window_as_gone() {
    let client = 0x0060_0032_u32;
    let mut script = Script::default();
    script.gone.insert(client);
    match mask_reply(script, client) {
        tessera_backend_x11::client::batch::Reply::Mask(Err(
            tessera_backend::BackendError::WindowGone { window },
        )) => {
            assert_eq!(window, WindowId::new(u64::from(client)));
        }
        other => panic!("a destroyed window is WindowGone: {other:?}"),
    }
}

#[test]
fn a_server_that_hangs_up_fails_the_next_drain() {
    let mut script = Script::default();
    script_desktops(&mut script, &[]);
    let (session, server, thread) = session(script);
    assert!(session.events().is_ok(), "precondition: the session drains");

    server.lock().unwrap().script.hang_up = true;
    let lost = session.events();
    assert!(
        lost.is_err(),
        "a lost X connection fails the drain: {lost:?}"
    );
    drop(session);
    thread.join().expect("the scripted server");
}

/// The drain over one managed window after `property` of it changed.
fn property_change_events(window: u32, property: &'static str) -> Vec<BackendEvent> {
    let mut script = Script::default();
    script_desktops(&mut script, &[window]);
    script
        .properties
        .insert((window, "_NET_WM_DESKTOP".to_owned()), vec![1]);
    let (session, server, thread) = session(script);
    let (id, info) = observed(window);
    session.inner.borrow_mut().observed.insert(id, info);
    let events = drain(
        &session,
        &server,
        vec![EventSpec::Property(window, property)],
    );
    drop(session);
    thread.join().expect("the scripted server");
    events
}

// The drain's own event comes first; the refresh that follows adds the observed-state diff.
#[test]
fn a_net_wm_state_change_announces_the_state_the_snapshot_reads() {
    let window = 0x0060_0010_u32;
    let id = WindowId::new(u64::from(window));
    let events = property_change_events(window, "_NET_WM_STATE");
    match events.first() {
        // The window is on desktop 1 while desktop 0 is current: the snapshot's off-space.
        Some(BackendEvent::WindowStateChanged { window, state }) => {
            assert_eq!(*window, id);
            assert_eq!(
                state.off_space,
                tessera_core::observed::Observed::Known(true)
            );
        }
        other => panic!("expected the state event first: {events:?} ({other:?})"),
    }
}

#[test]
fn another_property_change_of_a_managed_window_stays_a_metadata_change() {
    let window = 0x0060_0011_u32;
    let id = WindowId::new(u64::from(window));
    let events = property_change_events(window, "WM_NAME");
    assert_eq!(
        events.first(),
        Some(&BackendEvent::WindowMetadataChanged(id)),
        "{events:?}"
    );
}

/// Whether the pointer resting on an ordinary client focuses it, with a second client modal or
/// not. The modal client stays listed but unmanaged, yet while it
/// holds the input the hover focus waits.
fn hover_focuses_beside(modal: bool) -> bool {
    use tessera_backend::registry::SessionDriver;
    let client = 0x0060_0020_u32;
    let dialog = 0x0060_0021_u32;
    let mut script = Script::default();
    script_desktops(&mut script, &[client, dialog]);
    let (session, clock, server, thread) = clocked_session(script);
    if modal {
        let mut server = server.lock().unwrap();
        let atom = server.atoms["_NET_WM_STATE_MODAL"];
        server
            .script
            .properties
            .insert((dialog, "_NET_WM_STATE".to_owned()), vec![atom]);
    }
    let snapshot = session.snapshot().expect("the scripted inventory");
    let dialog_id = WindowId::new(u64::from(dialog));
    assert!(
        snapshot.window(dialog_id).is_some(),
        "a modal window stays listed but unmanaged"
    );
    let (id, info) = observed(client);
    session.inner.borrow_mut().observed.insert(id, info);

    drain(&session, &server, vec![EventSpec::Enter(client)]);
    clock.advance(std::time::Duration::from_secs(5));
    let events = drain(&session, &server, Vec::new());
    drop(session);
    thread.join().expect("the scripted server");
    events
        .iter()
        .any(|event| matches!(event, BackendEvent::PointerEntered(window) if *window == id))
}

#[test]
fn a_listed_but_unmanaged_modal_window_still_holds_the_hover_focus() {
    assert!(!hover_focuses_beside(true));
}

/// Control: without the modal window the same hover focuses the client.
#[test]
fn the_hover_focuses_when_no_modal_window_holds_the_input() {
    assert!(hover_focuses_beside(false));
}

/// A caller that waits for the window manager reads the inventory again without draining the
/// queue. It must see what the server holds now, also for a window it read before.
#[test]
fn a_snapshot_shows_a_frame_that_came_back_since_the_last_one() {
    const CLIENT: u32 = 0x0060_0001;
    let extents = (CLIENT, "_NET_FRAME_EXTENTS".to_owned());
    let mut script = Script::default();
    script_desktops(&mut script, &[CLIENT]);
    script.properties.insert(extents.clone(), vec![0, 0, 0, 0]);
    let (session, server, thread) = session(script);
    let shown = || {
        let snapshot = session.snapshot().expect("the scripted session reads");
        snapshot.windows[0].extents.expect("the frame extents")
    };
    assert_eq!(shown().top, 0);

    server
        .lock()
        .unwrap()
        .script
        .properties
        .insert(extents, vec![2, 2, 30, 2]);

    assert_eq!(shown().top, 30);
    drop(session);
    thread.join().expect("the scripted server");
}
