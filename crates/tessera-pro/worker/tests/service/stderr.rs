// SPDX-License-Identifier: Elastic-2.0
//! The worker owns its stderr: the client reports every line in the parent's
//! log instead of dropping it, and never hands the parent's own stream to it.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use tessera_protocol::request::LayoutRequest;
use tessera_worker::{CustomLayoutError, CustomLayoutService};

use crate::builders::{screen_of, window_at};

const MARKER: &str = "tessera-worker-stderr-marker";

/// Hang guard only: the test passes on the marker count, never on elapsed time.
const HANG_GUARD: Duration = Duration::from_secs(60);

/// In-memory writer so the test sees exactly what the subscriber prints; every
/// write wakes the waiter.
#[derive(Clone, Default)]
struct Captured(Arc<(Mutex<Vec<u8>>, Condvar)>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .0
            .lock()
            .expect("capture lock")
            .extend_from_slice(bytes);
        self.0.1.notify_all();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A worker that writes one line to stderr and exits: it never answers the
/// protocol, so every evaluation against it fails.
fn noisy_worker() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tessera-worker-stderr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let script = dir.join("noisy-worker.sh");
    std::fs::write(&script, format!("#!/bin/sh\nprintf '{MARKER}\\n' >&2\n"))
        .expect("write script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    script
}

fn request() -> LayoutRequest {
    crate::request::make_eval_request(
        "function layout() {}",
        vec![window_at("1", 0.0, 0.0, 10.0, 10.0)],
        screen_of(100.0, 100.0),
        None,
        500,
    )
}

/// Returns the worker failure with its elapsed time and process-start status.
fn evaluate_failing_worker(service: &CustomLayoutService) -> (CustomLayoutError, Duration, bool) {
    let started = std::time::Instant::now();
    let result = service.evaluate(request(), Duration::from_millis(500));
    let elapsed = started.elapsed();
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!(
            "the fake worker unexpectedly returned a layout; error: none; elapsed: {elapsed:?}; worker process started: true"
        ),
    };
    let process_started = !matches!(
        &error,
        CustomLayoutError::WorkerFailed(message) if message.starts_with("could not start `")
    );
    assert!(
        !matches!(
            &error,
            CustomLayoutError::WorkerFailed(message) if message.starts_with("could not start ")
        ),
        "worker startup failed; error: {error:?}; elapsed: {elapsed:?}; worker process started: {process_started}"
    );
    (error, elapsed, process_started)
}

/// Blocks until the parent log carries `expected` copies of the marker.
fn wait_for_markers(
    buffer: &Captured,
    expected: usize,
    error: &CustomLayoutError,
    elapsed: Duration,
    process_started: bool,
) {
    let (log, written) = &*buffer.0;
    let (captured, timeout) = written
        .wait_timeout_while(log.lock().expect("capture lock"), HANG_GUARD, |bytes| {
            String::from_utf8_lossy(bytes).matches(MARKER).count() < expected
        })
        .expect("capture lock");
    assert!(
        !timeout.timed_out(),
        "the worker stderr never reached the parent log (expected {expected}); evaluate error: {error:?}; elapsed: {elapsed:?}; worker process started: {process_started}; captured: {}",
        String::from_utf8_lossy(&captured)
    );
}

#[test]
fn every_worker_the_client_starts_reports_its_own_stderr() {
    let buffer = Captured::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("global tracing subscriber");

    let script = noisy_worker();
    let service = CustomLayoutService::with_program(&script);

    let (error, elapsed, process_started) = evaluate_failing_worker(&service);
    wait_for_markers(&buffer, 1, &error, elapsed, process_started);

    // The failed worker is discarded, so the next evaluation starts a fresh
    // one: its stderr must be reported as well.
    let (error, elapsed, process_started) = evaluate_failing_worker(&service);
    wait_for_markers(&buffer, 2, &error, elapsed, process_started);

    let _ = std::fs::remove_dir_all(script.parent().expect("script dir"));
}
