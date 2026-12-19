// SPDX-License-Identifier: GPL-3.0-or-later
//! Injectable fault/delay/counting test doubles for backend query and round-trip ports.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use tessera_backend::{BackendError, BackendOperation};

/// Per-session fault, delay, override, and counter controller for asynchronous backend queries
/// (for example X11 `xfconf-query` shortcut-inventory reads and worker thread spawns).
pub struct QueryHook {
    calls: AtomicUsize,
    completions: AtomicUsize,
    delay: (Mutex<Duration>, Condvar),
    failures: AtomicUsize,
    panics: AtomicUsize,
    spawn_failures: AtomicUsize,
    override_output: Mutex<Option<String>>,
}

impl Default for QueryHook {
    fn default() -> Self {
        Self::new()
    }
}

impl QueryHook {
    /// Creates an idle hook that delegates directly to the real query and spawner.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            calls: AtomicUsize::new(0),
            completions: AtomicUsize::new(0),
            delay: (Mutex::new(Duration::ZERO), Condvar::new()),
            failures: AtomicUsize::new(0),
            panics: AtomicUsize::new(0),
            spawn_failures: AtomicUsize::new(0),
            override_output: Mutex::new(None),
        }
    }

    /// Resets every counter, override, and injected fault/delay back to zero.
    pub fn reset(&self) {
        self.calls.store(0, Ordering::SeqCst);
        self.completions.store(0, Ordering::SeqCst);
        self.set_delay(Duration::ZERO);
        self.failures.store(0, Ordering::SeqCst);
        self.panics.store(0, Ordering::SeqCst);
        self.spawn_failures.store(0, Ordering::SeqCst);
        *self
            .override_output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Number of query invocations started since the last reset.
    #[must_use]
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Number of query invocations completed since the last reset.
    #[must_use]
    pub fn completions(&self) -> usize {
        self.completions.load(Ordering::SeqCst)
    }

    /// Resets only the completion counter.
    pub fn reset_completions(&self) {
        self.completions.store(0, Ordering::SeqCst);
    }

    /// Injects an artificial delay into subsequent queries; `Duration::ZERO` releases any waiting query.
    pub fn set_delay(&self, delay: Duration) {
        let (hold, released) = &self.delay;
        *hold
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = delay;
        released.notify_all();
    }

    /// Makes the next `count` queries return a protocol failure.
    pub fn set_failures(&self, count: usize) {
        self.failures.store(count, Ordering::SeqCst);
    }

    /// Makes the next `count` queries panic, for unwind-recovery tests.
    pub fn set_panics(&self, count: usize) {
        self.panics.store(count, Ordering::SeqCst);
    }

    /// Makes the next `count` worker-thread spawns return an I/O error.
    pub fn set_spawn_failures(&self, count: usize) {
        self.spawn_failures.store(count, Ordering::SeqCst);
    }

    /// Overrides the raw inventory output returned by queries; `None` delegates to the real reader.
    pub fn set_override(&self, output: Option<String>) {
        *self
            .override_output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = output;
    }

    /// Wraps a real inventory read with counting, delay, fault/panic injection, and optional override.
    pub fn run_query(
        &self,
        operation: BackendOperation,
        real: impl FnOnce() -> Result<String, BackendError>,
    ) -> Result<String, BackendError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let (hold, released) = &self.delay;
        {
            let guard = hold
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let delay = *guard;
            if !delay.is_zero() {
                let _ = released.wait_timeout_while(guard, delay, |left| !left.is_zero());
            }
        }
        if self
            .panics
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok()
        {
            panic!("injected query panic");
        }
        if self
            .failures
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok()
        {
            return Err(BackendError::protocol(
                operation,
                "injected failure".to_owned(),
            ));
        }
        let overridden = self
            .override_output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(mock) = overridden {
            self.completions.fetch_add(1, Ordering::SeqCst);
            return Ok(mock);
        }
        let result = real()?;
        self.completions.fetch_add(1, Ordering::SeqCst);
        Ok(result)
    }

    /// Wraps a real worker spawn with countdown-based failure injection.
    pub fn run_spawn(&self, real: impl FnOnce() -> std::io::Result<()>) -> std::io::Result<()> {
        if self
            .spawn_failures
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok()
        {
            return Err(std::io::Error::other("injected spawn failure"));
        }
        real()
    }
}

/// Per-session counter for observed server round-trips (pointer queries and root reads).
#[derive(Default)]
pub struct RoundTripCounter {
    pointer_queries: AtomicU64,
    root_reads: AtomicU64,
}

impl RoundTripCounter {
    /// Creates zeroed round-trip counters.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pointer_queries: AtomicU64::new(0),
            root_reads: AtomicU64::new(0),
        }
    }

    /// Records one pointer query.
    pub fn record_pointer_query(&self) {
        self.pointer_queries.fetch_add(1, Ordering::SeqCst);
    }

    /// Resets the pointer-query counter.
    pub fn reset_pointer_queries(&self) {
        self.pointer_queries.store(0, Ordering::SeqCst);
    }

    /// Returns the number of pointer queries observed since the last reset.
    #[must_use]
    pub fn pointer_queries(&self) -> u64 {
        self.pointer_queries.load(Ordering::SeqCst)
    }

    /// Records one root-window read.
    pub fn record_root_read(&self) {
        self.root_reads.fetch_add(1, Ordering::SeqCst);
    }

    /// Resets the root-read counter.
    pub fn reset_root_reads(&self) {
        self.root_reads.store(0, Ordering::SeqCst);
    }

    /// Returns the number of root reads observed since the last reset.
    #[must_use]
    pub fn root_reads(&self) -> u64 {
        self.root_reads.load(Ordering::SeqCst)
    }
}
