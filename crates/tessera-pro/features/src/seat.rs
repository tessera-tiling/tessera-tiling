// SPDX-License-Identifier: Elastic-2.0
//! The seat: the signed lease and refresh secret that let a verified key grant
//! Pro on this installation, and the issuer exchanges that obtain, renew and
//! release them.
//!
//! The whole local state is one value in one secure-store item, so every
//! change replaces it at once. Mutations hold a lock file, so the daemon and
//! the command line never rotate the same secret twice.

mod record;

use std::fmt;
use std::fs::{File, TryLockError};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::i18n::ids as pro_ids;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tessera_i18n::{Message, ids};
use tessera_license::{
    ClockError, Lease, LeaseError, SeatProof, TimeSample, TrustedLeaseKey, effective_time,
    verify_lease,
};
use thiserror::Error;

use tessera_app::AppError;

/// A seat is renewed once its lease is this old, in seconds (7 days).
pub const REFRESH_AFTER: u64 = 7 * 86_400;

/// Why the secure store could not be used.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum SeatStoreError {
    /// The stored record cannot be decoded; only an activation replaces it.
    #[error("error-seat-damaged")]
    Damaged,
    /// The store exists but is locked; the user must unlock it.
    #[error("error-seat-store-locked")]
    Locked,
    /// The store has not answered yet.
    #[error("error-seat-store-waiting")]
    Waiting,
    /// The store could not be accessed.
    #[error("error-seat-store-denied")]
    Denied,
    /// The store failed or is absent.
    #[error("error-access-store-unavailable")]
    Unavailable,
}

/// Where the seat credential lives: the platform's credential store, or a
/// file only the user can read.
pub trait SeatStore: Send + Sync {
    /// Connects the session wake channel without opening the store.
    fn set_waker(&self, _waker: Arc<dyn Fn() + Send + Sync>) {}
    /// Whether an earlier pending read has completed.
    fn read_ready(&self) -> bool {
        false
    }
    /// The user acted: the next read or save may open the unlock prompt of the store. An answer
    /// that an open prompt still owes counts for this action.
    fn allow_prompt(&self) {}

    /// The stored bytes; `None` when nothing was stored yet.
    fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError>;
    /// Preserve damaged bytes separately before any repair. Fail closed by default.
    fn backup(&self, _date: &str, _bytes: &[u8]) -> Result<(), SeatStoreError> {
        Err(SeatStoreError::Unavailable)
    }

    /// Replaces the stored bytes.
    fn save(&self, bytes: &[u8]) -> Result<(), SeatStoreError>;
}

/// Why the issuer gave no answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum IssuerError {
    /// The request never reached the issuer.
    #[error("error-seat-issuer-unreachable")]
    Unreachable,
    /// The request may have been processed but its answer was lost.
    #[error("error-seat-issuer-uncertain")]
    Uncertain,
}

/// The seat issuer: posts a JSON body to one route and returns the JSON answer.
pub trait Issuer: Send + Sync {
    fn post(&self, route: &str, body: &Value) -> Result<Value, IssuerError>;
}

/// The wall clock in Unix seconds.
pub trait UnixClock: Send + Sync {
    fn now(&self) -> u64;
}

/// The system wall clock.
#[derive(Debug)]
pub struct SystemUnixClock;

impl UnixClock for SystemUnixClock {
    fn now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    }
}

/// The local seat machinery: its store, issuer, clock, lock file and lease keys.
#[derive(Clone)]
pub struct Seats {
    pub store: Arc<dyn SeatStore>,
    pub issuer: Arc<dyn Issuer>,
    pub clock: Arc<dyn UnixClock>,
    /// The file locked while the state changes; `None` takes no lock.
    pub lock: Option<PathBuf>,
    /// The public keys a lease may be signed with.
    pub lease_keys: &'static [TrustedLeaseKey],
    /// Set while nobody waits any more for the store to answer an action of the user.
    pub stop: Arc<AtomicBool>,
}

