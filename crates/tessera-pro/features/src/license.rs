// SPDX-License-Identifier: Elastic-2.0
//! The licence: which Pro features the session may use, and the rules that
//! write or delete the key file.
//!
//! [`crate::license_file`] reads and writes the file as bytes; the decisions
//! that need the verifier live here.

use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::access::{Access, FeatureAccess, FreeReason, ProFeature, ProStatus, SeatRequest};
use crate::i18n::ids as pro_ids;
use tessera_app::AppError;
use tessera_app::FeatureGate;
use tessera_app::{Feature, LicenseChange, LicenseHost, LicensePort, LicenseState};
use tessera_i18n::{Message, ids};
use tessera_license::{LicenseError, TrustedKey, verify};
use tessera_ui::Platform;

use crate::license_file::{
    LicenseFile, delete_license_file, move_aside, read_license_file, write_license_file_atomic,
};
use crate::renewal::SeatFollower;
use crate::seat::Seats;

/// The exit status of a command that needs Pro where it is not active.
pub const PRO_REQUIRED_EXIT: u8 = 4;

/// Where the session reads its licence and which keys it trusts.
///
/// Pattern: none; a plain value.
#[derive(Clone, Debug)]
pub struct LicenseSource {
    /// The licence file; `None` where the platform has no state folder.
    pub path: Option<PathBuf>,
    /// The public keys a licence may be signed with.
    pub trusted: &'static [TrustedKey],
    /// The seat a key needs to grant Pro here; `None` grants nothing.
    pub seats: Option<Seats>,
}

impl LicenseSource {
    /// The licence at `path` with the shipped keys and this installation's seat.
    pub fn of(path: Option<PathBuf>) -> Self {
        Self {
            seats: path.as_deref().and_then(crate::seat_platform::seats),
            path,
            trusted: tessera_license::TRUSTED,
        }
    }

    /// The same for a program that no user started: reading the seat never asks for anything.
    pub fn quiet(path: Option<PathBuf>) -> Self {
        Self {
            seats: path.as_deref().and_then(crate::seat_platform::quiet_seats),
            path,
            trusted: tessera_license::TRUSTED,
        }
    }
}

/// The access a licence file and the local seat give on `platform`; `None`
/// is an unknown platform.
pub fn resolve(
    platform: Option<Platform>,
    file: LicenseFile,
    trusted: &[TrustedKey],
    seats: Option<&Seats>,
) -> FeatureAccess {
    // A platform added later stays closed until `offered` lists it.
    if !offered(platform) {
        return FeatureAccess::unknown_platform();
    }
    let access = FeatureAccess::offered;
    match status(file, trusted, seats) {
        (status, Some(end)) => access(status).with_valid_until(end),
        (status, None) => access(status),
    }
}

/// The status a key gives, and when the lease behind it ends.
fn status(
    file: LicenseFile,
    trusted: &[TrustedKey],
    seats: Option<&Seats>,
) -> (ProStatus, Option<u64>) {
    let refused = |id: String| (ProStatus::Free(FreeReason::Refused(id)), None);
    let license = match file {
        LicenseFile::Absent => return (ProStatus::Free(FreeReason::Absent), None),
        LicenseFile::Unreadable(_) => return (ProStatus::Free(FreeReason::Unreadable), None),
        LicenseFile::Text(text) => match verify(&text, trusted) {
            Ok(license) => license,
            Err(error) => return refused(refusal(error).as_str().to_owned()),
        },
    };
    let lease = seats.map_or(Err(pro_ids::ERROR_LEASE_PENDING), |seats| {
        seats.lease(license.id())
    });
    match lease {
        Ok(end) => (
            ProStatus::Licensed {
                holder: license.holder().map(str::to_owned),
            },
            end,
        ),
        Err(id) => refused(id.as_str().to_owned()),
    }
}

/// The catalog id of a refused key.
fn refusal(error: LicenseError) -> Message {
    match error {
        LicenseError::Malformed => pro_ids::ERROR_LICENSE_MALFORMED,
        LicenseError::UnknownKeyId => pro_ids::ERROR_LICENSE_UNKNOWN_KEY_ID,
        LicenseError::BadSignature => pro_ids::ERROR_LICENSE_BAD_SIGNATURE,
        LicenseError::UnsupportedVersion => pro_ids::ERROR_LICENSE_UNSUPPORTED_VERSION,
        LicenseError::IdNotAllowed => pro_ids::ERROR_LICENSE_ID_NOT_ALLOWED,
        LicenseError::NoProEntitlement => pro_ids::ERROR_LICENSE_NO_PRO_ENTITLEMENT,
        LicenseError::TooLarge => pro_ids::ERROR_LICENSE_TOO_LARGE,
    }
}

