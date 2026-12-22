// SPDX-License-Identifier: GPL-3.0-or-later
//! Which applications are observed: attach, detach and the retry of an app that is not ready.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use tessera_core::ops::UNSUPPORTED_ATTACH_ATTEMPTS;

use super::*;
use crate::client::system::tracking::RetryBudget;
use crate::client::system::{AX_APP_SCAN_TIMEOUT_SECONDS, app_names, stable_app_id};

/// One app's observer and its run-loop source. Lives and dies on the observer thread.
pub(super) struct AppObserver {
    pub(super) observer: CFRetained<AXObserver>,
    source: CFRetained<CFRunLoopSource>,
    // Declared last: dropped after the observer that points at it.
    pub(super) ctx: Box<AppCtx>,
}

impl AppObserver {
    fn attach(pid: i32, app_id: String, shared: &Shared) -> Result<Self, AxError> {
        let mut raw: *mut AXObserver = std::ptr::null_mut();
        // SAFETY: `on_notification` matches `AXObserverCallback`; `raw` outlives the call.
        check(unsafe { AXObserver::create(pid, Some(on_notification), NonNull::from(&mut raw)) })?;
        // SAFETY: "Create" rule: the callee returns a +1 retained observer.
        let observer = unsafe { CFRetained::from_raw(NonNull::new(raw).ok_or(AxError::Failure)?) };
        let ctx = Box::new(AppCtx {
            shared: shared.clone(),
            subscribed: Mutex::new(Vec::new()),
            pid,
            app_id,
        });
        // SAFETY: a valid pid; the call has no other preconditions.
        let app = unsafe { AXUIElement::new_application(pid) };
        // The app answered a moment ago; one that stops now must not hold the other apps'
        // notifications for the default limit.
        // SAFETY: a live token and a positive timeout.
        check(unsafe { app.set_messaging_timeout(AX_APP_SCAN_TIMEOUT_SECONDS) })?;
        for kind in APP_NOTIFICATIONS {
            // SAFETY: valid observer, element and name; `ctx` outlives the observer.
            let code = unsafe {
                observer.add_notification(&app, &CFString::from_str(kind.name()), ctx.refcon())
            };
            // An app whose AX is not ready answers `CannotComplete`: drop the observer so the
            // a retry attaches again (`sync_apps` inserts only on `Ok`), after the backoff of
            // `RetryBudget`, which bounds the retries of `NotificationUnsupported`.
            if kind == Kind::Created
                && let Err(error) = AxError::from_code(code.0)
                && !error.registration_settled()
            {
                return Err(error);
            }
        }
        ctx.track_registered(&observer);
        // SAFETY: the observer is valid; the source stays valid while it is retained.
        let source = unsafe { observer.run_loop_source() };
        // SAFETY: reading an immutable CF constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        CFRunLoop::current()
            .ok_or(AxError::Failure)?
            .add_source(Some(&source), mode);
        Ok(Self {
            observer,
            source,
            ctx,
        })
    }

    /// Stops delivery and reports the app's windows gone.
    pub(super) fn detach(self) {
        // SAFETY: reading an immutable CF constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        if let Some(run_loop) = CFRunLoop::current() {
            run_loop.remove_source(Some(&self.source), mode);
        }
        let pid = u32::try_from(self.ctx.pid).unwrap_or(u32::MAX);
        let gone = self.ctx.lock().remove_pid(pid);
        for id in gone {
            (self.ctx.shared.sink)(AxNotification::WindowDestroyed(id));
        }
    }
}

/// A pid and whether its app answers.
type Answer = (i32, bool);

/// The observed apps, and the ones whose answer or next attempt is awaited.
pub(super) struct Apps {
    pub(super) attached: HashMap<i32, AppObserver>,
    retries: RetryBudget<i32>,
    /// Asked whether they answer; no answer came yet.
    asked: HashMap<i32, String>,
    answers: (Sender<Answer>, Receiver<Answer>),
}

impl Apps {
    pub(super) fn new() -> Self {
        Self {
            attached: HashMap::new(),
            retries: RetryBudget::new(UNSUPPORTED_ATTACH_ATTEMPTS),
            asked: HashMap::new(),
            answers: channel(),
        }
    }

