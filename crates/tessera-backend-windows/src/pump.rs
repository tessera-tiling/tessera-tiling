// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-neutral pump thread protocol: handshake and cancellable jobs.
//!
//! Exercised on the host so the timeout and cancellation paths are covered
//! without a live Windows desktop.

#![cfg_attr(not(windows), allow(dead_code))]

use crate::error::Win32CallError;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// The hook thread's side of the startup handshake.
pub(crate) struct Announce<T, E> {
    ready: Sender<Result<T, E>>,
    go: Receiver<()>,
}

/// The caller's side of the startup handshake.
pub(crate) struct Await<T, E> {
    ready: Receiver<Result<T, E>>,
    go: Sender<()>,
}

/// Creates both sides of the startup handshake.
pub(crate) fn handshake<T, E>() -> (Announce<T, E>, Await<T, E>) {
    let (ready_tx, ready_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel();
    (
        Announce {
            ready: ready_tx,
            go: go_rx,
        },
        Await {
            ready: ready_rx,
            go: go_tx,
        },
    )
}

impl<T, E> Announce<T, E> {
    /// Announces readiness: `false` when the caller already gave up.
    pub(crate) fn announce(&self, id: T) -> bool {
        self.ready.send(Ok(id)).is_ok()
    }

    /// Reports that the thread failed during initialization.
    pub(crate) fn fail(&self, error: E) {
        let _ = self.ready.send(Err(error));
    }

    /// Waits for the caller's go-ahead before entering the message loop.
    /// `false` when the caller gave up.
    pub(crate) fn keep(&self, timeout: Duration) -> bool {
        self.go.recv_timeout(timeout).is_ok()
    }
}

impl<T, E> Await<T, E> {
    /// Waits for the thread to announce itself. `None` on timeout.
    pub(crate) fn wait(self, timeout: Duration) -> Option<Result<T, E>> {
        match self.ready.recv_timeout(timeout) {
            Ok(result) => {
                if result.is_ok() {
                    let _ = self.go.send(());
                }
                Some(result)
            }
            Err(_) => None,
        }
    }
}

/// The caller's right to cancel a queued job.
///
/// The caller claims the job when its timeout fires; the hook thread claims
/// it before running `work`. Only the first claim wins, so a job whose caller
/// timed out never executes its work.
#[derive(Clone, Default)]
pub(crate) struct Claim(Arc<AtomicBool>);

impl Claim {
    /// Claims the job: `true` for the side that got there first.
    pub(crate) fn claim(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }
}

/// A job queued for the pump thread; `S` is the state the thread owns.
pub(crate) type PumpJob<S> = Box<dyn FnOnce(&mut S) + Send>;

/// Queues `work` for the pump thread, wakes it with `wake` and waits `timeout` for the answer.
///
/// Every failure after queueing claims the job first, so the pump never runs `work` late for a
/// caller that was already told it failed.
pub(crate) fn run_on_pump<S, T: Send + 'static>(
    jobs: &Sender<PumpJob<S>>,
    wake: impl FnOnce() -> Result<(), Win32CallError>,
    timeout: Duration,
    work: impl FnOnce(&mut S) -> Result<T, Win32CallError> + Send + 'static,
) -> Result<T, Win32CallError> {
    run_on_pump_with(jobs, wake, |answer| answer.recv_timeout(timeout), work)
}

fn run_on_pump_with<S, T: Send + 'static>(
    jobs: &Sender<PumpJob<S>>,
    wake: impl FnOnce() -> Result<(), Win32CallError>,
    wait_answer: impl FnOnce(
        &Receiver<Result<T, Win32CallError>>,
    ) -> Result<Result<T, Win32CallError>, mpsc::RecvTimeoutError>,
    work: impl FnOnce(&mut S) -> Result<T, Win32CallError> + Send + 'static,
) -> Result<T, Win32CallError> {
    let (reply, answer) = mpsc::channel();
    let claim = Claim::default();
    let job_claim = claim.clone();
    jobs.send(Box::new(move |state| {
        if !job_claim.claim() {
            // The caller gave up: do not execute work late.
            return;
        }
        let _ = reply.send(work(state));
    }))
    .map_err(|_| Win32CallError::from_code(0, "event thread stopped"))?;
    if let Err(error) = wake() {
        claim.claim();
        return Err(error);
    }
    let unanswered = || Win32CallError::from_code(0, "event thread did not answer");
    match wait_answer(&answer) {
        Ok(result) => result,
        Err(_) if claim.claim() => Err(unanswered()),
        // The pump claimed the job first: the work is committed, so report its real outcome.
        // The reply sender drops only when the job finishes or the thread dies.
        Err(_) => answer.recv().map_err(|_| unanswered())?,
    }
}

