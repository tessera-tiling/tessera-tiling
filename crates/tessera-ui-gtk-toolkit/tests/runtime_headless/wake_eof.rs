// SPDX-License-Identifier: GPL-3.0-or-later
//! When every `WakeTrigger` is dropped while the registration lives, the wake
//! socket must not spin the main loop: no callback runs and the loop goes idle.
//!
//! Headless: runs on the binary's one GTK thread (`test_synced`), the thread that owns the default main context.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn dropping_every_trigger_does_not_spin_the_wake_source() {
    gtk4::test_synced(|| {
        let application = crate::plain_application::plain_application();
        let calls = Rc::new(Cell::new(0_u32));
        let seen = Rc::clone(&calls);
        let (registration, trigger) = application
            .timers()
            .register_wake(Box::new(move || {
                seen.set(seen.get() + 1);
                true
            }))
            .expect("a wake source registers");
        drop(trigger);

        let context = gtk4::glib::MainContext::default();
        let until = Instant::now() + Duration::from_millis(200);
        while Instant::now() < until {
            context.iteration(false);
        }
        assert_eq!(calls.get(), 0, "an EOF on the wake socket is not a wake-up");
        drop(registration);
    });
}
