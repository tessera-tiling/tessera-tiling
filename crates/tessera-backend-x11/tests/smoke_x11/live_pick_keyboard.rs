// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 pick keyboard test: during a pick only Escape is intercepted, and a stalled pick leaves the keyboard usable.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11_pick live_pick_keyboard::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.

use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::common;

use common::pick::{assert_pick_released, begin_pick, pick_end, xdotool, xdotool_available};
use common::{keycode_of, select_xfwm4};

use common::wait_for;
use tessera_backend::BackendEvent;
use tessera_backend::timing::PICK_TIMEOUT;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt, CreateWindowAux, EventMask, GrabMode, GrabStatus, PropMode, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// A window that has the keyboard focus and records the keys it receives, as
/// the window the reader was typing in before a pick started.
///
/// Pattern: none. It is a drop guard.
struct KeyProbe {
    connection: RustConnection,
    window: Window,
}

impl KeyProbe {
    fn new() -> Self {
        let (connection, screen_num) = common::connect();
        let root = connection.setup().roots[screen_num].root;
        let window = connection.generate_id().expect("window id");
        // An ordinary client: the window manager frames it and gives it the
        // focus, as it does for the window a reader types in.
        connection
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                root,
                600,
                600,
                200,
                100,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS),
            )
            .expect("create probe window");
        connection
            .change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                b"tessera-live-key-probe",
            )
            .expect("set WM_NAME");
        connection.map_window(window).expect("map probe window");
        connection.sync().expect("sync");
        let probe = Self { connection, window };
        probe.focus();
        probe
    }

    /// Gives the window the focus again through the window manager, and waits
    /// until the server says it has it: the focus may have moved meanwhile.
    fn focus(&self) {
        let focused = wait_for(common::DEADLINE, || {
            let activated = xdotool(&["windowactivate", &self.window.to_string()]).wait();
            assert!(activated.expect("xdotool windowactivate").success());
            sleep(Duration::from_millis(100));
            self.connection
                .get_input_focus()
                .expect("get input focus")
                .reply()
                .expect("input focus reply")
                .focus
                == self.window
        });
        assert!(focused, "the probe window never got the focus");
    }

    /// The keycodes of the key presses the window gets within `within`.
    fn key_presses(&self, within: Duration) -> Vec<u8> {
        let deadline = Instant::now() + within;
        let mut keycodes = Vec::new();
        while Instant::now() < deadline {
            while let Some(event) = self.connection.poll_for_event().expect("poll") {
                if let x11rb::protocol::Event::KeyPress(press) = event {
                    keycodes.push(press.detail);
                }
            }
            sleep(common::POLL);
        }
        keycodes
    }
}

impl Drop for KeyProbe {
    fn drop(&mut self) {
        let _ = self.connection.destroy_window(self.window);
        let _ = self.connection.flush();
    }
}

const XK_ESCAPE: u32 = 0xff1b;
const XK_A: u32 = 0x61;

