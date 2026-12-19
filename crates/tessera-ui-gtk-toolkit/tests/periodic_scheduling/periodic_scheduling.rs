// SPDX-License-Identifier: GPL-3.0-or-later
//! A periodic callback must never starve the GTK frame clock.
//!
//! The controller polls the backend from the GTK main context. A poll that
//! takes longer than its interval is ready again the moment it returns, and
//! GLib only dispatches the highest priority that is ready: at the default
//! priority such a poll keeps GDK's redraw source (priority 120) from ever
//! running, so no window paints a single frame.
//!
//! Headless: the test only needs the default GLib main context, which this
//! binary owns because it holds a single test.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib::{self, ControlFlow, Priority};

/// What the main context dispatched, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dispatched {
    Tick,
    Redraw,
}

/// Main-context iterations the test runs: a count, not a duration, so a loaded host
/// changes how long the test takes and never what it sees.
const ITERATIONS: usize = 12;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_slow_periodic_callback_does_not_starve_the_redraw_source() {
    const INTERVAL: Duration = Duration::ZERO;

    let context = glib::MainContext::default();
    let _owner = context
        .acquire()
        .expect("this binary has one test, so nothing else owns the default context");

    let log = Rc::new(RefCell::new(Vec::new()));
    let application = crate::plain_application::plain_application();
    application.timers().every(
        INTERVAL,
        Box::new({
            let log = Rc::clone(&log);
            move || {
                log.borrow_mut().push(Dispatched::Tick);
                // Zero interval: the timer is due again the moment it returns, like a backend
                // snapshot that outlasts its interval.
                // Stands in for the frame clock: each tick makes one redraw due at GDK's redraw
                // priority.
                glib::idle_add_local_full(Priority::from(gtk4::gdk::PRIORITY_REDRAW as i32), {
                    let log = Rc::clone(&log);
                    move || {
                        log.borrow_mut().push(Dispatched::Redraw);
                        ControlFlow::Break
                    }
                });
                true
            }
        }),
    );

    for _ in 0..ITERATIONS {
        context.iteration(true);
    }

    let log = log.borrow();
    // A redraw due between two ticks must run before the second tick; a callback at the
    // default priority is due again the moment it returns, so the redraw never runs.
    assert!(
        log.windows(3)
            .any(|w| w == [Dispatched::Tick, Dispatched::Redraw, Dispatched::Tick]),
        "a periodic callback that outlasts its interval starved the redraw source: {log:?}"
    );
}