/// Rejects an id the pump already holds: a second `RegisterHotKey` under it would leave one
/// registration that `UnregisterHotKey(id)` cannot reach.
pub(crate) fn ensure_hotkey_id_free(known: &[i32], id: i32) -> Result<(), Win32CallError> {
    if known.contains(&id) {
        // Real `RegisterHotKey` fails with this code for a duplicate id; the fake client rejects a duplicate chord.
        return Err(Win32CallError::from_code(
            crate::types::ERROR_HOTKEY_ALREADY_REGISTERED,
            "hotkey id already registered",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_does_not_proceed_when_caller_gave_up_before_announce() {
        let (announce, await_side) = handshake::<u32, ()>();
        drop(await_side);
        // The receiver is gone: announce must report failure so the thread exits.
        assert!(!announce.announce(42));
    }

    #[test]
    fn thread_does_not_proceed_when_caller_timed_out_after_announce() {
        let (announce, await_side) = handshake::<u32, ()>();
        // The announce succeeds while the receiver is alive.
        assert!(announce.announce(42));
        // The caller times out: drops the go sender without sending.
        drop(await_side);
        // The thread waits for the go-ahead and sees the caller gave up.
        assert!(!announce.keep(Duration::from_secs(1)));
    }

    #[test]
    fn thread_proceeds_when_caller_confirms() {
        let (announce, await_side) = handshake::<u32, ()>();
        assert!(announce.announce(42));
        assert_eq!(await_side.wait(Duration::from_secs(1)), Some(Ok(42)));
        assert!(announce.keep(Duration::from_secs(1)));
    }

    fn queue() -> (Sender<PumpJob<u32>>, Receiver<PumpJob<u32>>) {
        mpsc::channel()
    }

    fn failed_wake() -> Result<(), Win32CallError> {
        Err(Win32CallError::from_code(5, "post failed"))
    }

    #[test]
    fn failed_wake_returns_the_error_and_the_queued_job_never_runs() {
        let (jobs, rx) = queue();
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        let result = run_on_pump(&jobs, failed_wake, Duration::from_secs(1), move |_| {
            flag.store(true, Ordering::Release);
            Ok(())
        });
        assert_eq!(result, Err(Win32CallError::from_code(5, "post failed")));
        // A later wake drains the queue: the claimed job must be skipped.
        let mut state = 0;
        for job in rx.try_iter() {
            job(&mut state);
        }
        assert!(!ran.load(Ordering::Acquire));
    }

    #[test]
    fn answer_is_returned_when_the_pump_runs_the_job() {
        let (jobs, rx) = queue();
        let pump = std::thread::spawn(move || {
            let job = rx.recv().unwrap();
            job(&mut 7);
        });
        let result = run_on_pump(&jobs, || Ok(()), Duration::from_secs(5), |state| Ok(*state));
        pump.join().unwrap();
        assert_eq!(result, Ok(7));
    }

    #[test]
    fn job_error_is_returned_to_the_caller() {
        let (jobs, rx) = queue();
        let pump = std::thread::spawn(move || rx.recv().unwrap()(&mut 0));
        let result: Result<u32, _> = run_on_pump(
            &jobs,
            || Ok(()),
            Duration::from_secs(5),
            |_| Err(Win32CallError::from_code(5, "work failed")),
        );
        pump.join().unwrap();
        assert_eq!(result, Err(Win32CallError::from_code(5, "work failed")));
    }

    #[test]
    fn slow_job_already_claimed_returns_its_real_result() {
        let (jobs, rx) = queue();
        let ((entered_tx, entered_rx), (release_tx, release_rx)) =
            (mpsc::channel(), mpsc::channel());
        let pump = std::thread::spawn(move || rx.recv().unwrap()(&mut 7));
        let result = run_on_pump_with(
            &jobs,
            || entered_rx.recv().map_err(|_| unreachable!()),
            |answer| {
                let timed_out = answer.recv_timeout(Duration::ZERO);
                release_tx.send(()).unwrap();
                timed_out
            },
            move |state| {
                // Claimed by the pump, but slower than the caller's timeout.
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(*state)
            },
        );
        pump.join().unwrap();
        assert_eq!(result, Ok(7));
    }
    #[test]
    fn unanswered_job_times_out_and_never_runs_late() {
        let (jobs, rx) = queue();
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        let result = run_on_pump(
            &jobs,
            || Ok(()),
            Duration::from_millis(10),
            move |_| {
                flag.store(true, Ordering::Release);
                Ok(())
            },
        );
        assert!(result.is_err());
        rx.recv().unwrap()(&mut 0);
        assert!(!ran.load(Ordering::Acquire));
    }

    #[test]
    fn stopped_pump_is_reported_without_waking() {
        let (jobs, rx) = queue();
        drop(rx);
        let result = run_on_pump(
            &jobs,
            || panic!("must not wake a stopped pump"),
            Duration::from_secs(1),
            |_| Ok(()),
        );
        assert!(result.is_err());
    }

    #[test]
    fn duplicate_hotkey_id_is_rejected() {
        assert!(ensure_hotkey_id_free(&[1, 2], 3).is_ok());
        assert!(ensure_hotkey_id_free(&[1, 2], 2).is_err());
    }
}