// Hand-written: the ports are trait objects without `Debug`.
impl fmt::Debug for Seats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seats")
            .field("lock", &self.lock)
            .finish_non_exhaustive()
    }
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    installation: String,
    #[serde(default)]
    seats: Vec<Seat>,
    /// The receipt of a request whose answer was lost.
    #[serde(default)]
    pending: Option<String>,
    /// The highest trusted time seen, in Unix seconds.
    #[serde(default)]
    floor: u64,
    /// Why the last seat was lost, as a message id.
    #[serde(default)]
    notice: Option<String>,
    /// The user asked for the change, so a save may open the unlock prompt of the store.
    #[serde(skip)]
    asked: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Seat {
    license: String,
    generation: u64,
    secret: String,
    lease: String,
    issued: u64,
    expires: u64,
}

#[derive(Deserialize)]
struct Answer {
    outcome: String,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    now: Option<u64>,
    #[serde(default)]
    lease: Option<String>,
    #[serde(default)]
    secret: Option<String>,
    #[serde(default)]
    generation: Option<u64>,
    #[serde(default)]
    expires: Option<u64>,
    #[serde(default)]
    retry_at: Option<u64>,
}

impl Answer {
    /// The seat an `ok` answer grants.
    fn seat(&self) -> Option<Seat> {
        Some(Seat {
            license: self.license.clone()?,
            generation: self.generation?,
            secret: self.secret.clone()?,
            lease: self.lease.clone()?,
            issued: self.now?,
            expires: self.expires?,
        })
    }

    /// The error an answer other than `ok` stands for.
    fn error(&self) -> AppError {
        let id = match self.outcome.as_str() {
            "invalid_key" => pro_ids::ERROR_SEAT_INVALID_KEY,
            "update_required" => pro_ids::ERROR_SEAT_UPDATE_REQUIRED,
            "rate_limited" => pro_ids::ERROR_SEAT_RATE_LIMITED,
            "licence_inactive" => pro_ids::ERROR_SEAT_LICENSE_INACTIVE,
            "seat_exists" => pro_ids::ERROR_SEAT_EXISTS,
            "seat_limit_reached" => pro_ids::ERROR_SEAT_LIMIT_REACHED,
            "cloned" => pro_ids::ERROR_SEAT_CLONED,
            "seat_inactive" | "invalid_secret" => pro_ids::ERROR_SEAT_INACTIVE,
            _ => pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE,
        };
        match self.retry_at {
            Some(at) => AppError::with_text_args(id, vec![("time", crate::access::utc_minute(at))]),
            None => AppError::new(id),
        }
    }
}

fn store_error(error: SeatStoreError) -> AppError {
    AppError::new(match error {
        SeatStoreError::Damaged => pro_ids::ERROR_SEAT_DAMAGED,
        SeatStoreError::Locked => pro_ids::ERROR_SEAT_STORE_LOCKED,
        SeatStoreError::Waiting => pro_ids::ERROR_SEAT_STORE_WAITING,
        SeatStoreError::Denied => pro_ids::ERROR_SEAT_STORE_DENIED,
        SeatStoreError::Unavailable => ids::ERROR_ACCESS_STORE_UNAVAILABLE,
    })
}

fn issuer_error(error: IssuerError) -> AppError {
    AppError::new(match error {
        IssuerError::Unreachable => pro_ids::ERROR_SEAT_ISSUER_UNREACHABLE,
        IssuerError::Uncertain => pro_ids::ERROR_SEAT_ISSUER_UNCERTAIN,
    })
}

