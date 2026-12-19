// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Every X write that queues an event leaves the loop a reason to wake.
//!
//! The shared rule `session.event-without-wake` drains the queue, runs one write, and requires
//! the wake descriptor to be readable (or a deadline due) before the event is drained. The test
//! below edits the keyboard mapping from another client, which the session reports as
//! `KeyboardLayoutChanged`. It needs the private X display; run it through
//! the `x11` live session runs `cargo test -p tessera-backend-x11 --test smoke_x11 x11_event_wake::`.

use crate::common;

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::BackendEvent;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;

/// Whether the descriptor is readable right now. Polling leaves the byte in place, so the
/// session settles its own wake when it drains.
fn readable(fd: BorrowedFd<'_>) -> bool {
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let now = Timespec::try_from(Duration::ZERO).expect("poll timeout");
    poll(&mut fds, Some(&now)).expect("poll the wake descriptor") == 1
        && fds[0].revents().contains(PollFlags::IN)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_keymap_edit_that_queues_an_event_wakes_the_loop() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let display = common::display();
    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    let session = registry.select(None).expect("live Xfwm4 session");
    assert!(session.driver().wake_fd().is_some());
    // What the session selected before this test acted is not under test.
    let _ = session.events().expect("drain startup events");

    let (connection, _) = common::connect();
    let setup = connection.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let mapping = connection
        .get_keyboard_mapping(min, max - min + 1)
        .expect("send GetKeyboardMapping")
        .reply()
        .expect("GetKeyboardMapping reply");
    let per = usize::from(mapping.keysyms_per_keycode);
    let row = mapping
        .keysyms
        .chunks(per)
        .position(|keysyms| keysyms.iter().all(|&keysym| keysym == 0))
        .expect("the test keymap has a keycode without symbols");
    let keycode = min + row as u8;
    let original = mapping.keysyms[row * per..(row + 1) * per].to_vec();
    let mut edited = original.clone();
    edited[0] = 0x61; // the keysym `a`
    let _restore = common::restore_keycode(display, keycode, mapping.keysyms_per_keycode, original);

    // The loop reads its deadline and its descriptor before it sleeps in `poll`. A deadline read
    // after the write would be `now` whenever the session had already buffered the event, so
    // only the descriptor and the deadline taken here may vouch for the wake.
    let driver = session.driver();
    let slept_until = driver.next_deadline();
    assert!(
        slept_until.is_none_or(|deadline| deadline > Instant::now()),
        "a due deadline before the write would keep the loop awake: {slept_until:?}"
    );
    connection
        .change_keyboard_mapping(1, keycode, mapping.keysyms_per_keycode, &edited)
        .expect("send ChangeKeyboardMapping")
        .check()
        .expect("change the keymap");
    let fd = driver.wake_fd().expect("the session has a wake descriptor");
    let woke = common::wait_for(common::DEADLINE, || {
        readable(fd) || slept_until.is_some_and(|deadline| deadline <= Instant::now())
    });
    assert!(
        woke,
        "session.event-without-wake: a loop asleep on the descriptor never woke"
    );

    let mut seen = Vec::new();
    common::wait_until(
        "KeyboardLayoutChanged after the keymap edit",
        common::DEADLINE,
        || {
            seen.extend(session.events().expect("drain events"));
            seen.clone()
        },
        |events| events.contains(&BackendEvent::KeyboardLayoutChanged),
    );
}
