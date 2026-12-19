// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut inventory query: its deadline, request, result and the state that pairs them.

use std::time::Instant;

use super::KeyBinding;
use crate::registry::BackendError;

/// Deadline by which a shortcut inventory query must answer.
#[must_use]
pub fn shortcut_query_deadline(now: Instant) -> Instant {
    now + crate::timing::SHORTCUT_QUERY_DEADLINE
}

/// One generation of shortcut inventory work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShortcutQueryRequest {
    pub epoch: u64,
    pub bindings: Vec<KeyBinding>,
}

/// A completed shortcut inventory query.
#[derive(Debug, Eq, PartialEq)]
pub struct ShortcutQueryResult<T> {
    pub request: ShortcutQueryRequest,
    pub occupied: Result<T, BackendError>,
}

/// Serializes shortcut inventory queries and keeps only newest parked request.
#[derive(Debug)]
pub struct ShortcutQueryState<T> {
    epoch: u64,
    in_flight: bool,
    parked: Option<ShortcutQueryRequest>,
    ready: Option<ShortcutQueryResult<T>>,
}

impl<T> Default for ShortcutQueryState<T> {
    fn default() -> Self {
        Self {
            epoch: 0,
            in_flight: false,
            parked: None,
            ready: None,
        }
    }
}

impl<T> ShortcutQueryState<T> {
    /// Starts a query, or replaces the parked query while one is already running.
    #[must_use]
    pub fn request(&mut self, bindings: Vec<KeyBinding>) -> Option<ShortcutQueryRequest> {
        self.epoch = self.epoch.wrapping_add(1);
        self.ready = None;
        let request = ShortcutQueryRequest {
            epoch: self.epoch,
            bindings,
        };
        if self.in_flight {
            self.parked = Some(request);
            None
        } else {
            self.in_flight = true;
            Some(request)
        }
    }

    /// Cancels the ready and parked query; an active query stays claimed until it completes.
    pub fn cancel(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.ready = None;
        self.parked = None;
    }

    #[must_use]
    pub fn has_ready(&self) -> bool {
        self.ready.is_some()
    }

    pub fn take_ready(&mut self) -> Option<ShortcutQueryResult<T>> {
        self.ready.take()
    }

    /// Publishes only the current request, or returns newest parked request to drain next.
    pub fn finish(
        &mut self,
        request: ShortcutQueryRequest,
        occupied: Result<T, BackendError>,
    ) -> Option<ShortcutQueryRequest> {
        if !self.in_flight {
            return None;
        }
        if let Some(parked) = self.parked.take() {
            return Some(parked);
        }
        self.in_flight = false;
        if request.epoch == self.epoch {
            self.ready = Some(ShortcutQueryResult { request, occupied });
        }
        None
    }

    /// Fails the newest request after spawn or worker failure.
    pub fn abandon(&mut self, request: ShortcutQueryRequest, error: BackendError) {
        if !self.in_flight {
            return;
        }
        let request = self.parked.take().unwrap_or(request);
        self.in_flight = false;
        if request.epoch == self.epoch {
            self.ready = Some(ShortcutQueryResult {
                request,
                occupied: Err(error),
            });
        }
    }
}
