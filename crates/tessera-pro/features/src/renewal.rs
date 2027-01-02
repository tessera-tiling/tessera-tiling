// SPDX-License-Identifier: Elastic-2.0
//! The daemon side of the seat: it runs every request to the issuer in the background, one at
//! a time. It renews the lease a week after it was issued, retries a failed renewal with a
//! growing pause, re-reads the licence when the lease ends, and moves the trusted-time floor
//! forward once an hour.

use std::cell::RefCell;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::access::{FeatureAccess, FreeReason, ProStatus, SeatRequest};
use crate::i18n::ids as pro_ids;
use tessera_app::AppError;
use tessera_app::LicenseHost;
use tessera_core::backoff::{Backoff, BackoffPolicy};
use tessera_i18n::ids;

use crate::seat::Seats;

/// The pause after a failed renewal: 15 minutes, doubling up to 12 hours.
const RETRY: BackoffPolicy = BackoffPolicy {
    threshold: 1,
    base: Duration::from_secs(15 * 60),
    max: Duration::from_secs(12 * 3600),
};

/// How often the trusted-time floor is written.
const FLOOR_EVERY: Duration = Duration::from_secs(3600);

/// Where the requests to the issuer for the held seat stand.
pub(crate) struct SeatFollower {
    /// The licence id and the access of the last read of the store that worked.
    known: Option<(String, FeatureAccess)>,
    /// The store could not be read; nothing is written until it can.
    read_failed: bool,
    retry_read: Backoff,
    /// The licence id whose seat is held, and when its lease is due for renewal (Unix seconds).
    held: Option<(String, u64)>,
    /// The renewal or the user's request, running on its own thread.
    running: Option<JoinHandle<Result<(), AppError>>>,
    /// What the user asked for; `None` while a renewal runs. A refusal stays until the licence
    /// was read once.
    request: Option<SeatRequest>,
    retry: Backoff,
    /// When the floor was last written.
    floor_written: Option<Instant>,
}

impl Default for SeatFollower {
    fn default() -> Self {
        Self {
            known: None,
            read_failed: false,
            retry_read: Backoff::with_policy(RETRY),
            held: None,
            running: None,
            request: None,
            retry: Backoff::with_policy(RETRY),
            floor_written: None,
        }
    }
}

impl SeatFollower {
    pub(crate) fn observed(
        &mut self,
        license: Option<String>,
        access: FeatureAccess,
        seats: Option<&Seats>,
    ) -> FeatureAccess {
        let mut request = self.request.clone();
        if let ProStatus::Free(FreeReason::Refused(id)) = access.status()
            && (id == pro_ids::ERROR_SEAT_STORE_LOCKED.as_str()
                || id == pro_ids::ERROR_SEAT_STORE_WAITING.as_str()
                || id == pro_ids::ERROR_SEAT_STORE_DENIED.as_str()
                || id == ids::ERROR_ACCESS_STORE_UNAVAILABLE.as_str())
        {
            self.read_failed = true;
            if let Some((known, previous)) = &self.known
                && Some(known) == license.as_ref()
                && previous
                    .valid_until()
                    .is_some_and(|end| seats.is_some_and(|s| s.clock.now() < end))
            {
                request.get_or_insert_with(|| SeatRequest::StoreError(id.clone()));
                return previous.clone().with_request(request);
            }
        } else {
            self.read_failed = false;
            self.known = license.map(|id| (id, access.clone()));
        }
        access.with_request(request)
    }

    /// Notes which seat the stored key `license` holds here, even one whose lease ended,
    /// and when it is due for renewal.
    pub(crate) fn plan(&mut self, seats: Option<&Seats>, license: Option<String>) {
        self.request
            .take_if(|request| *request != SeatRequest::Waiting);
        let (Some(seats), Some(license)) = (seats, license) else {
            self.held = None;
            self.read_failed = false;
            self.retry_read.record_success();
            return;
        };
        if self.read_failed {
            return;
        }
        match seats.renewal_due(&license) {
            Ok(due) => self.held = due.map(|due| (license, due)),
            Err(crate::seat::SeatStoreError::Damaged) => self.held = None,
            Err(_) => self.read_failed = true,
        }
        if !self.read_failed {
            self.retry_read.record_success();
        }
    }

