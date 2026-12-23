// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Wake the event loop on X fd readiness. It needs an X server and touches
//! only a window it creates; run it through the live-session harness:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 wake_fd_live::
//! ```

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::common;

use common::select_xfwm4;
use common::wait_for;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use std::os::fd::{AsFd, OwnedFd};

use gio::prelude::SocketExtManual as _;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{OFlags, fcntl_getfl};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::PropertyNotifyEvent;

/// How long a "not readable" check waits before it accepts silence.
const QUIET_TIMEOUT: Duration = Duration::from_millis(200);

/// Polls `fd` for input until `timeout`, as the event-loop poller sleeps on it.
fn readable(fd: &OwnedFd, timeout: Duration) -> bool {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let timeout = Timespec::try_from(timeout).expect("poll timeout");
    let ready = poll(&mut fds, Some(&timeout)).expect("poll the duplicated X fd");
    ready == 1 && fds[0].revents().contains(PollFlags::IN)
}

/// Changes `WM_NAME` on `window` from another client and waits until the X
/// server has processed it, so the `PropertyNotify` is already on its way.
fn touch_property(other: &RustConnection, window: Window) {
    other
        .change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"tessera-wake-probe",
        )
        .expect("change WM_NAME");
    other.sync().expect("sync the other client");
}

fn property_notify(event: Option<Event>, window: Window) -> PropertyNotifyEvent {
    match event {
        Some(Event::PropertyNotify(notify)) if notify.window == window => notify,
        other => panic!("expected a PropertyNotify on {window:#x}, got {other:?}"),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_x_fd_wakes_on_events_and_buffered_events_need_a_drain() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (connection, screen_num) = common::connect();
    let (other, _) = common::connect();
    let root = connection.setup().roots[screen_num].root;
    let window = connection.generate_id().expect("window id");
    // Unmapped and override-redirect: Xfwm4 never manages it. Closing the
    // connection destroys it, even when an assertion panics.
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .override_redirect(1)
                .event_mask(EventMask::PROPERTY_CHANGE),
        )
        .expect("create window");
    connection.sync().expect("sync");
    while connection.poll_for_event().expect("drain").is_some() {}

    // The poller sleeps on a copy, never on x11rb's own fd.
    let wake = connection
        .stream()
        .as_fd()
        .try_clone_to_owned()
        .expect("duplicate the X fd");

    // 1. The duplicate becomes readable when an event arrives, and only then.
    assert!(
        !readable(&wake, QUIET_TIMEOUT),
        "the fd is readable with no event pending"
    );
    touch_property(&other, window);
    assert!(
        readable(&wake, common::DEADLINE),
        "the duplicated fd never became readable for the PropertyNotify"
    );
    property_notify(connection.poll_for_event().expect("poll event"), window);
    assert!(
        !readable(&wake, QUIET_TIMEOUT),
        "the fd stays readable after the drain"
    );

    // 2. gio over another duplicate changes no file status flag. The
    // duplicates share x11rb's open file description, so x11rb's own fd shows
    // what gio did; `O_NONBLOCK` is x11rb's (`stream.rs:196`, `:210`).
    let flags_before = fcntl_getfl(connection.stream().as_fd()).expect("F_GETFL before");
    assert!(
        flags_before.contains(OFlags::NONBLOCK),
        "x11rb leaves its socket non-blocking: {flags_before:?}"
    );
    let socket = gio::Socket::from_fd(
        connection
            .stream()
            .as_fd()
            .try_clone_to_owned()
            .expect("duplicate the X fd for gio"),
    )
    .expect("gio::Socket::from_fd");
    let context = gio::glib::MainContext::new();
    let woke = std::rc::Rc::new(std::cell::Cell::new(false));
    let source = socket.create_source(
        gio::glib::IOCondition::IN,
        None::<&gio::Cancellable>,
        Some("tessera-x11-wake"),
        gio::glib::Priority::DEFAULT,
        {
            let woke = woke.clone();
            move |_, _| {
                woke.set(true);
                gio::glib::ControlFlow::Continue
            }
        },
    );
    source.attach(Some(&context));
    assert!(
        !context.iteration(false) && !woke.get(),
        "the gio source fired with no event pending"
    );
    let flags_attached = fcntl_getfl(connection.stream().as_fd()).expect("F_GETFL attached");
    touch_property(&other, window);
    let deadline = Instant::now() + common::DEADLINE;
    while !woke.get() && Instant::now() < deadline {
        context.iteration(false);
        sleep(common::POLL);
    }
    assert!(
        woke.get(),
        "the gio source never fired for the PropertyNotify"
    );
    property_notify(connection.poll_for_event().expect("poll event"), window);
    source.destroy();
    drop(socket);
    let flags_after = fcntl_getfl(connection.stream().as_fd()).expect("F_GETFL after");
    println!(
        "F_GETFL before gio {flags_before:?}, with the source attached {flags_attached:?}, \
         after {flags_after:?}"
    );
    assert_eq!(
        flags_attached, flags_before,
        "gio changed the file status flags"
    );
    assert_eq!(
        flags_after, flags_before,
        "gio changed the file status flags"
    );
    connection
        .sync()
        .expect("x11rb still talks over its fd after gio closed its duplicate");

    // 3. An event read while x11rb waits for a reply stays in its buffer and
    // the fd stops being readable: only a drain after the round trip sees it.
    touch_property(&other, window);
    assert!(
        readable(&wake, common::DEADLINE),
        "the PropertyNotify never reached the fd"
    );
    connection
        .get_input_focus()
        .expect("send GetInputFocus")
        .reply()
        .expect("GetInputFocus reply");
    assert!(
        !readable(&wake, QUIET_TIMEOUT),
        "the fd is still readable: the reply wait did not read the event"
    );
    let buffered = property_notify(connection.poll_for_event().expect("poll event"), window);
    println!(
        "event buffered during the reply: PropertyNotify window {:#x} atom {}",
        buffered.window, buffered.atom
    );
    assert!(
        connection.poll_for_event().expect("poll event").is_none(),
        "only one event was caused"
    );
}

