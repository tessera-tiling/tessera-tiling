// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use std::cell::Cell;
use std::rc::Rc;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::{AppLifecycle, Timers};
use tessera_ui_qt::QtRuntime;

crate::support::qt_tests! {
    fn a_trigger_runs_on_the_ui_thread_and_after_the_loop_does_nothing() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("wake_trigger");
            return;
        }
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("wake_trigger", "Qt could not start offscreen");
            return;
        };
        let runtime = Rc::new(runtime);
        let ui_thread = std::thread::current().id();
        let calls = Rc::new(Cell::new(0_u32));
        let (seen, quitter) = (Rc::clone(&calls), Rc::clone(&runtime));
        let (registration, trigger) = runtime
            .register_wake(Box::new(move || {
                assert_eq!(std::thread::current().id(), ui_thread);
                seen.set(seen.get() + 1);
                quitter.quit();
                true
            }))
            .expect("a wake source registers");

        let posted = trigger.clone();
        std::thread::spawn(move || posted.trigger())
            .join()
            .expect("posting does not panic off the UI thread");
        assert_eq!(calls.get(), 0, "posting never runs the callback inline");

        runtime.run(&[]);
        assert_eq!(calls.get(), 1, "the loop ran the pending post once");

        trigger.trigger();
        drop(registration);
        trigger.trigger();
        assert_eq!(calls.get(), 1, "after the loop and the drop nothing runs");

        // A post queued before the registration drops never runs its callback.
        let late = Rc::new(Cell::new(0_u32));
        let seen = Rc::clone(&late);
        let (registration, trigger) = runtime
            .register_wake(Box::new(move || {
                seen.set(seen.get() + 1);
                true
            }))
            .expect("a second wake source registers");
        trigger.trigger();
        drop(registration);
        let quitter = Rc::clone(&runtime);
        runtime.once_after(
            std::time::Duration::from_millis(100),
            Box::new(move || quitter.quit()),
        );
        runtime.run(&[]);
        assert_eq!(late.get(), 0, "a queued wake after unregistering ran");
    }
}
