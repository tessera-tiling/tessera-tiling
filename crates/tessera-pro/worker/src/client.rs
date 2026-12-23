// SPDX-License-Identifier: Elastic-2.0
//! The client that keeps one `tessera-layout-worker` sidecar alive and talks
//! to it over the length-prefixed JSON pipe.

mod command;
mod exchange;
mod stderr;
#[cfg(test)]
mod tests;
#[cfg(all(test, unix))]
mod tests_stderr;

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tessera_core::backoff::Backoff;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::frame::{SIDECAR_MAX_FRAME_BYTES, read_sidecar_frame};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;

use crate::CustomLayoutError;
use crate::mapping::{ValidatedResponse, ordered_placements, validate_response};
use std::process::{Child, ChildStdin};

pub use command::worker_command;
use exchange::exchange;
use stderr::report_worker_stderr;

/// Client for the `tessera-layout-worker` sidecar.
///
/// `evaluate` may block for up to the supplied deadline, but JavaScript always
/// runs in a separate process. Call it from a non-UI thread so the X11/UI event
/// loop never waits on a custom layout. A deadline miss discards the worker
/// process; the next call starts a fresh one unless repeated infrastructure
/// failures have opened the bounded retry circuit. An open circuit returns
/// `CustomLayoutError::WorkerFailed`, never a native-layout fallback.
pub struct CustomLayoutService {
    program: PathBuf,
    path: Option<OsString>,
    log_file: Option<PathBuf>,
    inner: Mutex<ServiceState>,
}

struct ServiceState {
    worker: Option<Worker>,
    retry_gate: Backoff,
    clock: Arc<dyn Fn() -> Instant + Send + Sync>,
}