/// The session itself reports events a reply wait buffered.
///
/// After a drain, a root `PropertyNotify` reaches the session's descriptor.
/// An inventory read waits for replies and reads the event into x11rb's
/// buffer, so the descriptor is quiet; the session's deadline is then due at
/// once, and the next tick drains the event and clears it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_session_reports_events_a_reply_wait_buffered_as_due_now() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let (other, screen_num) = common::connect();
    let root = other.setup().roots[screen_num].root;
    let probe = other
        .intern_atom(false, b"_TESSERA_WAKE_PROBE")
        .expect("intern the probe atom")
        .reply()
        .expect("probe atom")
        .atom;
    let wake = session
        .wake_fd()
        .expect("the X11 session has a descriptor")
        .try_clone_to_owned()
        .expect("duplicate the session's fd");
    assert!(
        wait_for(common::DEADLINE, || {
            session.tick().expect("drain tick");
            !readable(&wake, QUIET_TIMEOUT)
        }),
        "the session never went quiet"
    );
    // An idle session's only deadline is the read cache's safety refresh,
    // ahead of now: nothing is due.
    assert!(
        session
            .next_deadline()
            .is_none_or(|due| due > Instant::now()),
        "an idle session has nothing due"
    );

    other
        .change_property8(PropMode::REPLACE, root, probe, AtomEnum::STRING, b"wake")
        .expect("change the probe property");
    other.sync().expect("sync the other client");
    assert!(
        readable(&wake, common::DEADLINE),
        "the root PropertyNotify never reached the session's fd"
    );
    // A real desktop sends unrelated X traffic that can wake the fd again after the read; the
    // next inventory read buffers that too and still leaves the drain to the tick.
    assert!(
        wait_for(common::DEADLINE, || {
            session.snapshot().expect("inventory read");
            !readable(&wake, QUIET_TIMEOUT)
        }),
        "precondition: the inventory read buffered the event"
    );
    let due = session.next_deadline().expect("buffered events are due");
    assert!(due <= Instant::now(), "buffered events are due now");

    session
        .tick()
        .expect("the drain that the deadline asked for");
    assert!(
        session
            .next_deadline()
            .is_none_or(|due| due > Instant::now()),
        "the drain emptied the buffer: nothing is due now"
    );
    other
        .delete_property(root, probe)
        .expect("delete the probe property");
    other.sync().expect("sync the cleanup");
}

/// The session's descriptor mirrors readiness nobody has read yet.
///
/// Every read the driver does itself, a tick, an event drain or an inventory
/// read, consumes the event that woke the descriptor, so the descriptor must
/// go quiet again, and the next event must wake it anew. A wake byte that
/// outlives the read wakes the loop for nothing; a relay that is never
/// re-armed leaves every later event unannounced.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_session_fd_tracks_live_readiness_across_reads() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let (other, screen_num) = common::connect();
    let root = other.setup().roots[screen_num].root;
    let probe = other
        .intern_atom(false, b"_TESSERA_WAKE_LIVE_PROBE")
        .expect("intern the probe atom")
        .reply()
        .expect("probe atom")
        .atom;
    let wake = session
        .wake_fd()
        .expect("the X11 session has a descriptor")
        .try_clone_to_owned()
        .expect("duplicate the session's fd");
    assert!(
        wait_for(common::DEADLINE, || {
            session.tick().expect("drain tick");
            !readable(&wake, QUIET_TIMEOUT)
        }),
        "the session never went quiet"
    );

    // One event per read path, back to back: after each read the descriptor
    // is quiet, and the event after it still reaches the descriptor.
    let reads: [(&str, &dyn Fn()); 3] = [
        ("tick", &|| {
            session.tick().expect("tick");
        }),
        ("event drain", &|| {
            session.events().expect("event drain");
        }),
        ("inventory read", &|| {
            session.snapshot().expect("inventory read");
        }),
    ];
    for (path, read) in reads {
        other
            .change_property8(
                PropMode::REPLACE,
                root,
                probe,
                AtomEnum::STRING,
                path.as_bytes(),
            )
            .expect("change the probe property");
        other.sync().expect("sync the other client");
        assert!(
            readable(&wake, common::DEADLINE),
            "{path}: the root PropertyNotify never reached the session's fd"
        );
        read();
        // A real desktop (profile `x11` on vm-xfce) sends unrelated X traffic that decodes to no
        // event and wakes the fd again; a stale wake byte instead survives every read, so the fd
        // must go quiet after a bounded number of re-reads.
        assert!(
            wait_for(common::DEADLINE, || {
                let quiet = !readable(&wake, QUIET_TIMEOUT);
                if !quiet {
                    read();
                }
                quiet
            }),
            "{path}: the fd is still readable after the read consumed the event"
        );
    }

    other
        .delete_property(root, probe)
        .expect("delete the probe property");
    other.sync().expect("sync the cleanup");
}