    /// Runs `request` for the user in the background, after the request that runs now, if any.
    pub(crate) fn ask(&mut self, request: impl FnOnce() -> Result<(), AppError> + Send + 'static) {
        let before = self.running.take();
        self.request = Some(SeatRequest::Waiting);
        self.running = Some(std::thread::spawn(move || {
            // The answer of this request stands for both: the seat it leaves is planned anew.
            if let Some(before) = before {
                let _ = before.join();
            }
            request()
        }));
    }

    /// One poll of the seat: collects a finished request, re-reads the licence once the lease
    /// ended, starts a due renewal, and writes the floor. No borrow of `cell` is held while
    /// `host` reads the licence again, since that plans the renewal anew.
    pub(crate) fn follow(
        cell: &RefCell<Self>,
        seats: Option<&Seats>,
        now: Instant,
        host: &mut dyn LicenseHost,
    ) {
        let Some(seats) = seats.cloned() else {
            return;
        };
        let finished = cell
            .borrow_mut()
            .running
            .take_if(|running| running.is_finished());
        if let Some(running) = finished {
            let outcome = running
                .join()
                .unwrap_or_else(|_| Err(AppError::new(pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE)));
            if let Err(error) = &outcome {
                host.report(error);
            }
            let asked = cell.borrow_mut().request.take().is_some();
            if asked {
                cell.borrow_mut().request = outcome.as_ref().err().map(|error| {
                    if error.message_id() == pro_ids::ERROR_SEAT_CONFIRM {
                        SeatRequest::ConfirmInstallation
                    } else {
                        SeatRequest::Refused(host.text(error))
                    }
                });
            }
            host.reload_license();
            let mut seat = cell.borrow_mut();
            // A new lease that is due already means a wrong clock: pause, or each poll asks again.
            let due = seat
                .held
                .as_ref()
                .is_some_and(|(_, due)| seats.clock.now() >= *due);
            if outcome.is_ok() && !due {
                seat.retry.record_success();
            } else if !asked {
                seat.retry.record_failure(now);
            }
        }
        if cell.borrow().running.is_some() {
            return;
        }
        if cell.borrow().read_failed {
            let due = {
                let mut seat = cell.borrow_mut();
                if seat.retry_read.next_at().is_none() {
                    seat.retry_read.record_failure(now);
                }
                seat.retry_read.next_at().unwrap_or(now)
            };
            if now < due
                && !seats.store.read_ready()
                && FeatureAccess::read(host.access())
                    .valid_until()
                    .is_none_or(|end| seats.clock.now() < end)
            {
                return;
            }
            cell.borrow_mut().retry_read.record_failure(now);
            host.reload_license();
            if cell.borrow().read_failed {
                return;
            }
        }
        let wall = seats.clock.now();
        if FeatureAccess::read(host.access())
            .valid_until()
            .is_some_and(|end| wall >= end)
        {
            host.reload_license();
        }
        let mut seat = cell.borrow_mut();
        if seat.read_failed {
            return;
        }
        if let Some((license, due)) = seat.held.clone()
            && wall >= due
            && seat.retry.admit(now)
        {
            seat.running = Some(std::thread::spawn(move || seats.refresh(&license)));
            return;
        }
        if seat.held.is_some() && seat.floor_written.is_none_or(|at| now >= at + FLOOR_EVERY) {
            seat.floor_written = Some(now);
            drop(seat);
            if let Err(error) = seats.advance_floor() {
                host.report(&error);
                host.reload_license();
            }
        }
    }

    /// When the seat next needs a poll: a running renewal, the renewal or its retry, the lease
    /// end, or the next floor write.
    pub(crate) fn deadline(
        &self,
        seats: &Seats,
        now: Instant,
        access: &FeatureAccess,
    ) -> Option<Instant> {
        if self.running.is_some() {
            return Some(now + tessera_core::timing::POLL_INTERVAL);
        }
        let wall = seats.clock.now();
        let at = |unix: u64| now + Duration::from_secs(unix.saturating_sub(wall));
        if self.read_failed {
            let retry = self.retry_read.next_at().unwrap_or(now);
            return Some(access.valid_until().map_or(retry, |end| retry.min(at(end))));
        }
        let (_, due) = self.held.as_ref()?;
        let renewal = at(*due).max(self.retry.next_at().unwrap_or(now));
        let floor = self
            .floor_written
            .map_or(now, |written| written + FLOOR_EVERY);
        [Some(renewal), access.valid_until().map(at), Some(floor)]
            .into_iter()
            .flatten()
            .min()
    }
}
