// SPDX-License-Identifier: GPL-3.0-or-later
//! A wake trigger only posts: the callback runs on the UI thread when its main
//! context iterates, never inside `trigger()` or on the posting thread, and a
//! trigger after the registration is dropped does nothing and does not panic.
//!
//! Headless; one test per binary keeps every GTK object on the thread that opened it.

use std::cell::Cell;
use std::rc::Rc;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_trigger_runs_the_callback_on_the_ui_thread_and_after_drop_does_nothing() {
    let application = crate::plain_application::plain_application();
    let ui_thread = std::thread::current().id();
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&calls);
    let (registration, trigger) = application
        .timers()
        .register_wake(Box::new(move || {
            assert_eq!(std::thread::current().id(), ui_thread);
            seen.set(seen.get() + 1);
            true
        }))
        .expect("a wake source registers");
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}

    // Before the loop runs: queued, never inline, never on the posting thread.
    trigger.trigger();
    let posted = trigger.clone();
    std::thread::spawn(move || posted.trigger())
        .join()
        .expect("posting does not panic off the UI thread");
    assert_eq!(calls.get(), 0, "posting never runs the callback inline");
    while context.iteration(false) {}
    assert_eq!(
        calls.get(),
        1,
        "pending posts coalesce into one UI-thread run"
    );

    drop(registration);
    trigger.trigger();
    while context.iteration(false) {}
    assert_eq!(calls.get(), 1, "a trigger after unregistering is a no-op");

    // A post queued before the registration drops never reaches its callback.
    let late = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&late);
    let (registration, trigger) = application
        .timers()
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            true
        }))
        .expect("a second wake source registers");
    while context.iteration(false) {}
    trigger.trigger();
    drop(registration);
    while context.iteration(false) {}
    assert_eq!(late.get(), 0, "a queued wake after unregistering ran");
}