/// 128 random bits as hex: an installation id or a receipt.
fn random_id() -> Result<String, AppError> {
    let mut bits = [0u8; 16];
    getrandom::fill(&mut bits).map_err(|_| AppError::new(ids::ERROR_ACCESS_STORE_UNAVAILABLE))?;
    Ok(bits.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// What a lookup found for a licence: the Unix second its lease ends (`None`
/// once it ended with no renewal refused), or the catalog id of why it grants nothing.
pub type LeaseLookup = Result<Option<u64>, Message>;

/// The catalog message an error displays as; every seat and lease error id
/// is in the catalogs, so the fallback is never reached.
fn message(error: &impl fmt::Display) -> Message {
    Message::new(error.to_string()).unwrap_or(ids::ERROR_ACCESS_STORE_UNAVAILABLE)
}

impl Seats {
    fn kids(&self) -> Vec<&'static str> {
        self.lease_keys.iter().map(|key| key.kid).collect()
    }

    fn load(&self) -> Result<State, SeatStoreError> {
        // Only explicit activation can repair a damaged record.
        match self.record()? {
            record::Record::Ready(state) => Ok(state),
            record::Record::Damaged(_) => Err(SeatStoreError::Damaged),
        }
    }

    fn save(&self, state: &State) -> Result<(), AppError> {
        let bytes =
            serde_json::to_vec(state).map_err(|_| store_error(SeatStoreError::Unavailable))?;
        if state.asked {
            self.store.allow_prompt();
        }
        self.store.save(&bytes).map_err(store_error)
    }

    /// Runs `change` on the stored state with the lock file held; an
    /// installation without an id gets one first.
    fn locked<T>(
        &self,
        change: impl FnOnce(&mut State) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let _guard = self.exclusive()?;
        self.changed(change)
    }

    fn exclusive(&self) -> Result<Option<File>, AppError> {
        let guard = self.lock_file()?;
        if let Some(file) = &guard {
            file.lock()
                .map_err(|_| store_error(SeatStoreError::Unavailable))?;
        }
        Ok(guard)
    }

    /// The lock file, open and not locked yet; `None` when this installation takes no lock.
    fn lock_file(&self) -> Result<Option<File>, AppError> {
        self.lock
            .as_ref()
            .map(|path| {
                File::options()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(path)
                    .map_err(|_| store_error(SeatStoreError::Unavailable))
            })
            .transpose()
    }

    /// Runs `change` on the stored state; the caller holds the lock.
    fn changed<T>(
        &self,
        change: impl FnOnce(&mut State) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut state = self.load().map_err(store_error)?;
        change(&mut state)
    }

    /// Sends `body` to `route` with a fresh receipt saved first, so a lost
    /// answer is asked for again before anything else.
    fn exchange(
        &self,
        state: &mut State,
        route: &str,
        mut body: Value,
    ) -> Result<Answer, AppError> {
        let receipt = random_id()?;
        state.pending = Some(receipt.clone());
        self.save(state)?;
        body["receipt"] = receipt.into();
        let answer = self.issuer.post(route, &body);
        if !matches!(answer, Err(IssuerError::Uncertain)) {
            state.pending = None;
        }
        let answer = answer.map_err(issuer_error);
        // The outcome is decided by the caller; a malformed answer changes nothing.
        let answer = answer.and_then(|value| {
            serde_json::from_value::<Answer>(value)
                .map_err(|_| AppError::new(pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE))
        });
        if answer.is_err() {
            self.save(state)?;
        }
        answer
    }

    /// Asks again for the answer of a request whose answer was lost.
    ///
    /// Only an answer that settles the request drops the receipt: the stored
    /// result, or `receipt_unavailable` when the issuer holds none. Any other
    /// answer keeps it and fails the operation, so no other request replaces
    /// the receipt before the issuer could answer it.
    fn settle(&self, state: &mut State) -> Result<(), AppError> {
        let Some(receipt) = state.pending.clone() else {
            return Ok(());
        };
        let answer = self
            .issuer
            .post("receipt", &json!({ "receipt": receipt }))
            .map_err(issuer_error)?;
        let answer = serde_json::from_value::<Answer>(answer)
            .map_err(|_| AppError::new(pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE))?;
        match answer.outcome.as_str() {
            "ok" => self.keep(
                state,
                answer
                    .seat()
                    .ok_or_else(|| AppError::new(pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE))?,
            ),
            "receipt_unavailable" => {}
            _ => return Err(answer.error()),
        }
        state.pending = None;
        self.save(state)
    }

    /// Puts `seat` in place of any seat of its licence. The issue time that its lease signs
    /// becomes the trusted time, also when it is earlier: a wrong clock may have raised the floor.
    fn keep(&self, state: &mut State, seat: Seat) {
        if let Ok(lease) = self.verified(state, &seat, seat.issued) {
            state.floor = lease.issued_at();
        }
        state.seats.retain(|held| held.license != seat.license);
        state.seats.push(seat);
        state.notice = None;
    }

    /// Activates `key` (for licence `license`) online, then runs `store_key`.
    ///
    /// A seat already held for the licence is kept without asking the issuer.
    /// When `store_key` fails, the new seat is kept beside the previous one,
    /// so the key file and the access it gives stay as they were.
    pub fn activate(
        &self,
        key: &str,
        license: &str,
        store_key: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        self.activate_with_consent(key, license, false, store_key)
    }

    pub(crate) fn activate_with_consent(
        &self,
        key: &str,
        license: &str,
        confirmed: bool,
        store_key: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let _guard = self.exclusive()?;
        let mut record = match self.answered().map_err(store_error)? {
            record::Record::Ready(state) => state,
            record::Record::Damaged(bytes) => {
                let state = match record::recover(&bytes, license) {
                    Some(state) => state,
                    None if confirmed => State::default(),
                    None => return Err(AppError::new(pro_ids::ERROR_SEAT_CONFIRM)),
                };
                self.set_aside(&bytes).map_err(store_error)?;
                state
            }
        };
        let state = &mut record;
        state.asked = true;
        if state.installation.is_empty() {
            state.installation = random_id()?;
        }
        self.settle(state)?;
        if state
            .seats
            .iter()
            .any(|seat| seat.license == license && seat.lease.is_empty())
        {
            self.renew(state, license)?;
        }
        if !state.seats.iter().any(|seat| seat.license == license) {
            let body = json!({
                "key": key.trim(),
                "installation": state.installation,
                "kids": self.kids(),
            });
            let answer = self.exchange(state, "activate", body)?;
            let Some(seat) = answer.seat().filter(|_| answer.outcome == "ok") else {
                self.save(state)?;
                return Err(answer.error());
            };
            self.keep(state, seat);
            self.save(state)?;
        }
        store_key()?;
        state.seats.retain(|seat| seat.license == license);
        self.save(state)
    }

    /// Renews the lease of licence `license`, when this installation holds one.
    ///
    /// A clone, a released seat or an inactive licence drops the seat and
    /// records why; an older app, or a seat whose place was taken while its
    /// lease was over, keeps its lease until it ends and records why.
    pub fn refresh(&self, license: &str) -> Result<(), AppError> {
        self.locked(|state| {
            self.settle(state)?;
            self.renew(state, license)
        })
    }

    fn renew(&self, state: &mut State, license: &str) -> Result<(), AppError> {
        let Some(seat) = state
            .seats
            .iter()
            .find(|seat| seat.license == license)
            .cloned()
        else {
            return Ok(());
        };
        let body = json!({
            "license": seat.license,
            "installation": state.installation,
            "secret": seat.secret,
            "kids": self.kids(),
        });
        let answer = self.exchange(state, "refresh", body)?;
        if let Some(seat) = answer.seat().filter(|_| answer.outcome == "ok") {
            self.keep(state, seat);
            return self.save(state);
        }
        let error = answer.error();
        match answer.outcome.as_str() {
            "cloned" | "seat_inactive" | "invalid_secret" | "licence_inactive" => {
                state.seats.retain(|held| held.license != license);
                state.notice = Some(error.message_id().as_str().to_owned());
            }
            // The seat is kept: a refresh into a freed place renews it.
            "update_required" | "seat_limit_reached" => {
                state.notice = Some(error.message_id().as_str().to_owned());
            }
            _ => {}
        }
        self.save(state)?;
        Err(error)
    }

    /// Releases the seat of licence `license` on the issuer and forgets it here.
    pub fn deactivate(&self, license: &str) -> Result<(), AppError> {
        self.asked(|state| {
            self.settle(state)?;
            let Some(seat) = state
                .seats
                .iter()
                .find(|seat| seat.license == license)
                .cloned()
            else {
                return Ok(());
            };
            let body = json!({
                "license": seat.license,
                "installation": state.installation,
                "secret": seat.secret,
            });
            let answer = self.exchange(state, "deactivate", body)?;
            match answer.outcome.as_str() {
                // A secret the issuer no longer knows has no seat left to release.
                "ok" | "invalid_secret" => {
                    state.seats.retain(|held| held.license != license);
                    self.save(state)
                }
                _ => {
                    self.save(state)?;
                    Err(answer.error())
                }
            }
        })
    }

    /// When the seat of licence `license` is due for renewal, in Unix seconds: 0, so at
    /// once, while the clock check fails, because only a new lease corrects the trusted time.
    pub fn refresh_due(&self, license: &str) -> Option<u64> {
        self.renewal_due(license).ok().flatten()
    }

    pub(crate) fn renewal_due(&self, license: &str) -> Result<Option<u64>, SeatStoreError> {
        let state = self.load()?;
        let Some(seat) = state.seats.iter().find(|seat| seat.license == license) else {
            return Ok(None);
        };
        Ok(Some(match self.trusted_now(&state) {
            Ok(_) => seat.issued.saturating_add(REFRESH_AFTER),
            Err(_) => 0,
        }))
    }

    /// The time the lease checks use, unless the clock is behind the trusted time.
    fn trusted_now(&self, state: &State) -> Result<u64, ClockError> {
        effective_time(TimeSample {
            wall: self.clock.now(),
            floor: state.floor,
        })
        .map(|time| time.now)
    }

    /// The lease of `seat`, verified for this installation at `now`.
    fn verified(&self, state: &State, seat: &Seat, now: u64) -> Result<Lease, LeaseError> {
        let proof = SeatProof {
            license_id: &seat.license,
            installation_id: &state.installation,
            generation: seat.generation,
            secret: &seat.secret,
        };
        verify_lease(&seat.lease, self.lease_keys, &proof, now)
    }

    /// Raises the stored trusted time to the wall clock, so a later rollback
    /// is noticed. Writes nothing while another change holds the lock: that change may wait
    /// for the issuer, and the caller is the thread that arranges windows.
    pub fn advance_floor(&self) -> Result<(), AppError> {
        let now = self.clock.now();
        let guard = self.lock_file()?;
        match guard.as_ref().map(File::try_lock) {
            None | Some(Ok(())) => {}
            Some(Err(TryLockError::WouldBlock)) => return Ok(()),
            Some(Err(TryLockError::Error(_))) => {
                return Err(store_error(SeatStoreError::Unavailable));
            }
        }
        self.changed(|state| {
            if state.installation.is_empty() || now <= state.floor {
                return Ok(());
            }
            state.floor = now;
            self.save(state)
        })
    }

    /// Whether this installation holds a lease for licence `license` that grants
    /// Pro now: the Unix second it ends, `None` once it ended while no renewal
    /// was refused, or the catalog id of why not.
    pub fn lease(&self, license: &str) -> LeaseLookup {
        let state = self.load().map_err(|error| message(&error))?;
        let reason = || {
            state
                .notice
                .clone()
                .and_then(|notice| Message::new(notice).ok())
                .unwrap_or(pro_ids::ERROR_LEASE_PENDING)
        };
        let Some(seat) = state.seats.iter().find(|seat| seat.license == license) else {
            return Err(reason());
        };
        let now = self.trusted_now(&state).map_err(|error| message(&error))?;
        match self.verified(&state, seat, now) {
            Ok(lease) => Ok(Some(lease.expires_at())),
            Err(LeaseError::Expired) if state.notice.is_some() => Err(reason()),
            // Signed, bound to this seat and not rolled back: Pro stays on until a renewal is refused.
            Err(LeaseError::Expired) => Ok(None),
            Err(error) => Err(message(&error)),
        }
    }
}
