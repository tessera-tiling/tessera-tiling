// SPDX-License-Identifier: GPL-3.0-or-later
//! Live pick helpers shared by the pick suites. Pattern: none. Plain helpers.
#![allow(
    dead_code,
    reason = "each test binary uses a different subset of this module"
)]

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::{BackendEvent, BackendSession};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, EventMask, GrabMode, GrabStatus};
use x11rb::wrapper::ConnectionExt as _;

use super::{connect, test_env};

/// Drains the session until the running pick ends; `None` when it did not
/// end within `within`.
pub fn pick_end(session: &BackendSession, within: Duration) -> Option<BackendEvent> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        let ended = session
            .events()
            .expect("the session drains its events")
            .into_iter()
            .find(|event| {
                matches!(
                    event,
                    BackendEvent::WindowPicked { .. } | BackendEvent::PickCancelled
                )
            });
        if ended.is_some() {
            return ended;
        }
        let next = session
            .driver()
            .next_deadline()
            .map_or(deadline, |due| due.min(deadline));
        let timeout = Timespec::try_from(next.saturating_duration_since(Instant::now()))
            .expect("pick poll timeout");
        let fd = session.wake_fd().expect("the X11 wake descriptor");
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        poll(&mut fds, Some(&timeout)).expect("wait for X11 pick input");
    }
    None
}

pub fn begin_pick(session: &BackendSession) {
    session
        .picker()
        .expect("Xfwm4 offers the picker")
        .begin_pick()
        .expect("the pick grabs the pointer and Escape");
}

/// Whether `xdotool` runs. A missing tool prints `UNRUN` and the test returns,
/// unless `TESSERA_REQUIRE_TOOLS` (a comma-separated list, or `all`) names it:
/// then the test fails, so CI cannot turn the check into a silent skip.
pub fn xdotool_available(test: &str) -> bool {
    if Command::new("xdotool")
        .arg("version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        return true;
    }
    test_env::unrun(test, "xdotool", "xdotool is not installed");
    false
}

pub fn xdotool(arguments: &[&str]) -> Child {
    Command::new("xdotool")
        .args(arguments)
        .spawn()
        .expect("xdotool must be on the PATH")
}

/// Another client can grab the pointer and the keyboard, so the pick let go.
pub fn assert_pick_released() {
    let (connection, screen_num) = connect();
    let root = connection.setup().roots[screen_num].root;
    let pointer = connection
        .grab_pointer(
            false,
            root,
            EventMask::NO_EVENT,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        )
        .expect("grab pointer")
        .reply()
        .expect("grab pointer reply")
        .status;
    let keyboard = connection
        .grab_keyboard(
            false,
            root,
            x11rb::CURRENT_TIME,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .expect("grab keyboard")
        .reply()
        .expect("grab keyboard reply")
        .status;
    connection
        .ungrab_keyboard(x11rb::CURRENT_TIME)
        .expect("ungrab keyboard");
    connection
        .ungrab_pointer(x11rb::CURRENT_TIME)
        .expect("ungrab pointer");
    connection.sync().expect("sync");
    assert_eq!(
        (pointer, keyboard),
        (GrabStatus::SUCCESS, GrabStatus::SUCCESS),
        "the pick must release the pointer and the keyboard"
    );
}
