// SPDX-License-Identifier: GPL-3.0-or-later
//! The progress of one restore: which entries wait for a window, which windows are
//! being placed, and the deadlines that end the wait.
//!
//! Time enters as the duration since the restore started; the caller owns the clock.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::conciliation::RetryPolicy;
use crate::layout::WindowId;
use crate::observed::WindowOwner;

use super::{AppKey, OpenWindow, RestoreOutcome, RestoreReport, SessionEntry, match_windows};

/// How long a launched application has to show its window.
pub const APP_WINDOW_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a whole restore may take.
pub const RESTORE_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Eq, PartialEq)]
enum Progress {
    /// No window yet; `launched` is when its application was launched, if it was.
    Waiting {
        launched: Option<Duration>,
    },
    Placing {
        window: WindowId,
        launched: bool,
        /// Since when nothing asks the window to its place any more.
        given_up: Option<Duration>,
    },
    /// The claimed number changed hands. Let the closed window time out.
    Closed,
    Done(RestoreOutcome),
}

/// One restore in progress, entry by entry in file order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreRun {
    entries: Vec<SessionEntry>,
    progress: Vec<Progress>,
    claimed: BTreeMap<WindowId, WindowOwner>,
}

impl RestoreRun {
    pub fn new(entries: Vec<SessionEntry>) -> Self {
        let progress = vec![Progress::Waiting { launched: None }; entries.len()];
        Self {
            entries,
            progress,
            claimed: BTreeMap::new(),
        }
    }

    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Pairs the waiting entries with the windows no entry took yet, and returns the
    /// new pairs. Each pair is placed, then confirmed or failed.
    pub fn claim(&mut self, windows: &[OpenWindow]) -> Vec<(usize, WindowId)> {
        for window in windows {
            if let Some(owner) = self.claimed.get_mut(&window.id)
                && update_owner(owner, window)
            {
                self.claimed.remove(&window.id);
            }
        }
        for (index, id) in self.placing() {
            let app = &self.entries[index].app;
            // A live window can still cease to match a saved selector.
            if !self.claimed.contains_key(&id)
                || windows
                    .iter()
                    .find(|window| window.id == id)
                    .and_then(|window| window.identity.get_field(app.field))
                    .is_some_and(|current| !current.is_empty() && current != app.value)
            {
                self.progress[index] = Progress::Closed;
            }
        }
        let free: Vec<OpenWindow> = windows
            .iter()
            .filter(|window| !self.claimed.contains_key(&window.id))
            .cloned()
            .collect();
        let waiting: Vec<usize> = (0..self.entries.len())
            .filter(|&index| matches!(self.progress[index], Progress::Waiting { .. }))
            .collect();
        let entries: Vec<SessionEntry> = waiting
            .iter()
            .map(|&index| self.entries[index].clone())
            .collect();
        let mut claims = Vec::new();
        for (index, window) in waiting.into_iter().zip(match_windows(&entries, &free)) {
            let (Some(window), Progress::Waiting { launched }) = (window, &self.progress[index])
            else {
                continue;
            };
            self.progress[index] = Progress::Placing {
                window,
                launched: launched.is_some(),
                given_up: None,
            };
            if let Some(current) = free.iter().find(|current| current.id == window) {
                update_owner(self.claimed.entry(window).or_default(), current);
            }
            claims.push((index, window));
        }
        claims
    }

    /// The applications of the waiting entries that were neither launched nor
    /// refused, each once, in file order.
    pub fn unmatched_apps(&self) -> Vec<AppKey> {
        let mut apps: Vec<AppKey> = Vec::new();
        for (entry, progress) in self.entries.iter().zip(&self.progress) {
            if progress == &(Progress::Waiting { launched: None }) && !apps.contains(&entry.app) {
                apps.push(entry.app.clone());
            }
        }
        apps
    }

    /// `app` was launched `at` the given time since the start.
    pub fn launched(&mut self, app: &AppKey, at: Duration) {
        self.update_waiting(app, &Progress::Waiting { launched: Some(at) });
    }

    /// `app` could not be launched: its waiting entries end with `outcome`.
    pub fn launch_failed(&mut self, app: &AppKey, outcome: RestoreOutcome) {
        self.update_waiting(app, &Progress::Done(outcome));
    }

    fn update_waiting(&mut self, app: &AppKey, to: &Progress) {
        for (entry, progress) in self.entries.iter().zip(self.progress.iter_mut()) {
            if entry.app == *app && *progress == (Progress::Waiting { launched: None }) {
                *progress = to.clone();
            }
        }
    }

    /// The entries whose window is being placed, with that window.
    pub fn placing(&self) -> Vec<(usize, WindowId)> {
        self.progress
            .iter()
            .enumerate()
            .filter_map(|(index, progress)| match progress {
                Progress::Placing { window, .. } => Some((index, *window)),
                _ => None,
            })
            .collect()
    }

