// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared harness for the macOS tests that drive a session over the mock Accessibility client:
//! the standard window and built-in display it lists, and the waits on its worker thread.
//!
//! macOS only; each test file includes this with `#[path]`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input};
use tessera_backend::WindowId;
use tessera_backend::facets::OutputId;
use tessera_backend_macos::client::{
    AxAttribute, AxDisplaySnapshot, AxNotification, AxWindowKind, AxWindowSnapshot,
};
use tessera_backend_macos::mock::MockAxClient;
use tessera_core::geometry::{RationalScale, Rect, Rotation};

pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("rect")
}

/// A standard, movable and resizable window of `app` (`app_id`, `executable`, `app_name`).
pub fn standard_window(
    id: u64,
    pid: u32,
    app: (&str, &str, &str),
    title: String,
    frame: Rect,
    focused: bool,
) -> AxWindowSnapshot {
    AxWindowSnapshot {
        window_id: WindowId::new(id),
        pid: Some(pid),
        app_id: app.0.to_owned(),
        executable: app.1.to_owned(),
        app_name: app.2.to_owned(),
        title,
        frame,
        focused,
        focused_in_app: focused,
        minimized: false,
        off_space: false,
        fullscreen: false,
        kind: AxWindowKind::Standard,
        modal: false,
        resizable: true,
        movable: true,
        settable_attributes: HashSet::from([AxAttribute::Position, AxAttribute::Size]),
    }
}

/// Height in points of the built-in display's menu bar (with the notch): where the work area starts.
pub const MENU_BAR: i32 = 39;

/// The 2x built-in display, 1800x1169 with a [`MENU_BAR`] tall menu bar.
#[allow(dead_code)]
pub fn builtin_display() -> AxDisplaySnapshot {
    AxDisplaySnapshot {
        size_mm: (0, 0),
        output_id: OutputId::from_stable_key("builtin"),
        name: "builtin".to_owned(),
        full_area: rect(0, 0, 1800, 1169),
        work_area: Ok(rect(0, MENU_BAR, 1800, 1169 - MENU_BAR as u32)),
        primary: true,
        scale: Ok(RationalScale::new(2, 1).expect("2x")),
        builtin: true,
        rotation: Ok(Rotation::Normal),
        edid_numbers: tessera_backend::Redacted::default(),
        uuid: Some("builtin".to_owned()),
    }
}

/// The reads for the notifications of a step have run and the last one waits for the next
/// tick. The worker starts one read per request and publishes it before the next: once a
/// read has started, one more notification forces a second, and that one starting means the
/// first is published.
pub fn publish_barrier(client: &MockAxClient, before: usize, id: u64) {
    wait_for_reads(client, before + 1);
    client.emit(AxNotification::WindowMetadataChanged(WindowId::new(id)));
    wait_for_reads(client, before + 2);
}

/// Waits until the mock has been asked for `reads` window lists in all; bounded.
pub fn wait_for_reads(client: &MockAxClient, reads: usize) {
    assert!(
        client.wait_windows_calls(reads, Duration::from_secs(5)),
        "the worker never read"
    );
}

/// Sleeps until the backend wakes the loop (the worker published a read) or `deadline`.
fn wait_wake(session: &App, deadline: Instant, what: &str) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let left = deadline.saturating_duration_since(Instant::now());
    assert!(!left.is_zero(), "never saw {what}");
    let fd = session
        .wake_fd()
        .expect("an observed session has a wake descriptor");
    let timeout = Timespec::try_from(left).expect("timeout");
    let _ = poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&timeout));
}

/// Ticks until `done`: an observed session publishes its inventory from a worker, so the tick
/// that reacts to a change is not fixed. Bounded; the assertions that follow stay exact.
pub fn tick_until(session: &mut App, what: &str, mut done: impl FnMut(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        session.handle(Input::Tick).result.expect("tick");
        if done(session) {
            return;
        }
        wait_wake(session, deadline, what);
    }
}
