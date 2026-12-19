// SPDX-License-Identifier: GPL-3.0-or-later
//! In-memory sink for the log a test reads back; usable as a tracing writer.

use std::io::Write;
use std::sync::{Arc, Condvar, Mutex, Once, Weak};
use std::time::Duration;

use tracing_subscriber::fmt::MakeWriter;

type Sink = (Mutex<Vec<u8>>, Condvar);

#[derive(Clone, Default)]
pub struct LogCapture(Arc<Sink>);

/// Every capture taken with [`LogCapture::global`] that is still alive.
static GLOBAL_SINKS: Mutex<Vec<Weak<Sink>>> = Mutex::new(Vec::new());

/// Installs the one process-wide subscriber, at INFO, writing to every live
/// global capture. libtest runs a binary's tests in one process and tracing
/// allows one global default, so every test shares this one.
fn install_global() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        tracing::subscriber::set_global_default(
            tracing_subscriber::fmt()
                .with_max_level(tracing::Level::INFO)
                .with_ansi(false)
                .with_writer(|| GlobalWriter)
                .finish(),
        )
        .expect("only this harness sets the global subscriber");
    });
}

/// Copies each event to every live global capture.
struct GlobalWriter;

impl Write for GlobalWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut sinks = GLOBAL_SINKS.lock().unwrap_or_else(|e| e.into_inner());
        sinks.retain(|sink| match sink.upgrade() {
            Some(sink) => LogCapture(sink).write(bytes).is_ok(),
            None => false,
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl LogCapture {
    /// The INFO-and-up log of every thread, those the test does not own (a
    /// listener's) included, written from now on. Under libtest it may also
    /// hold records of tests running concurrently in the same process.
    #[allow(dead_code)] // each test crate that includes this file uses a subset
    pub fn global() -> Self {
        install_global();
        let capture = Self::default();
        GLOBAL_SINKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Arc::downgrade(&capture.0));
        capture
    }

    /// What was written so far, as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.0.lock().unwrap_or_else(|e| e.into_inner())).into_owned()
    }

    /// Blocks until the text written so far satisfies `done`, or fails after `timeout`.
    #[allow(dead_code)] // each test crate that includes this file uses a subset
    pub fn wait_until(&self, timeout: Duration, done: impl Fn(&str) -> bool) {
        let (written, changed) = &*self.0;
        let (bytes, wait) = changed
            .wait_timeout_while(
                written.lock().unwrap_or_else(|e| e.into_inner()),
                timeout,
                |bytes| !done(&String::from_utf8_lossy(bytes)),
            )
            .unwrap_or_else(|e| e.into_inner());
        assert!(
            !wait.timed_out(),
            "the log never matched; it holds:\n{}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

impl Write for LogCapture {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let (written, changed) = &*self.0;
        written
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(bytes);
        changed.notify_all();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs `run` under a `fmt` subscriber filtered by `filter` and returns its
/// result with the log it printed.
#[allow(dead_code)] // each test crate that includes this file uses a subset
pub fn capture_logs<T>(filter: &str, run: impl FnOnce() -> T) -> (T, String) {
    // Without a global subscriber a thread with none registers a shared callsite as
    // disabled and the capture below loses its event.
    install_global();
    let capture = LogCapture::default();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .with_ansi(false)
        .with_writer(capture.clone())
        .finish();
    let result = tracing::subscriber::with_default(subscriber, run);
    (result, capture.text())
}

impl<'a> MakeWriter<'a> for LogCapture {
    type Writer = LogCapture;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}
