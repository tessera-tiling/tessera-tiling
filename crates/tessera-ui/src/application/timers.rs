// SPDX-License-Identifier: GPL-3.0-or-later
//! Timers and cross-thread wake-ups on the provider's main context.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use super::lifecycle::UiRuntimeError;

/// UI-thread lifetime guard. Dropping it cancels queued and future wake-ups.
pub struct WakeRegistration {
    active: Arc<AtomicBool>,
    unregister: Option<Box<dyn FnOnce()>>,
}

/// The only cross-thread part of a wake registration. Posting is always asynchronous.
#[derive(Clone)]
pub struct WakeTrigger {
    active: Arc<AtomicBool>,
    post: Arc<dyn Fn() + Send + Sync>,
}

impl WakeRegistration {
    /// Providers supply an asynchronous post and UI-thread source teardown.
    pub fn new(
        post: impl Fn() + Send + Sync + 'static,
        unregister: impl FnOnce() + 'static,
    ) -> (Self, WakeTrigger) {
        let active = Arc::new(AtomicBool::new(true));
        (
            Self {
                active: Arc::clone(&active),
                unregister: Some(Box::new(unregister)),
            },
            WakeTrigger {
                active,
                post: Arc::new(post),
            },
        )
    }
}

impl Drop for WakeRegistration {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        if let Some(unregister) = self.unregister.take() {
            unregister();
        }
    }
}

impl WakeTrigger {
    /// Queues work on the provider's UI thread; a cancelled source is a silent no-op.
    pub fn trigger(&self) {
        if self.active.load(Ordering::Acquire) {
            (self.post)();
        }
    }
}

/// Timer and wake sources of the provider's main context, all below input and painting.
pub trait Timers {
    /// Runs `callback` every `interval` until it returns `false`.
    /// A provider without a timer source drops the request unrun.
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>);
    /// Registers a UI-thread callback, returning its lifetime guard and cross-thread trigger.
    /// Posting never runs inline, including before the loop starts. Returning `false`,
    /// dropping the guard or ending the loop unregisters it; later triggers do nothing.
    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError>;
    /// Runs `callback` once after `delay`. Same as [`Timers::every`]: a provider
    /// without a timer source drops the request unrun.
    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>);
}

#[cfg(test)]
mod tests {
    use super::WakeRegistration;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn wake_trigger_only_queues_and_unregistering_discards_pending_work() {
        let (send, receive) = std::sync::mpsc::channel();
        let active = Rc::new(Cell::new(true));
        let cancelled = Rc::clone(&active);
        let (registration, trigger) = WakeRegistration::new(
            move || {
                let _ = send.send(());
            },
            move || cancelled.set(false),
        );
        let calls = Rc::new(Cell::new(0));
        let seen = Rc::clone(&calls);
        let ui_thread = std::thread::current().id();
        let callback = move || {
            assert_eq!(std::thread::current().id(), ui_thread);
            seen.set(seen.get() + 1);
        };
        std::thread::spawn({
            let trigger = trigger.clone();
            move || trigger.trigger()
        })
        .join()
        .unwrap();
        assert_eq!(calls.get(), 0, "posting never calls inline");
        receive.try_recv().unwrap();
        if active.get() {
            callback();
        }
        assert_eq!(calls.get(), 1);
        trigger.trigger();
        drop(registration);
        receive.try_recv().unwrap();
        if active.get() {
            callback();
        }
        trigger.trigger();
        assert!(receive.try_recv().is_err());
        assert_eq!(calls.get(), 1);
    }
}
