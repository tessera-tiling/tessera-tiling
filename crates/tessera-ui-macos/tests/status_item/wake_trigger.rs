// SPDX-License-Identifier: GPL-3.0-or-later
//! A wake trigger posted from another thread before the loop starts runs the callback on the
//! main thread once the loop runs, never inline and never on the posting thread; a trigger
//! after the loop ended or the registration was dropped neither panics nor runs it.
//! `harness = false`: AppKit must run on the process main thread, which libtest never gives a
//! test. Needs a logged-in macOS session; it opens no window.

#[cfg(target_os = "macos")]
pub fn run() {
    use std::cell::Cell;
    use std::rc::Rc;

    use tessera_ui::{AppLifecycle, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    let adapter = Rc::new(AppKitRuntimeAdapter::new());
    let main_thread = std::thread::current().id();
    let calls = Rc::new(Cell::new(0_u32));
    let (seen, quitter) = (Rc::clone(&calls), Rc::clone(&adapter));
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            assert_eq!(std::thread::current().id(), main_thread);
            seen.set(seen.get() + 1);
            quitter.quit();
            true
        }))
        .expect("wake registers");

    let posted = trigger.clone();
    std::thread::spawn(move || posted.trigger())
        .join()
        .expect("posting does not panic off the main thread");
    assert_eq!(
        calls.get(),
        0,
        "posting never runs the callback off the loop"
    );

    assert_eq!(adapter.run(&[]), 0, "run returns 0 after quit");
    assert_eq!(calls.get(), 1);

    // After the loop ended: nothing runs and nothing panics.
    trigger.trigger();
    drop(registration);
    trigger.trigger();
    assert_eq!(calls.get(), 1);

    let run_briefly = || {
        let quitter = Rc::clone(&adapter);
        adapter.once_after(
            std::time::Duration::from_millis(150),
            Box::new(move || quitter.quit()),
        );
        adapter.run(&[]);
    };

    // Every trigger dropped while the registration lives: no EOF spin, no callback.
    let idle = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&idle);
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            true
        }))
        .expect("wake registers");
    drop(trigger);
    run_briefly();
    assert_eq!(idle.get(), 0, "dropping every trigger never wakes the loop");
    drop(registration);

    // A trigger posted, then the registration dropped before the loop runs: nothing runs.
    let late = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&late);
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            true
        }))
        .expect("wake registers");
    trigger.trigger();
    drop(registration);
    run_briefly();
    assert_eq!(late.get(), 0, "an unregistered wake never runs");
    println!("test wake_trigger_before_start_and_after_end ... ok");
}
