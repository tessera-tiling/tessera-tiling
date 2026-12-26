// SPDX-License-Identifier: GPL-3.0-or-later
//! Giving the decorations back at exit.

use super::*;

/// Whether the peer refused only because a snapshot must be read first.
fn is_stale<T>(result: &Result<T, BackendError>) -> bool {
    matches!(result, Err(error) if error.fault_kind() == Some(tessera_backend::FaultKind::StaleState))
}

impl App {
    /// Gives back the decorations of every window Tessera may have left bare,
    /// in one pass, a fullscreen or minimized one too: a clean shutdown
    /// leaves no window bare. Every window was asked at first sight, so the
    /// ones a crashed session left bare are among them.
    ///
    /// The restore of a hide not yet settled waits for it, for at most
    /// `HIDE_SETTLE` (500 ms). A window that vanished meanwhile is skipped; the
    /// first other failure
    /// is returned once every window was tried. A window the adapter could
    /// not restore keeps its memento, and the next session recovers it.
    ///
    /// A fullscreen window has no extents, so its restore stays `Partial`
    /// until the exit's bounded wait ends, but only the cleanup is left: the
    /// frame comes back when the window leaves fullscreen. That failure is
    /// logged, not returned. The windows still waiting are asked again
    /// together, so the exit pays the wait once.
    pub(in crate::wiring) fn restore_decorations(&mut self) -> Result<(), AppError> {
        if self.backend.decorations().is_err() {
            return Ok(());
        }
        let mut windows = self.decorations.held_back();
        // A window that left the inventory bare and was not restored yet.
        let forgotten: Vec<WindowId> = std::mem::take(&mut self.decorations.forgotten)
            .into_iter()
            .filter(|window| !windows.contains(window))
            .collect();
        windows.extend(forgotten);
        if windows.is_empty() {
            return Ok(());
        }
        let mut now = self.clock.now();
        // A restore that reaches the window manager before the hide it
        // follows would read the old extents and drop the frame: wait out
        // what is left of the settle time, after a fresh read that may
        // already show the frames bare. The wait is bounded by
        // `HIDE_SETTLE`.
        if !self.decorations.settle_wait(&windows, now).is_zero() {
            if let Ok(snapshot) = self.backend.snapshot() {
                self.capture(&snapshot);
            }
            self.clock
                .pause(self.decorations.settle_wait(&windows, now));
            now = self.clock.now();
        }
        let Ok(facet) = self.backend.decorations() else {
            return Ok(());
        };
        let mut results = facet.restore_all(&windows);
        // The adapter reads each frame once and reports one not shown yet as
        // `Partial`. No later tick follows the exit, so the inventory is read
        // again, for at most `HIDE_SETTLE`, and a window whose frame it shows
        // is asked again, which finishes the cleanup. A stale session takes requests again
        // after that read, so its windows are asked again too.
        let deadline = now + HIDE_SETTLE;
        loop {
            let waiting: Vec<usize> = results
                .iter()
                .enumerate()
                .filter(|(_, result)| {
                    matches!(result, Ok(OperationResult::Partial { .. })) || is_stale(result)
                })
                .map(|(index, _)| index)
                .collect();
            if waiting.is_empty() || self.clock.now() >= deadline {
                break;
            }
            self.clock.pause(EXIT_RESTORE_POLL);
            let snapshot = self.backend.snapshot().ok();
            if let Some(snapshot) = &snapshot {
                self.capture(snapshot);
            }
            let ready: Vec<usize> = waiting
                .into_iter()
                .filter(|index| {
                    is_stale(&results[*index])
                        || snapshot
                            .as_ref()
                            .and_then(|read| read.window(windows[*index])?.extents)
                            .is_some_and(|e| e != tessera_backend::FrameExtents::default())
                })
                .collect();
            if ready.is_empty() {
                continue;
            }
            let asked: Vec<WindowId> = ready.iter().map(|index| windows[*index]).collect();
            let Ok(facet) = self.backend.decorations() else {
                break;
            };
            for (index, result) in ready.into_iter().zip(facet.restore_all(&asked)) {
                results[index] = result;
            }
        }
        let mut failure = None;
        for (window, result) in windows.iter().zip(results) {
            // `Partial`: no frame showed in time. Not an adapter error, so no
            // `BackendError` is made up for it; the saved hints stay for a later restore.
            let unfinished = matches!(result, Ok(OperationResult::Partial { .. }));
            let error = result
                .as_ref()
                .err()
                .filter(|error| !matches!(error, BackendError::WindowGone { .. }))
                .cloned();
            if unfinished || error.is_some() {
                if self
                    .state
                    .window(*window)
                    .is_some_and(|w| w.observed.fullscreen.is_known_true())
                {
                    tracing::warn!(
                        window = window.raw(),
                        error = ?error,
                        "{}",
                        self.localizer.text(LOG_DECORATIONS_FULLSCREEN_UNFINISHED_AT_EXIT)
                    );
                } else {
                    if unfinished {
                        tracing::warn!(
                            window = window.raw(),
                            waited_ms = HIDE_SETTLE.as_millis() as u64,
                            "{}",
                            self.localizer.text(LOG_DECORATIONS_RESTORE_NO_FRAME)
                        );
                    } else {
                        tracing::warn!(window = window.raw(), error = ?error, "{}", self.localizer.text(LOG_DECORATIONS_RESTORE_FAILED));
                    }
                    let detail = self
                        .window_app(*window)
                        .unwrap_or_else(|| window_code(*window));
                    failure.get_or_insert_with(|| {
                        AppError::with_detail(message_ids::DECORATIONS_RESTORE, detail)
                    });
                }
            }
            self.decorations
                .record(*window, Decorations::Restored, result, &self.localizer, now);
        }
        failure.map_or(Ok(()), Err)
    }
}