/// Whether Pro is sold on `platform`, so a licence file has a meaning there.
pub fn offered(platform: Option<Platform>) -> bool {
    matches!(
        platform,
        Some(Platform::Linux | Platform::MacOs | Platform::Windows)
    )
}

/// How a report names `access`.
fn access_word(access: Access) -> &'static str {
    match access {
        Access::Available => "available",
        Access::Locked => "locked",
        Access::Unsupported => "unsupported",
    }
}

/// What a session reports about its licence: the status, each feature's
/// access and the file it reads. The holder's name is never part of it.
pub fn license_report(access: &FeatureAccess, path: Option<&Path>) -> serde_json::Value {
    let features: serde_json::Map<_, _> = ProFeature::ALL
        .iter()
        .map(|&feature| {
            (
                feature.feature().0.replace('-', "_"),
                serde_json::json!(access_word(access.access(feature))),
            )
        })
        .collect();
    let mut report = serde_json::json!({
        "status": "free",
        "features": features,
        "path": path.map(|path| path.display().to_string()),
    });
    let reason = match access.status() {
        ProStatus::Licensed { .. } => {
            report["status"] = "licensed".into();
            if let Some(SeatRequest::StoreError(id)) = access.request() {
                report["reason"] = id.clone().into();
            }
            if let Some(end) = access.valid_until() {
                report["lease_expires"] = end.into();
            }
            return report;
        }
        ProStatus::Free(FreeReason::Absent) => "absent",
        ProStatus::Free(FreeReason::Unreadable) => "unreadable",
        ProStatus::Free(FreeReason::NotRead) => "not_read",
        ProStatus::Free(FreeReason::Refused(id)) => id,
    };
    report["reason"] = reason.into();
    report
}

/// The access `source` gives on `platform`.
pub fn read_on(platform: Option<Platform>, source: &LicenseSource) -> FeatureAccess {
    let file = match (&source.path, offered(platform)) {
        (Some(path), true) => read_license_file(path),
        _ => LicenseFile::Absent,
    };
    resolve(platform, file, source.trusted, source.seats.as_ref())
}

/// The id of the key stored for `source`, when it verifies.
fn stored_id(source: &LicenseSource) -> Option<String> {
    let LicenseFile::Text(text) = read_license_file(source.path.as_ref()?) else {
        return None;
    };
    verify(&text, source.trusted)
        .ok()
        .map(|license| license.id().to_owned())
}

fn with_path(id: Message, path: &Path) -> AppError {
    AppError::with_text_args(id, vec![("path", path.display().to_string())])
}

/// Refuses `feature` unless `access` allows it: `error-pro-required` when Pro
/// is sold here but not active, the platform error otherwise.
pub fn require(access: &FeatureAccess, feature: ProFeature) -> Result<(), AppError> {
    match access.access(feature) {
        Access::Available => Ok(()),
        Access::Locked => Err(pro_required()),
        Access::Unsupported => Err(AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE)),
    }
}

/// The refusal of a feature Pro gives, where Pro is sold but not active.
fn pro_required() -> AppError {
    AppError::new(ids::ERROR_PRO_REQUIRED).with_exit_status(Some(PRO_REQUIRED_EXIT))
}

/// Activates `text` online and stores it at `path`; an empty `text`
/// activates the key already stored there.
///
/// Nothing is sent unless the key verifies. A current file that is unreadable
/// or holds a key that does not verify is moved aside, never overwritten or
/// deleted. Any failure leaves the current file, and the access it gives, in
/// place.
pub fn activate(
    path: &Path,
    text: &str,
    trusted: &'static [TrustedKey],
    seats: Option<&Seats>,
) -> Result<(), AppError> {
    activation(path, text, trusted, seats, false)?()
}

/// The checks of [`activate`], and what is left: the request to the issuer.
pub(crate) fn activation(
    path: &Path,
    text: &str,
    trusted: &'static [TrustedKey],
    seats: Option<&Seats>,
    confirmed: bool,
) -> Result<impl FnOnce() -> Result<(), AppError> + Send + 'static, AppError> {
    let stored;
    let text = if text.trim().is_empty() {
        stored = match read_license_file(path) {
            LicenseFile::Text(text) => text,
            LicenseFile::Absent | LicenseFile::Unreadable(_) => {
                return Err(AppError::new(pro_ids::ERROR_LICENSE_MALFORMED));
            }
        };
        stored.as_str()
    } else {
        text
    };
    let license = verify(text, trusted).map_err(|error| AppError::new(refusal(error)))?;
    let seats = seats
        .cloned()
        .ok_or_else(|| AppError::new(ids::ERROR_ACCESS_STORE_UNAVAILABLE))?;
    let (path, text) = (path.to_owned(), text.to_owned());
    let id = license.id().to_owned();
    let had_key = read_license_file(&path) != LicenseFile::Absent;
    Ok(move || {
        seats.activate_with_consent(&text, &id, confirmed, || {
            store_key(&path, &text, trusted, had_key)
        })
    })
}