    /// Whether an app that failed may be tried again.
    pub(super) fn retry_due(&self, now: Instant) -> bool {
        self.retries.due(now)
    }

    /// Brings the observed apps in line with the running regular apps. An app to attach is
    /// first asked whether it answers, on a thread of its own: this thread delivers the
    /// notifications of every other app and must not wait for a silent one.
    pub(super) fn sync(&mut self, waker: &Arc<Waker>, clock: &dyn Clock) {
        let running: HashMap<i32, String> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .to_vec()
            .into_iter()
            .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .map(|app| {
                let pid = app.processIdentifier();
                let (executable, _) = app_names(&app);
                let app_id = stable_app_id(
                    app.bundleIdentifier().map(|s| s.to_string()),
                    &executable,
                    pid.unsigned_abs(),
                );
                (pid, app_id)
            })
            .collect();
        self.retries.retain(|pid| running.contains_key(pid));
        self.asked.retain(|pid, _| running.contains_key(pid));
        let gone: Vec<i32> = self
            .attached
            .keys()
            .copied()
            .filter(|pid| !running.contains_key(pid))
            .collect();
        for app in gone.iter().filter_map(|pid| self.attached.remove(pid)) {
            app.detach();
        }
        for (pid, app_id) in running {
            if self.attached.contains_key(&pid)
                || self.asked.contains_key(&pid)
                || !self.retries.should_try(&pid, clock.now())
            {
                continue;
            }
            let (answers, waker) = (self.answers.0.clone(), waker.clone());
            if ask(
                move || answers_ax(pid),
                move |answered| {
                    let _ = answers.send((pid, answered));
                    waker.wake();
                },
            ) {
                self.asked.insert(pid, app_id);
            } else {
                self.retries.record_failure(pid, false, clock.now());
            }
        }
    }

    /// Attaches the apps that answered. Their windows are subscribed when the session's
    /// inventory read registers them (`track_registered`); one may have opened before the
    /// subscription, so the attach asks for that read.
    pub(super) fn attach_answered(&mut self, shared: &Shared, clock: &dyn Clock) {
        while let Ok((pid, answered)) = self.answers.1.try_recv() {
            // An app that ended meanwhile is not asked about any more.
            let Some(app_id) = self.asked.remove(&pid) else {
                continue;
            };
            let attached = if answered {
                AppObserver::attach(pid, app_id, shared)
            } else {
                Err(AxError::CannotComplete)
            };
            match attached {
                Ok(app) => {
                    app.ctx.answered();
                    self.attached.insert(pid, app);
                    self.retries.record_success(&pid);
                    (shared.sink)(AxNotification::ApplicationsChanged);
                }
                Err(error) => {
                    let refused = matches!(error, AxError::NotificationUnsupported);
                    self.retries.record_failure(pid, refused, clock.now());
                }
            }
        }
    }
}

/// Runs `question` on a thread of its own and hands its result to `answer` there; whether the
/// thread started.
fn ask<T: 'static>(
    question: impl FnOnce() -> T + Send + 'static,
    answer: impl FnOnce(T) + Send + 'static,
) -> bool {
    std::thread::Builder::new()
        .name("tessera-ax-attach".to_owned())
        .spawn(move || answer(question()))
        .is_ok()
}

/// Whether the app answers Accessibility within the default limit; an error is an answer.
fn answers_ax(pid: i32) -> bool {
    // SAFETY: a valid pid; the call has no other preconditions.
    let app = unsafe { AXUIElement::new_application(pid) };
    !matches!(copy(&app, AxAttribute::Role), Err(AxError::CannotComplete))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_without_an_answer_does_not_hold_the_asking_thread() {
        let (release, silent) = channel::<()>();
        let (answers, answered) = channel();
        // Returns although the first app has not answered: a question asked on this thread
        // would wait for `release`, which is sent below.
        for (pid, wait) in [(1, Some(silent)), (2, None)] {
            let answers = answers.clone();
            assert!(ask(
                move || wait.is_none_or(|silent| silent.recv().is_err()),
                move |answer| answers.send((pid, answer)).expect("the test listens"),
            ));
        }
        assert_eq!(answered.recv(), Ok((2, true)));
        release.send(()).expect("the first app still waits");
        assert_eq!(answered.recv(), Ok((1, false)));
    }
}