impl ServiceState {
    fn discard_worker(&mut self) {
        self.worker = None; // `Worker::drop` kills and reaps the child.
        let now = (self.clock)();
        self.retry_gate.record_failure(now);
    }
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    responses: mpsc::Receiver<std::io::Result<Option<Vec<u8>>>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl CustomLayoutService {
    /// Creates a client for an explicit sidecar executable.
    #[must_use]
    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            path: None,
            log_file: None,
            inner: Mutex::new(ServiceState {
                worker: None,
                retry_gate: Backoff::default(),
                clock: Arc::new(Instant::now),
            }),
        }
    }

    /// Reads the circuit breaker's time from `clock` instead of the system
    /// clock, so a test can advance the backoff without sleeping.
    #[must_use]
    pub fn with_clock(self, clock: impl Fn() -> Instant + Send + Sync + 'static) -> Self {
        self.lock_state().clock = Arc::new(clock);
        self
    }

    /// Hands the sidecar `path` as its only environment value and `log_file` as
    /// its `--log-file` argument.
    #[must_use]
    fn with_host(mut self, path: Option<OsString>, log_file: Option<PathBuf>) -> Self {
        self.path = path;
        self.log_file = log_file;
        self
    }

    /// A client of the same program with a worker and a circuit breaker of its own.
    #[must_use]
    pub fn isolated(&self) -> Self {
        Self::with_program(self.program.clone()).with_host(self.path.clone(), self.log_file.clone())
    }

    /// Uses the `tessera-layout-worker` executable next to the current
    /// process; a debug build honours `override_program` (the value of
    /// `TESSERA_LAYOUT_WORKER`) first. `path` is the daemon's `PATH`;
    /// `log_file` is where the sidecar writes its log, if the platform keeps one.
    pub fn from_host(
        override_program: Option<OsString>,
        path: Option<OsString>,
        log_file: Option<PathBuf>,
    ) -> Result<Self, CustomLayoutError> {
        worker_program(
            override_program,
            cfg!(debug_assertions),
            std::env::current_exe,
        )
        .map(|program| Self::with_program(program).with_host(path, log_file))
    }

    /// Locks the worker state. A poisoned lock means a panic interrupted an
    /// exchange, so the pipe may still hold a stale response: discard the worker
    /// and clear the poison instead of reusing it.
    fn lock_state(&self) -> std::sync::MutexGuard<'_, ServiceState> {
        match self.inner.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.discard_worker();
                self.inner.clear_poison();
                state
            }
        }
    }

    /// Evaluates one layout request with a hard wall-clock deadline.
    ///
    /// The service overwrites `request.timeout_ms` with `deadline` so the
    /// worker and the caller cannot disagree about the budget.
    pub fn evaluate(
        &self,
        mut request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.exchange_checked(&mut request, deadline)
            .map(|(response, _)| response)
    }

    pub(crate) fn evaluate_validated(
        &self,
        mut request: LayoutRequest,
        deadline: Duration,
    ) -> Result<ValidatedResponse, CustomLayoutError> {
        let (response, rects) = self.exchange_checked(&mut request, deadline)?;
        Ok(ValidatedResponse::new(
            response,
            ordered_placements(&request, &rects)?,
        ))
    }

    fn exchange_checked(
        &self,
        request: &mut LayoutRequest,
        deadline: Duration,
    ) -> Result<(LayoutResponse, crate::mapping::ValidatedRects), CustomLayoutError> {
        if deadline.is_zero() {
            return Err(CustomLayoutError::InvalidRequest(
                "deadline must be greater than zero".to_owned(),
            ));
        }
        if request.protocol_version != PROTOCOL_VERSION {
            return Err(CustomLayoutError::ProtocolVersion {
                expected: PROTOCOL_VERSION,
                actual: request.protocol_version,
            });
        }
        request.timeout_ms = u64::try_from(deadline.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);

        let payload = serde_json::to_vec(request).map_err(|error| {
            CustomLayoutError::InvalidRequest(format!("request is not serializable: {error}"))
        })?;
        if payload.len() > SIDECAR_MAX_FRAME_BYTES {
            return Err(CustomLayoutError::InvalidRequest(format!(
                "request exceeds {} bytes",
                SIDECAR_MAX_FRAME_BYTES
            )));
        }

        let mut state = self.lock_state();
        if state.worker.is_none() {
            if !state.retry_gate.admit((state.clock)()) {
                return Err(CustomLayoutError::WorkerFailed(
                    "worker circuit breaker is open; retry after cooldown".to_owned(),
                ));
            }
            match self.spawn() {
                Ok(worker) => state.worker = Some(worker),
                Err(error) => {
                    let now = (state.clock)();
                    state.retry_gate.record_failure(now);
                    return Err(error);
                }
            }
        }

        let worker = state.worker.as_mut().expect("spawned above");
        let response = match exchange(worker, &payload, deadline) {
            Ok(response) => response,
            Err(error) => {
                state.discard_worker();
                return Err(error);
            }
        };
        if let Some(problem) = response.error.clone() {
            // A normal script rejection does not justify process respawning.
            state.retry_gate.record_success();
            return Err(problem.into());
        }

        let rects = validate_response(request, &response)?;
        state.retry_gate.record_success();
        Ok((response, rects))
    }

    fn spawn(&self) -> Result<Worker, CustomLayoutError> {
        let mut child = worker_command(
            &self.program,
            self.path.as_deref(),
            self.log_file.as_deref(),
        )
        .spawn()
        .map_err(|error| {
            CustomLayoutError::WorkerFailed(format!(
                "could not start `{}`: {error}",
                self.program.display()
            ))
        })?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CustomLayoutError::WorkerFailed(
                "worker pipes were not piped".to_owned(),
            ));
        };
        let (sender, responses) = mpsc::sync_channel(1);
        // From here on, `Worker::drop` kills and reaps the child on every early return.
        let worker = Worker {
            child,
            stdin,
            responses,
        };
        // One reader per worker process: it ends at EOF/error (the child is
        // killed on discard) or when the receiver is gone.
        thread::Builder::new()
            .name("tessera-worker-reader".into())
            .spawn(move || {
                let mut stdout = stdout;
                loop {
                    let result = read_sidecar_frame(&mut stdout);
                    let last = !matches!(result, Ok(Some(_)));
                    if sender.send(result).is_err() || last {
                        break;
                    }
                }
            })
            .map_err(|error| {
                CustomLayoutError::WorkerFailed(format!(
                    "could not start worker reader thread: {error}"
                ))
            })?;
        thread::Builder::new()
            .name("tessera-worker-stderr".into())
            .spawn(move || {
                report_worker_stderr(stderr, |text, truncated| {
                    tracing::error!(%text, truncated, "layout worker stderr");
                });
            })
            .map_err(|error| {
                CustomLayoutError::WorkerFailed(format!(
                    "could not start worker stderr thread: {error}"
                ))
            })?;
        Ok(worker)
    }
}

/// The sidecar program: the override when `honor_override`, else the sibling
/// of the current executable. A release daemon holds the macOS Accessibility
/// grant, so an environment variable must not choose what it runs.
fn worker_program(
    override_program: Option<OsString>,
    honor_override: bool,
    current_exe: impl FnOnce() -> io::Result<PathBuf>,
) -> Result<PathBuf, CustomLayoutError> {
    if let Some(path) = override_program.filter(|_| honor_override) {
        return Ok(path.into());
    }
    let current = current_exe().map_err(|error| {
        CustomLayoutError::WorkerFailed(format!("cannot locate current executable: {error}"))
    })?;
    let parent = current.parent().ok_or_else(|| {
        CustomLayoutError::WorkerFailed("current executable has no parent directory".to_owned())
    })?;
    Ok(parent.join("tessera-layout-worker"))
}