/// Writes `text` at `path`, setting aside a current file that does not verify. A file that was
/// there when the activation started, `had_key`, and is gone was removed by the user: it stays so.
fn store_key(
    path: &Path,
    text: &str,
    trusted: &[TrustedKey],
    had_key: bool,
) -> Result<(), AppError> {
    let set_aside = match read_license_file(path) {
        // shortcut: a removal between this read and the write is overwritten; lock the file if it matters.
        LicenseFile::Absent if had_key => {
            return Err(AppError::new(pro_ids::ERROR_LICENSE_REMOVED_MEANWHILE));
        }
        LicenseFile::Absent => false,
        LicenseFile::Unreadable(_) => true,
        LicenseFile::Text(current) => verify(&current, trusted).is_err(),
    };
    if set_aside {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        move_aside(path, now).map_err(|error| {
            let id = if error.kind() == std::io::ErrorKind::AlreadyExists {
                pro_ids::ERROR_LICENSE_BACKUP_EXISTS
            } else {
                pro_ids::ERROR_LICENSE_FILE_WRITE
            };
            with_path(id, path)
        })?;
    }
    write_license_file_atomic(path, text.trim())
        .map_err(|_| with_path(pro_ids::ERROR_LICENSE_FILE_WRITE, path))
}

/// Releases this installation's seat for the key at `path`; the key file stays.
pub fn deactivate(
    path: &Path,
    trusted: &[TrustedKey],
    seats: Option<&Seats>,
) -> Result<(), AppError> {
    release(path, trusted, seats)?()
}

/// The checks of [`deactivate`], and what is left: the request to the issuer.
fn release(
    path: &Path,
    trusted: &[TrustedKey],
    seats: Option<&Seats>,
) -> Result<impl FnOnce() -> Result<(), AppError> + Send + 'static, AppError> {
    let LicenseFile::Text(text) = read_license_file(path) else {
        return Err(with_path(pro_ids::ERROR_LICENSE_FILE_UNREADABLE, path));
    };
    let license = verify(&text, trusted).map_err(|error| AppError::new(refusal(error)))?;
    let seats = seats
        .cloned()
        .ok_or_else(|| AppError::new(ids::ERROR_ACCESS_STORE_UNAVAILABLE))?;
    let id = license.id().to_owned();
    Ok(move || seats.deactivate(&id))
}

/// Deletes the licence at `path` when it verifies; an absent file is already removed.
/// The seat stays held until it is deactivated or its lease ends.
///
/// An unreadable file, or one whose key does not verify, is refused and kept.
pub fn remove(path: &Path, trusted: &[TrustedKey]) -> Result<(), AppError> {
    match read_license_file(path) {
        LicenseFile::Absent => Ok(()),
        LicenseFile::Text(text) if verify(&text, trusted).is_ok() => delete_license_file(path)
            .map_err(|_| with_path(pro_ids::ERROR_LICENSE_FILE_WRITE, path)),
        LicenseFile::Text(_) | LicenseFile::Unreadable(_) => {
            Err(with_path(pro_ids::ERROR_LICENSE_FILE_UNREADABLE, path))
        }
    }
}

/// The licence of the official build: the key file, its seat and the renewal
/// of the seat.
///
/// Pattern: Strategy (the [`LicensePort`] of the official build).
#[derive(Default)]
pub struct ProLicense {
    /// Read on first use: `--version` never locates the state folder. The
    /// seat opens the credential store only on its first seat operation.
    source: OnceCell<LicenseSource>,
    seat: RefCell<SeatFollower>,
}

impl ProLicense {
    /// The licence of this user: the file in the state folder, the shipped keys
    /// and this installation's seat.
    pub fn installed() -> Self {
        Self::default()
    }

    /// The same for a program that no user started: reading the seat never asks for anything.
    pub fn quiet() -> Self {
        Self::new(LicenseSource::quiet(installed_file()))
    }

    /// The licence `source` describes.
    pub fn new(source: LicenseSource) -> Self {
        Self {
            source: OnceCell::from(source),
            seat: RefCell::default(),
        }
    }