    /// Ends the placing of entry `index` with `outcome`; a window of a launched
    /// application that ends in place is reported as launched and placed. An entry
    /// that is not being placed keeps its outcome.
    pub fn confirm(&mut self, index: usize, outcome: RestoreOutcome) {
        let Some(progress) = self.progress.get_mut(index) else {
            return;
        };
        if let Progress::Placing { launched, .. } = *progress {
            *progress = Progress::Done(match outcome {
                RestoreOutcome::Placed | RestoreOutcome::AlreadyPlaced if launched => {
                    RestoreOutcome::LaunchedAndPlaced
                }
                outcome => outcome,
            });
        }
    }

    /// The window of entry `index` is asked to its place, so an earlier [`Self::give_up`] no longer
    /// counts.
    pub fn ask(&mut self, index: usize) {
        if let Some(Progress::Placing { given_up, .. }) = self.progress.get_mut(index) {
            *given_up = None;
        }
    }

    /// Nothing asks the window of entry `index` to its place any more, and `at` the given time
    /// since the start it is not there. The entry fails with `error` when that still holds after
    /// the time a client has that applies its last request late.
    pub fn give_up(&mut self, index: usize, at: Duration, error: &str) {
        let Some(Progress::Placing { given_up, .. }) = self.progress.get_mut(index) else {
            return;
        };
        if at >= *given_up.get_or_insert(at) + late_client() {
            self.confirm(
                index,
                RestoreOutcome::Failed {
                    error: error.to_owned(),
                },
            );
        }
    }

    /// Ends what waited too long `at` the given time since the start: an
    /// application's entries [`APP_WINDOW_TIMEOUT`] after its launch, every
    /// unfinished entry at [`RESTORE_TIMEOUT`].
    pub fn expire(&mut self, at: Duration) {
        for progress in &mut self.progress {
            let expired = match progress {
                Progress::Done(_) => false,
                Progress::Waiting {
                    launched: Some(launched),
                } if at >= *launched + APP_WINDOW_TIMEOUT => true,
                _ => at >= RESTORE_TIMEOUT,
            };
            if expired {
                *progress = Progress::Done(RestoreOutcome::TimedOut);
            }
        }
    }

    /// Ends every unfinished entry with `outcome`; finished entries keep theirs.
    pub fn cancel(&mut self, outcome: RestoreOutcome) {
        for progress in &mut self.progress {
            if !matches!(progress, Progress::Done(_)) {
                *progress = Progress::Done(outcome.clone());
            }
        }
    }

    /// The next time since the start at which [`Self::expire`] or [`Self::give_up`] ends something;
    /// `None` once the restore is over.
    pub fn next_deadline(&self) -> Option<Duration> {
        self.progress
            .iter()
            .filter_map(|progress| match progress {
                Progress::Done(_) => None,
                Progress::Waiting {
                    launched: Some(launched),
                } => Some((*launched + APP_WINDOW_TIMEOUT).min(RESTORE_TIMEOUT)),
                Progress::Placing {
                    given_up: Some(since),
                    ..
                } => Some((*since + late_client()).min(RESTORE_TIMEOUT)),
                _ => Some(RESTORE_TIMEOUT),
            })
            .min()
    }

    /// Number in place, total, and the next entry (true while moving).
    pub fn progress(&self) -> (usize, usize, Option<(usize, bool)>) {
        let placed = self
            .progress
            .iter()
            .filter(|p| matches!(p,Progress::Done(outcome) if outcome.is_placed()))
            .count();
        let next = self
            .progress
            .iter()
            .position(|p| matches!(p, Progress::Placing { .. }))
            .map(|i| (i, true))
            .or_else(|| {
                self.progress
                    .iter()
                    .position(|p| matches!(p, Progress::Waiting { .. }))
                    .map(|i| (i, false))
            });
        (placed, self.entries.len(), next)
    }

    /// The report, once every entry has its outcome.
    pub fn report(&self) -> Option<RestoreReport> {
        self.progress
            .iter()
            .map(|progress| match progress {
                Progress::Done(outcome) => Some(outcome.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|outcomes| RestoreReport { outcomes })
    }
}

/// How long the conciliator lets a client apply its last request late.
fn late_client() -> Duration {
    RetryPolicy::default().hold()
}

fn update_owner(owner: &mut WindowOwner, window: &OpenWindow) -> bool {
    let identity = &window.identity;
    owner.observe(
        identity
            .reported_class
            .as_deref()
            .or(identity.wm_class.as_deref())
            .or(identity.app_id.as_deref())
            .or(identity.bundle_id.as_deref())
            .or(identity.app_user_model_id.as_deref())
            .unwrap_or_default(),
        identity.process_name.as_deref().unwrap_or_default(),
    )
}