/// During a pick only Escape is intercepted: a key the reader types still
/// reaches the window that has the focus, and Escape cancels the pick with
/// NumLock on and off.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn during_a_pick_only_escape_is_intercepted() {
    if !xdotool_available("during_a_pick_only_escape_is_intercepted") {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    let probe = KeyProbe::new();
    let (connection, _) = common::connect();
    let (escape, letter) = (
        keycode_of(&connection, XK_ESCAPE),
        keycode_of(&connection, XK_A),
    );

    begin_pick(&session);
    assert!(
        xdotool(&["key", "a"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    assert_eq!(
        probe.key_presses(Duration::from_millis(500)),
        vec![letter],
        "a key other than Escape reaches the focused window during a pick"
    );
    assert_eq!(
        pick_end(&session, Duration::from_millis(300)),
        None,
        "a letter does not end the pick"
    );
    assert!(
        xdotool(&["key", "Escape"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    assert_eq!(
        pick_end(&session, Duration::from_secs(2)),
        Some(BackendEvent::PickCancelled),
        "Escape cancels the pick"
    );
    assert_eq!(
        probe.key_presses(Duration::from_millis(300)),
        Vec::<u8>::new(),
        "Escape ({escape}) went to the pick, not to the focused window"
    );
    assert_pick_released();

    // With a lock modifier on, Escape still reaches the pick.
    assert!(
        xdotool(&["key", "Num_Lock"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    begin_pick(&session);
    assert!(
        xdotool(&["key", "Escape"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    let ended = pick_end(&session, Duration::from_secs(2));
    // Put the lock back whatever the outcome.
    assert!(
        xdotool(&["key", "Num_Lock"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    assert_eq!(
        ended,
        Some(BackendEvent::PickCancelled),
        "Escape cancels with NumLock on"
    );
    assert_pick_released();
}

/// The child half of [`a_stalled_pick_leaves_the_keyboard_usable`]: a process
/// that holds a pick and then never drains its events again, like a GTK main
/// loop that blocked. It does nothing unless the parent asks for it.
#[test]
#[ignore = "Child test process used by a_stalled_pick_leaves_the_keyboard_usable; helper exits unless parent sets TESSERA_LIVE_PICK_HOLDER."]
fn a_pick_holder_for_the_stall_test() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if std::env::var_os("TESSERA_LIVE_PICK_HOLDER").is_none() {
        return;
    }
    let session = select_xfwm4();
    begin_pick(&session);
    println!("HOLDING");
    loop {
        // Never reached once the parent stops this process.
        let _ = session.events();
        sleep(Duration::from_millis(50));
    }
}

/// Sends `signal` to `child`.
fn signal(child: &Child, signal: &str) {
    let status = Command::new("kill")
        .args([&format!("-{signal}"), &child.id().to_string()])
        .status()
        .expect("kill must be on the PATH");
    assert!(status.success(), "kill -{signal} {}", child.id());
}

/// Continues and kills the child holder, even when the test fails.
///
/// Pattern: none. It is a drop guard.
struct Holder(Child);

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-CONT", &self.0.id().to_string()])
            .stderr(std::process::Stdio::null())
            .status();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A main loop that stalls during a pick must not take the keyboard with it
/// (a SIGSTOPped process kept the grabs held 11 s later). The
/// pointer grab stays until the process ends, which X cannot time out; the
/// keyboard is only grabbed passively, on Escape.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_stalled_pick_leaves_the_keyboard_usable() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use std::io::{BufRead, BufReader};

    let probe = KeyProbe::new();
    let (connection, screen_num) = common::connect();
    let root = connection.setup().roots[screen_num].root;
    let letter = keycode_of(&connection, XK_A);
    let mut holder = Holder(
        Command::new(std::env::current_exe().expect("the test binary"))
            .args([
                "--ignored",
                "--exact",
                "live_pick_keyboard::a_pick_holder_for_the_stall_test",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TESSERA_LIVE_PICK_HOLDER", "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("start the pick holder"),
    );
    let mut lines = BufReader::new(holder.0.stdout.take().expect("holder stdout")).lines();
    assert!(
        lines.any(|line| line.is_ok_and(|line| line.ends_with("HOLDING"))),
        "the holder never began its pick"
    );

    signal(&holder.0, "STOP");
    // Past the deadline the main loop would have enforced.
    sleep(PICK_TIMEOUT + Duration::from_secs(1));
    // The window manager may have moved the focus meanwhile.
    probe.focus();
    assert!(
        xdotool(&["key", "a"])
            .wait()
            .expect("xdotool key")
            .success()
    );
    assert_eq!(
        probe.key_presses(Duration::from_millis(500)),
        vec![letter],
        "the keyboard still works for another client while the pick is stalled"
    );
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
    assert_eq!(
        keyboard,
        GrabStatus::SUCCESS,
        "another client can grab the keyboard"
    );

    // What X cannot time out: the pointer grab lasts as long as the process.
    let pointer = |connection: &RustConnection| {
        let status = connection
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
        connection
            .ungrab_pointer(x11rb::CURRENT_TIME)
            .expect("ungrab pointer");
        connection.sync().expect("sync");
        status
    };
    assert_eq!(
        pointer(&connection),
        GrabStatus::ALREADY_GRABBED,
        "the stalled process still holds the pointer"
    );
    // ... and it is released when the process ends.
    holder.0.kill().expect("kill the holder");
    holder.0.wait().expect("reap the holder");
    assert!(
        wait_for(Duration::from_secs(2), || pointer(&connection)
            == GrabStatus::SUCCESS),
        "the pointer grab outlived the process"
    );
}