    /// Where the licence is read and which keys it trusts.
    pub fn source(&self) -> &LicenseSource {
        self.source
            .get_or_init(|| LicenseSource::of(installed_file()))
    }

    /// The source as [`Self::source`] gives it, with a failure to locate the
    /// licence file reported instead of read as no licence.
    fn located(&self) -> Result<&LicenseSource, AppError> {
        if let Some(source) = self.source.get() {
            return Ok(source);
        }
        let dirs = tessera_app::platform::dirs()?;
        Ok(self
            .source
            .get_or_init(|| LicenseSource::of(dirs.license_file().ok())))
    }

    /// The licence file, where `platform` gives it a meaning.
    fn writable_path(&self, platform: Option<Platform>) -> Result<&Path, AppError> {
        self.located()?
            .path
            .as_deref()
            .filter(|_| offered(platform))
            .ok_or_else(|| AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE))
    }
}

/// The licence file of this user, where it can be located.
fn installed_file() -> Option<PathBuf> {
    tessera_app::platform::dirs()
        .ok()
        .and_then(|dirs| dirs.license_file().ok())
}

impl LicensePort for ProLicense {
    fn set_waker(&self, waker: tessera_app::platform::LoopWaker) {
        if let Some(seats) = self.source().seats.as_ref() {
            seats
                .store
                .set_waker(std::sync::Arc::new(move || waker.wake()));
        }
    }

    fn access(&self, platform: Option<Platform>) -> Result<LicenseState, AppError> {
        let source = self.located()?;
        let access = read_on(platform, source);
        Ok(self
            .seat
            .borrow_mut()
            .observed(stored_id(source), access, source.seats.as_ref())
            .state())
    }

    fn granted(&self, access: &tessera_app::LicenseState) -> tessera_ui::extension::FeatureSet {
        FeatureAccess::read(access).granted()
    }

    fn gate(&self, access: &LicenseState, feature: Feature) -> FeatureGate {
        ProFeature::of(feature).map_or(FeatureGate::Unsupported, |feature| {
            FeatureAccess::read(access).access(feature).into()
        })
    }

    /// Refuses as [`require`] does; a lease that ended while the session ran
    /// refuses at once, before the access is resolved again. A feature Pro does
    /// not sell is unsupported.
    fn require(&self, access: &LicenseState, feature: Feature) -> Result<(), AppError> {
        let Some(feature) = ProFeature::of(feature) else {
            return Err(AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE));
        };
        let access = &FeatureAccess::read(access);
        let ended = access.valid_until().is_some_and(|end| {
            self.source()
                .seats
                .as_ref()
                .is_none_or(|seats| seats.clock.now() >= end)
        });
        if ended && access.access(feature) == Access::Available {
            return Err(pro_required());
        }
        require(access, feature)
    }

    fn change(
        &self,
        platform: Option<Platform>,
        change: LicenseChange<'_>,
    ) -> Result<(), AppError> {
        let path = self.writable_path(platform)?;
        let source = self.source();
        let seats = source.seats.as_ref();
        let mut follower = self.seat.borrow_mut();
        if let Some(seats) = seats {
            let stop = change == LicenseChange::StopWaiting;
            seats.stop.store(stop, std::sync::atomic::Ordering::SeqCst);
        }
        match change {
            LicenseChange::Activate(text) | LicenseChange::ConfirmInstallation(text) => {
                follower.ask(activation(
                    path,
                    text,
                    source.trusted,
                    seats,
                    matches!(change, LicenseChange::ConfirmInstallation(_)),
                )?);
            }
            LicenseChange::Deactivate => follower.ask(release(path, source.trusted, seats)?),
            LicenseChange::Remove => remove(path, source.trusted)?,
            LicenseChange::StopWaiting => {}
        }
        Ok(())
    }

    fn report(&self, access: &LicenseState) -> Option<serde_json::Value> {
        Some(license_report(
            &FeatureAccess::read(access),
            self.source().path.as_deref(),
        ))
    }

    fn plan(&self) {
        let source = self.source();
        self.seat
            .borrow_mut()
            .plan(source.seats.as_ref(), stored_id(source));
    }

    fn follow(&self, now: Instant, host: &mut dyn LicenseHost) {
        SeatFollower::follow(&self.seat, self.source().seats.as_ref(), now, host);
    }

    fn deadline(&self, now: Instant, access: &LicenseState) -> Option<Instant> {
        let seats = self.source().seats.as_ref()?;
        self.seat
            .borrow()
            .deadline(seats, now, &FeatureAccess::read(access))
    }
}
