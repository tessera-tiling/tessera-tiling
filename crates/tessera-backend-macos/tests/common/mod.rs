// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers for observed sessions, whose inventory a worker reads off the ticking thread.
#![allow(
    dead_code,
    reason = "each test binary compiles this module and uses a subset"
)]

/// Carbon virtual key codes used by macOS backend tests.
pub const ESCAPE_KEYCODE: u32 = 53;
pub const RETURN_KEYCODE: u32 = 36;

use std::time::{Duration, Instant};

use tessera_backend::registry::{BackendTick, SessionDriver};
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::client::{AxClient, AxWindowSnapshot};
use tessera_backend_macos::mock::ax_window;
use tessera_core::geometry::Rect;

/// Ticks until `done` accepts a tick, waiting on the worker's published read (a condition
/// variable) between ticks; returns that tick with the events of the ticks before it. A tick
/// that consumes a read leaves none waiting, so the wait ends at the next one: the
/// follow-up read for a notification, or the heartbeat.
pub fn tick_until<C: AxClient>(
    session: &MacOsAxSession<C>,
    mut done: impl FnMut(&BackendTick) -> bool,
) -> BackendTick {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut events = Vec::new();
    loop {
        let mut tick = session.tick().expect("tick");
        events.append(&mut tick.events);
        if done(&tick) {
            tick.events = events;
            return tick;
        }
        assert!(
            session.wait_inventory(deadline),
            "no inventory read within 5 s"
        );
    }
}

/// Ticks until one carries a snapshot (the worker finished a read).
pub fn tick_until_snapshot<C: AxClient>(session: &MacOsAxSession<C>) -> BackendTick {
    tick_until(session, |tick| tick.snapshot.is_some())
}

/// A window of `com.example.app` with `frame`.
pub fn window(id: u64, frame: Rect) -> AxWindowSnapshot {
    AxWindowSnapshot {
        frame,
        ..ax_window(id)
    }
}

/// AppKit's bottom-left global frame as the top-left one the window server reports.
#[cfg(target_os = "macos")]
pub fn top_left(frame: objc2_foundation::NSRect, primary_height: f64) -> Rect {
    Rect::new(
        frame.origin.x.round() as i32,
        (primary_height - (frame.origin.y + frame.size.height)).round() as i32,
        frame.size.width.round() as u32,
        frame.size.height.round() as u32,
    )
    .expect("a frame is not empty")
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn an_appkit_frame_flips_to_the_top_left_space_and_rounds() {
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        use tessera_core::geometry::Rect;

        use super::top_left;

        // The screen sitting on AppKit's origin: its top edge is the primary height.
        assert_eq!(
            top_left(
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1440.0, 900.0)),
                900.0
            ),
            Rect::new(0, 0, 1440, 900).expect("rect")
        );
        // A window above the bottom edge: y counts down from the primary height, rounded.
        assert_eq!(
            top_left(
                NSRect::new(NSPoint::new(10.4, 50.6), NSSize::new(400.0, 300.0)),
                900.0
            ),
            Rect::new(10, 549, 400, 300).expect("rect")
        );
    }
}
