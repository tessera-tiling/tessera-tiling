// SPDX-License-Identifier: GPL-3.0-or-later
//! The reads of one application among many: side by side, with a limit and a backoff each, so
//! one that does not answer costs only its own windows.

use super::*;

/// Runs `read` for each app on a thread of its own and returns the results in order: an app
/// that does not answer holds only its own thread, so the wait is the longest one, not the sum.
pub(super) fn per_app<A: Send, T: Send>(apps: Vec<A>, read: impl Fn(A) -> T + Sync) -> Vec<T> {
    std::thread::scope(|scope| {
        let read = &read;
        let threads: Vec<_> = apps
            .into_iter()
            .map(|app| scope.spawn(move || read(app)))
            .collect();
        threads
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

impl SystemAxClient {
    /// Runs an application's inventory IPC unless a previous timeout is still cooling down and
    /// the application was not heard from since.
    ///
    /// `read` is the AX boundary; injecting it and its monotonic start time lets callers
    /// exercise the same retry policy without contacting another process.
    pub fn read_application<T>(
        &self,
        pid: u32,
        read: impl FnOnce() -> Result<T, AxError>,
    ) -> Result<T, AxError> {
        let now = self.clock.0.now();
        let heard = lock(&self.heard).remove(&pid);
        if !BackendTimings::DEFAULT.application_read_allowed(
            heard,
            lock(&self.retry_after).get(&pid),
            now,
        ) {
            return Err(AxError::CannotComplete);
        }
        let result = read();
        let mut retry_after = lock(&self.retry_after);
        let previous = retry_after.remove(&pid);
        let had_backoff = previous.is_some();
        if let Some(backoff) = BackendTimings::DEFAULT.application_read_backoff(
            previous,
            matches!(result, Err(AxError::CannotComplete)),
            now,
        ) {
            retry_after.insert(pid, backoff);
        } else if had_backoff {
            tessera_backend::trace::log_event_detail(
                crate::adapter::MACOS_SLUG,
                &format_args!("AX app answered; per-pid backoff cleared pid={}", pid),
            );
        }
        result
    }

    /// Reads an app's `AXWindows`: `read` gets the messaging budget in seconds, the default
    /// for an app never listed before and the short scan one afterwards.
    pub fn read_app_windows<T>(
        &self,
        pid: u32,
        read: impl FnOnce(f32) -> Result<T, AxError>,
    ) -> Result<T, AxError> {
        let tracked = lock(&self.listed_apps).contains(&pid);
        let seconds = BackendTimings::DEFAULT
            .application_scan_budget(tracked)
            .as_secs_f32();
        let result = self.read_application(pid, || read(seconds));
        if result.is_ok() {
            lock(&self.listed_apps).insert(pid);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_silent_app_does_not_hold_the_read_of_the_others() {
        use std::sync::mpsc::{Receiver, channel};

        // The silent app gives up only once the other app was read; read in turn, it would
        // wait for its whole limit first.
        let (done, others_read) = channel();
        let silent: Option<Receiver<()>> = Some(others_read);
        let apps = vec![(1, silent, None), (2, None, Some(done))];
        let read = per_app(apps, |(pid, wait, done)| {
            if let Some(done) = done {
                done.send(()).expect("the silent app waits");
            }
            let held = wait.is_some_and(|w| w.recv_timeout(Duration::from_secs(10)).is_err());
            (pid, held)
        });
        assert_eq!(read, [(1, false), (2, false)], "in the order of the apps");
    }

    #[test]
    fn an_app_heard_from_is_read_once_during_its_backoff() {
        use tessera_backend_test_support::FakeClock;

        let client = SystemAxClient::default().with_clock(Arc::new(FakeClock::new()));
        let hung = || Err::<u8, _>(AxError::CannotComplete);
        assert!(client.read_application(7, hung).is_err());
        assert!(
            client.read_application(7, || Ok(1)).is_err(),
            "in its delay"
        );

        lock(&client.heard).insert(7);
        assert!(client.read_application(7, hung).is_err());
        assert!(
            client.read_application(7, || Ok(2)).is_err(),
            "one notification admits one read"
        );

        lock(&client.heard).insert(7);
        assert_eq!(client.read_application(7, || Ok(3)), Ok(3));
        assert_eq!(client.read_application(7, || Ok(4)), Ok(4), "delay reset");
    }
}
