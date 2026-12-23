// SPDX-License-Identifier: Elastic-2.0
//! The sidecar seam custom layouts are evaluated through.

use std::io;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_worker::{CustomLayoutError, CustomLayoutService, ValidatedResponse};

pub use tessera_worker::{LayoutEvaluator, UnavailableEvaluator};

/// Builds the default evaluator: the `tessera-layout-worker` sidecar.
pub fn default_evaluator() -> Arc<dyn LayoutEvaluator> {
    // The sidecar's inputs from the environment: the program override, the `PATH` the
    // scrubbed sidecar inherits, and its log file.
    let log_file = tessera_app::platform::dirs()
        .ok()
        .and_then(|dirs| dirs.log_file("worker"));
    match CustomLayoutService::from_host(
        std::env::var_os(tessera_worker::WORKER_PROGRAM_ENV),
        std::env::var_os("PATH"),
        log_file,
    ) {
        Ok(service) => Arc::new(service),
        Err(error) => Arc::new(UnavailableEvaluator(error.to_string())),
    }
}

/// Decorator that invokes a wake callback as soon as [`LayoutEvaluator::evaluate`] finishes.
///
/// Pattern: GoF Decorator (SOLID OCP): wakes the main loop from the `tessera-layout-eval`
/// thread without coupling [`PendingEvaluation`](super::PendingEvaluation) to loop descriptors.
pub struct WakingEvaluator {
    inner: Arc<dyn LayoutEvaluator>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl WakingEvaluator {
    pub fn new(inner: Arc<dyn LayoutEvaluator>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { inner, wake }
    }

    #[must_use]
    pub fn inner(&self) -> &Arc<dyn LayoutEvaluator> {
        &self.inner
    }
}

/// Calls the wake callback when dropped.
struct WakeOnDrop(Arc<dyn Fn() + Send + Sync>);

impl Drop for WakeOnDrop {
    fn drop(&mut self) {
        (self.0)();
    }
}

thread_local! {
    /// Dropped when the worker thread exits, after its result was published:
    /// `JoinHandle::is_finished` is true by then, so the woken loop finds the
    /// answer instead of an evaluation that is still "running".
    static WAKE_ON_EXIT: std::cell::RefCell<Option<WakeOnDrop>> =
        const { std::cell::RefCell::new(None) };
}

impl LayoutEvaluator for WakingEvaluator {
    fn isolated(&self) -> Option<Arc<dyn LayoutEvaluator>> {
        let inner = self.inner.isolated()?;
        Some(Arc::new(Self::new(inner, Arc::clone(&self.wake))))
    }

    /// Runs the inner evaluator on its own thread and wakes the loop when that
    /// thread exits, not before it returns the result (see `WAKE_ON_EXIT`).
    fn evaluate_async(
        self: Arc<Self>,
        request: LayoutRequest,
        deadline: Duration,
    ) -> io::Result<JoinHandle<Result<ValidatedResponse, CustomLayoutError>>> {
        thread::Builder::new()
            .name("tessera-layout-eval".into())
            .spawn(move || {
                let result = self.inner.evaluate_validated(request, deadline);
                WAKE_ON_EXIT.with(|slot| {
                    *slot.borrow_mut() = Some(WakeOnDrop(Arc::clone(&self.wake)));
                });
                result
            })
    }

    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        let result = self.inner.evaluate(request, deadline);
        (self.wake)();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_layout::CUSTOM_LAYOUT_DEADLINE;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn waking_evaluator_fires_loop_waker_after_evaluation_completes() {
        let woken = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woken);
        let base = Arc::new(UnavailableEvaluator("test".into()));
        let waking =
            WakingEvaluator::new(base, Arc::new(move || flag.store(true, Ordering::SeqCst)));
        let request = LayoutRequest {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            operation: tessera_protocol::request::LayoutOperation::Evaluate,
            source: "export default {}".into(),
            windows: Vec::new(),
            screen_frame: tessera_protocol::request::Frame::new(0.0, 0.0, 1920.0, 1080.0),
            state: None,
            extended_frames: None,
            timeout_ms: u64::try_from(CUSTOM_LAYOUT_DEADLINE.as_millis()).unwrap_or(u64::MAX),
        };
        let _ = waking.evaluate(request, Duration::from_millis(10));
        assert!(woken.load(Ordering::SeqCst));
    }

    /// The loop decides readiness with `JoinHandle::is_finished`, so a wake that
    /// arrives while the worker thread is still running its closure finds
    /// nothing to collect and nothing wakes the loop again.
    #[test]
    fn the_async_wake_arrives_once_the_worker_thread_is_finished() {
        use std::sync::OnceLock;
        use std::thread::JoinHandle;

        type Handle = JoinHandle<Result<ValidatedResponse, CustomLayoutError>>;
        let handle: Arc<OnceLock<Handle>> = Arc::new(OnceLock::new());
        let (woke_tx, woke) = std::sync::mpsc::channel();
        let seen_handle = Arc::clone(&handle);
        let waking = Arc::new(WakingEvaluator::new(
            Arc::new(UnavailableEvaluator("test".into())),
            Arc::new(move || {
                let limit = std::time::Instant::now() + Duration::from_secs(10);
                while seen_handle.get().is_none() {
                    assert!(std::time::Instant::now() < limit, "handle never published");
                    std::thread::yield_now();
                }
                let _ = woke_tx.send(seen_handle.get().is_some_and(JoinHandle::is_finished));
            }),
        ));
        let request = LayoutRequest {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            operation: tessera_protocol::request::LayoutOperation::Evaluate,
            source: "export default {}".into(),
            windows: Vec::new(),
            screen_frame: tessera_protocol::request::Frame::new(0.0, 0.0, 1920.0, 1080.0),
            state: None,
            extended_frames: None,
            timeout_ms: u64::try_from(CUSTOM_LAYOUT_DEADLINE.as_millis()).unwrap_or(u64::MAX),
        };
        let started = waking
            .evaluate_async(request, Duration::from_millis(10))
            .expect("thread");
        handle.set(started).expect("published once");

        let finished = woke
            .recv_timeout(Duration::from_secs(10))
            .expect("the loop was never woken");
        assert!(
            finished,
            "the wake must come after the thread finished, or the loop polls an unfinished job"
        );
    }
}
