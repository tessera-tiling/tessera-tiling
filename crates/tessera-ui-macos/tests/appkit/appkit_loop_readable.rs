// SPDX-License-Identifier: GPL-3.0-or-later
//! A wake trigger fires the registered callback once per drained post on the real
//! `NSApplication` run loop and re-arms its one-shot source. `harness = false`: AppKit must
//! run on the process main thread, which libtest never gives a test. Needs a logged-in macOS
//! session; it opens no window.

#[cfg(target_os = "macos")]
pub fn run() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use tessera_ui::{AppLifecycle, Timers, WakeTrigger};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    let adapter = Rc::new(AppKitRuntimeAdapter::new());
    let fires = Rc::new(Cell::new(0_u8));
    let trigger_slot: Rc<RefCell<Option<WakeTrigger>>> = Rc::default();
    let (seen, quitter, again) = (
        Rc::clone(&fires),
        Rc::clone(&adapter),
        Rc::clone(&trigger_slot),
    );
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            if seen.get() == 2 {
                quitter.quit();
            } else if let Some(trigger) = again.borrow().as_ref() {
                // Fires again only if the one-shot source was re-armed.
                trigger.trigger();
            }
            true
        }))
        .expect("wake registers");
    *trigger_slot.borrow_mut() = Some(trigger.clone());
    trigger.trigger();
    assert_eq!(fires.get(), 0, "posting never runs the callback inline");
    assert_eq!(adapter.run(&[]), 0, "run returns 0 after quit");
    assert_eq!(fires.get(), 2, "one fire per post, re-armed once");
    drop(registration);
    trigger.trigger();
    trigger_slot.borrow_mut().take();
    println!("test wake_fires_once_per_post_and_rearms ... ok");
}
