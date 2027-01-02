// SPDX-License-Identifier: Elastic-2.0
//! The seat mechanisms: the credential store (Keychain, Credential Manager or
//! Secret Service, else a file only the user can read) and the issuer over HTTPS.

use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use keyring_core::{CredentialStore, Entry};
use serde_json::Value;

#[cfg(target_os = "linux")]
mod bus;
mod prompt;
#[cfg(any(target_os = "linux", test))]
mod secret_service;

use self::prompt::{Ask, Prompts, Turn, keyring_error};
use crate::seat::{Issuer, IssuerError, SeatStore, SeatStoreError, Seats, SystemUnixClock};

const ISSUER: &str = "https://keys.tesseratiling.app/v1/seats/";
const SERVICE: &str = "app.tesseratiling.Tessera";
const ACCOUNT: &str = "seat";
/// The largest answer read from the issuer.
const MAX_ANSWER_BYTES: u64 = 16 * 1024;

/// The seat machinery of this installation; its state sits beside the licence file.
pub(crate) fn seats(license_file: &Path) -> Option<Seats> {
    seats_opened_by(license_file, |file| store(file, Turn::Start))
}

/// The same for a program that no user started: reading the seat never asks for anything.
pub(crate) fn quiet_seats(license_file: &Path) -> Option<Seats> {
    seats_opened_by(license_file, |file| store(file, Turn::Quiet))
}

/// The seat machinery whose store `open` builds from the fallback file on
/// the first seat operation.
fn seats_opened_by(
    license_file: &Path,
    open: impl Fn(PathBuf) -> Arc<dyn SeatStore> + Send + Sync + 'static,
) -> Option<Seats> {
    let dir = license_file.parent()?;
    let fallback = dir.join("seat.json");
    Some(Seats {
        store: Arc::new(OnFirstUse {
            open: Box::new(move || open(fallback.clone())),
            store: OnceLock::new(),
            waker: std::sync::Mutex::new(None),
        }),
        issuer: Arc::new(HttpsIssuer::new()),
        clock: Arc::new(SystemUnixClock),
        lock: Some(dir.join("seat.lock")),
        lease_keys: tessera_license::TRUSTED_LEASE_KEYS,
        stop: Arc::default(),
    })
}

/// A store opened on its first load or save, so reading the licence with no
/// key installed never reads the credential store or shows its prompt.
///
/// Pattern: Virtual Proxy.
struct OnFirstUse {
    open: Box<dyn Fn() -> Arc<dyn SeatStore> + Send + Sync>,
    store: OnceLock<Arc<dyn SeatStore>>,
    waker: std::sync::Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl OnFirstUse {
    fn store(&self) -> &dyn SeatStore {
        self.store
            .get_or_init(|| {
                let store = (self.open)();
                if let Some(waker) = self
                    .waker
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .clone()
                {
                    store.set_waker(waker);
                }
                store
            })
            .as_ref()
    }
}

impl SeatStore for OnFirstUse {
    fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        *self.waker.lock().unwrap_or_else(|error| error.into_inner()) = Some(waker.clone());
        if let Some(store) = self.store.get() {
            store.set_waker(waker);
        }
    }

    fn read_ready(&self) -> bool {
        self.store.get().is_some_and(|store| store.read_ready())
    }

    fn allow_prompt(&self) {
        self.store().allow_prompt();
    }

    fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError> {
        self.store().load()
    }

    fn backup(&self, date: &str, bytes: &[u8]) -> Result<(), SeatStoreError> {
        self.store().backup(date, bytes)
    }

    fn save(&self, bytes: &[u8]) -> Result<(), SeatStoreError> {
        self.store().save(bytes)
    }
}

/// Whether this process may open the platform credential store. Off by
/// default: the store asks for access per executable, and a test binary
/// changes with each build, so only the shipped executables turn it on.
static PLATFORM_STORE: AtomicBool = AtomicBool::new(false);

/// How often this process opened the platform credential store.
#[cfg(test)]
static NATIVE_OPENS: AtomicUsize = AtomicUsize::new(0);

/// Lets this process keep the seat in the platform credential store; the
/// shipped executables call it first in `main`.
pub fn use_platform_credential_store() {
    PLATFORM_STORE.store(true, Ordering::SeqCst);
}

/// The platform credential store when this process opted in and it answers,
/// else the private file.
///
/// shortcut: the choice is made per process, so a store that comes and goes
/// between sessions loses the seat; upgrade by migrating the file into the
/// store once it answers.
fn store(fallback: PathBuf, turn: Turn) -> Arc<dyn SeatStore> {
    if !PLATFORM_STORE.load(Ordering::SeqCst) {
        return Arc::new(FileStore(fallback));
    }
    #[cfg(test)]
    NATIVE_OPENS.fetch_add(1, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    if turn == Turn::Quiet {
        forbid_questions();
    }
    match native_store().and_then(|native| KeyringStore::new(native, ACCOUNT, turn).ok()) {
        Some(keyring) => Arc::new(keyring),
        None => Arc::new(FileStore(fallback)),
    }
}

/// The Keychain asks by itself at a read, so this process turns its questions off until it ends.
#[cfg(target_os = "macos")]
fn forbid_questions() {
    if let Ok(off) =
        security_framework::os::macos::keychain::SecKeychain::disable_user_interaction()
    {
        std::mem::forget(off);
    }
}

/// How long a read waits for the store, which may be showing its unlock prompt.
const UNLOCK_WAIT: Duration = Duration::from_secs(2);

type Waker = Arc<dyn Fn() + Send + Sync>;

struct PendingRead<T> {
    pending: std::sync::Mutex<Option<(std::sync::mpsc::Receiver<T>, String, u64)>>,
    generation: AtomicU64,
    ready: Arc<AtomicBool>,
    waiting: Arc<AtomicBool>,
    waker: Arc<std::sync::Mutex<Option<Waker>>>,
}

impl<T> Default for PendingRead<T> {
    fn default() -> Self {
        Self {
            pending: std::sync::Mutex::new(None),
            generation: AtomicU64::new(0),
            ready: Arc::new(AtomicBool::new(false)),
            waiting: Arc::new(AtomicBool::new(false)),
            waker: Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

impl<T: Send + 'static> PendingRead<T> {
    #[cfg(test)]
    fn get(&self, wait: Duration, call: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        self.get_for("test", wait, call)
    }

    fn get_for(
        &self,
        account: &str,
        wait: Duration,
        call: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((receiver, pending_account, generation)) = pending.as_ref() {
            match receiver.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Ok(value)
                    if pending_account == account
                        && *generation == self.generation.load(Ordering::SeqCst) =>
                {
                    *pending = None;
                    self.waiting.store(false, Ordering::SeqCst);
                    return Some(value);
                }
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => *pending = None,
            }
        }
        self.ready.store(false, Ordering::SeqCst);
        self.waiting.store(false, Ordering::SeqCst);
        let ready = Arc::clone(&self.ready);
        let waiting = Arc::clone(&self.waiting);
        let waker = Arc::clone(&self.waker);
        let generation = self.generation.load(Ordering::SeqCst);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = call();
            ready.store(true, Ordering::SeqCst);
            let _ = sender.send(result);
            if waiting.load(Ordering::SeqCst)
                && let Some(waker) = waker
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .as_ref()
            {
                waker();
            }
        });
        let answer = receiver.recv_timeout(wait);
        *pending = Some((receiver, account.to_owned(), generation));
        match answer {
            Ok(value) => {
                *pending = None;
                if generation == self.generation.load(Ordering::SeqCst) {
                    Some(value)
                } else {
                    self.waiting.store(true, Ordering::SeqCst);
                    self.ready.store(true, Ordering::SeqCst);
                    if let Some(waker) = self
                        .waker
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .as_ref()
                    {
                        waker();
                    }
                    None
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                *pending = None;
                None
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                self.waiting.store(true, Ordering::SeqCst);
                if self.ready.load(Ordering::SeqCst)
                    && let Some(waker) = self
                        .waker
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .as_ref()
                {
                    waker();
                }
                None
            }
        }
    }

    fn write<R>(&self, write: impl FnOnce() -> R) -> R {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let result = write();
        self.generation.fetch_add(1, Ordering::SeqCst);
        result
    }
}

/// Gives the entry of an account.
type Entries = dyn Fn(&str) -> keyring_core::Result<Entry> + Send + Sync;

/// The credential store of this system.
struct Native {
    entries: Box<Entries>,
    /// `None` where the store asks the user by itself.
    ask: Option<Box<Ask>>,
}

impl From<Arc<CredentialStore>> for Native {
    fn from(store: Arc<CredentialStore>) -> Self {
        Self {
            entries: Box::new(move |account| store.build(SERVICE, account, None)),
            ask: None,
        }
    }
}

#[cfg(target_os = "linux")]
fn native_store() -> Option<Native> {
    bus::Bus::open().map(secret_service::native)
}

#[cfg(target_os = "macos")]
fn native_store() -> Option<Native> {
    apple_native_keyring_store::keychain::Store::new()
        .ok()
        .map(|store| Native::from(store as Arc<CredentialStore>))
}

#[cfg(windows)]
fn native_store() -> Option<Native> {
    windows_native_keyring_store::store::Store::new()
        .ok()
        .map(|store| Native::from(store as Arc<CredentialStore>))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn native_store() -> Option<Native> {
    None
}

struct KeyringStore {
    entries: Box<Entries>,
    account: &'static str,
    entry: Arc<Entry>,
    prompts: Arc<Prompts>,
    read: PendingRead<keyring_core::Result<Vec<u8>>>,
}

impl KeyringStore {
    fn new(native: Native, account: &'static str, turn: Turn) -> keyring_core::Result<Self> {
        Ok(Self {
            entry: Arc::new((native.entries)(account)?),
            entries: native.entries,
            account,
            prompts: Arc::new(Prompts::new(native.ask, turn)),
            read: PendingRead::default(),
        })
    }

    fn read_entry(
        &self,
        account: &str,
        entry: Arc<Entry>,
    ) -> Option<keyring_core::Result<Vec<u8>>> {
        let (prompts, name) = (Arc::clone(&self.prompts), account.to_owned());
        let answer = self
            .read
            .get_for(account, UNLOCK_WAIT, move || prompts.read(&name, &entry));
        if answer.is_some() {
            self.prompts.taken();
        }
        answer
    }

    fn write(&self, account: &str, entry: &Entry, bytes: &[u8]) -> Result<(), SeatStoreError> {
        self.read
            .write(|| self.prompts.save(account, entry, bytes))
            .map_err(|error| keyring_error(&error))
    }
}

impl SeatStore for KeyringStore {
    fn set_waker(&self, waker: Waker) {
        *self
            .read
            .waker
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(waker.clone());
        if self.read.waiting.load(Ordering::SeqCst) && self.read.ready.load(Ordering::SeqCst) {
            waker();
        }
    }

    fn read_ready(&self) -> bool {
        self.read.waiting.load(Ordering::SeqCst) && self.read.ready.load(Ordering::SeqCst)
    }

    fn allow_prompt(&self) {
        // The answer of a prompt that is open counts for this action, so nobody is asked twice.
        // Any other read that started before the action is no answer to it.
        if !self.prompts.open() {
            self.read.write(|| self.prompts.allow());
        }
    }

    fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError> {
        match self.read_entry(self.account, Arc::clone(&self.entry)) {
            None => Err(SeatStoreError::Waiting),
            Some(Ok(bytes)) => Ok(Some(bytes)),
            Some(Err(keyring_core::Error::NoEntry)) => Ok(None),
            Some(Err(error)) => Err(keyring_error(&error)),
        }
    }

    fn backup(&self, date: &str, bytes: &[u8]) -> Result<(), SeatStoreError> {
        for index in 0_u32.. {
            let account = format!("{}-{date}-{index}", self.account);
            let entry = (self.entries)(&account).map_err(|error| keyring_error(&error))?;
            let entry = Arc::new(entry);
            match self.read_entry(&account, Arc::clone(&entry)) {
                Some(Ok(saved)) if saved == bytes => return Ok(()),
                Some(Ok(_)) => continue,
                Some(Err(keyring_core::Error::NoEntry)) => {
                    return self.write(&account, &entry, bytes);
                }
                Some(Err(error)) => return Err(keyring_error(&error)),
                None => return Err(SeatStoreError::Waiting),
            }
        }
        Err(SeatStoreError::Unavailable)
    }

    fn save(&self, bytes: &[u8]) -> Result<(), SeatStoreError> {
        self.write(self.account, &self.entry, bytes)
    }
}

/// A file replaced atomically; the temporary file `tempfile` creates is
/// readable by the user alone, and the rename keeps that.
struct FileStore(PathBuf);

impl SeatStore for FileStore {
    fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError> {
        match std::fs::read(&self.0) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(SeatStoreError::Unavailable),
        }
    }

    fn backup(&self, date: &str, bytes: &[u8]) -> Result<(), SeatStoreError> {
        let dir = self.0.parent().ok_or(SeatStoreError::Unavailable)?;
        for index in 0_u32.. {
            let path = dir.join(format!("seat-{date}-{index}.json"));
            if let Some(saved) = Self(path.clone()).load()? {
                if saved == bytes {
                    return Ok(());
                }
                continue;
            }
            let mut file =
                tempfile::NamedTempFile::new_in(dir).map_err(|_| SeatStoreError::Unavailable)?;
            file.write_all(bytes)
                .and_then(|()| file.as_file().sync_all())
                .map_err(|_| SeatStoreError::Unavailable)?;
            return file
                .persist_noclobber(path)
                .map(|_| ())
                .map_err(|_| SeatStoreError::Unavailable);
        }
        Err(SeatStoreError::Unavailable)
    }

    fn save(&self, bytes: &[u8]) -> Result<(), SeatStoreError> {
        let dir = self.0.parent().ok_or(SeatStoreError::Unavailable)?;
        std::fs::create_dir_all(dir).map_err(|_| SeatStoreError::Unavailable)?;
        let mut file =
            tempfile::NamedTempFile::new_in(dir).map_err(|_| SeatStoreError::Unavailable)?;
        file.write_all(bytes)
            .and_then(|()| file.as_file().sync_all())
            .map_err(|_| SeatStoreError::Unavailable)?;
        tessera_config::replace_file(file, &self.0).map_err(|_| SeatStoreError::Unavailable)
    }
}

/// The issuer over HTTPS, with the platform's certificate verifier. The caller blocks for up to
/// the timeout, so the daemon asks only from the thread of the seat follower.
struct HttpsIssuer {
    agent: ureq::Agent,
    base: String,
}

impl HttpsIssuer {
    fn new() -> Self {
        Self::with(ISSUER, None)
    }

    /// An issuer at `base`; `proxy` replaces the proxy taken from the environment.
    fn with(base: &str, proxy: Option<ureq::Proxy>) -> Self {
        // shortcut: ring has no post-quantum key exchange, upgrade to aws-lc-rs once every
        // packaged target builds its C sources.
        #[expect(
            deprecated,
            reason = "the ring provider lacks post-quantum key exchange only"
        )]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(crypto)
            .build();
        let builder = ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)))
            .tls_config(tls);
        let config = match proxy {
            Some(proxy) => builder.proxy(Some(proxy)).build(),
            None => builder.build(),
        };
        Self {
            agent: config.into(),
            base: base.to_owned(),
        }
    }
}

impl Issuer for HttpsIssuer {
    fn post(&self, route: &str, body: &Value) -> Result<Value, IssuerError> {
        let bytes = serde_json::to_vec(body).map_err(|_| IssuerError::Unreachable)?;
        let mut response = self
            .agent
            .post(format!("{}{route}", self.base))
            .header("content-type", "application/json")
            .send(&bytes[..])
            .map_err(|error| match error {
                ureq::Error::HostNotFound
                | ureq::Error::ConnectionFailed
                | ureq::Error::Tls(_)
                | ureq::Error::Rustls(_)
                | ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => {
                    IssuerError::Unreachable
                }
                _ => IssuerError::Uncertain,
            })?;
        let answer = response
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER_BYTES)
            .read_to_vec()
            .map_err(|_| IssuerError::Uncertain)?;
        serde_json::from_slice(&answer).map_err(|_| IssuerError::Uncertain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{FreeReason, ProStatus};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tessera_app::LicensePort;
    use tessera_backend_test_support::assert_eq;
    use tessera_ui::Platform;

    use crate::license::{LicenseSource, ProLicense, read_on};

    /// A store that is never written and counts how often it is opened.
    struct Empty;

    impl SeatStore for Empty {
        fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError> {
            Ok(None)
        }

        fn save(&self, _: &[u8]) -> Result<(), SeatStoreError> {
            Ok(())
        }
    }

    /// With no key installed, the status, the report and the daemon's renewal
    /// plan never open the credential store on any platform; the first seat
    /// operation opens it once.
    #[test]
    fn the_credential_store_is_opened_only_by_a_seat_operation() {
        let dir = tempfile::tempdir().unwrap();
        let opened = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&opened);
        let path = dir.path().join("license.key");
        let source = LicenseSource {
            seats: seats_opened_by(&path, move |_| {
                count.fetch_add(1, Ordering::SeqCst);
                Arc::new(Empty)
            }),
            path: Some(path),
            trusted: tessera_license::TRUSTED,
        };
        let seats = source.seats.clone().unwrap();

        for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
            let access = read_on(Some(platform), &source);
            assert_eq!(access.status(), &ProStatus::Free(FreeReason::Absent));
        }
        let license = ProLicense::new(source);
        license.plan();
        let access = license.access(Some(Platform::MacOs)).unwrap();
        license.report(&access);
        assert_eq!(opened.load(Ordering::SeqCst), 0);

        seats.refresh_due("lic");
        seats.refresh_due("lic");
        assert_eq!(opened.load(Ordering::SeqCst), 1);
    }

    /// A call that never answers is given up on; one that answers is waited for.
    #[test]
    fn a_store_that_does_not_answer_is_not_waited_for() {
        let (_held, never) = std::sync::mpsc::channel::<()>();
        assert_eq!(
            PendingRead::default().get(Duration::ZERO, move || never.recv().ok()),
            None
        );
        assert_eq!(
            PendingRead::default().get(Duration::from_secs(60), || 7),
            Some(7)
        );
    }

    #[test]
    fn an_unanswered_store_read_is_not_started_again() {
        let read = PendingRead::default();
        let (started, received) = std::sync::mpsc::channel();
        let (release, blocked) = std::sync::mpsc::channel();
        assert_eq!(
            read.get(Duration::ZERO, move || {
                started.send(()).unwrap();
                blocked.recv().unwrap();
                7
            }),
            None
        );
        received.recv_timeout(Duration::from_secs(5)).unwrap();
        for _ in 0..3 {
            assert_eq!(read.get(Duration::from_secs(5), || 8), None);
        }
        release.send(()).unwrap();
    }

    #[test]
    fn a_late_read_wakes_the_session() {
        let read = PendingRead::default();
        let (wake, woke) = std::sync::mpsc::channel();
        *read.waker.lock().unwrap() = Some(Arc::new(move || {
            let _ = wake.send(());
        }));
        let (release, blocked) = std::sync::mpsc::channel();
        assert_eq!(
            read.get(Duration::ZERO, move || {
                blocked.recv().unwrap();
                7
            }),
            None
        );
        release.send(()).unwrap();
        woke.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(read.waiting.load(Ordering::SeqCst));
        assert!(read.ready.load(Ordering::SeqCst));
    }

    #[test]
    fn a_completed_slow_read_returns_its_result_without_another_read() {
        let read = PendingRead::default();
        let (wake, woke) = std::sync::mpsc::channel();
        *read.waker.lock().unwrap() = Some(Arc::new(move || {
            let _ = wake.send(());
        }));
        let (release, blocked) = std::sync::mpsc::channel();
        assert_eq!(
            read.get(Duration::ZERO, move || {
                blocked.recv().unwrap();
                7
            }),
            None
        );
        release.send(()).unwrap();
        woke.recv_timeout(Duration::from_secs(5)).unwrap();
        let (_hold, never) = std::sync::mpsc::channel::<()>();
        assert_eq!(
            read.get(Duration::ZERO, move || {
                let _ = never.recv();
                8
            }),
            Some(7)
        );
    }

    #[test]
    fn a_late_read_is_not_reused_for_another_account() {
        let read = PendingRead::default();
        let (wake, woke) = std::sync::mpsc::channel();
        *read.waker.lock().unwrap() = Some(Arc::new(move || {
            let _ = wake.send(());
        }));
        let (release, blocked) = std::sync::mpsc::channel();
        assert_eq!(
            read.get_for("primary", Duration::ZERO, move || {
                blocked.recv().unwrap();
                7
            }),
            None
        );
        release.send(()).unwrap();
        woke.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            read.get_for("backup", Duration::from_secs(5), || 8),
            Some(8)
        );
    }

    #[test]
    fn a_late_read_never_replaces_an_updated_record() {
        let read = PendingRead::default();
        let data = Arc::new(std::sync::Mutex::new(vec![1]));
        let old_data = Arc::clone(&data);
        let (started, received) = std::sync::mpsc::channel();
        let (release, blocked) = std::sync::mpsc::channel();
        assert_eq!(
            read.get(Duration::ZERO, move || {
                let old = old_data.lock().unwrap().clone();
                started.send(()).unwrap();
                blocked.recv().unwrap();
                old
            }),
            None
        );
        received.recv_timeout(Duration::from_secs(5)).unwrap();
        read.write(|| *data.lock().unwrap() = vec![2]);
        release.send(()).unwrap();
        let limit = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let current = Arc::clone(&data);
            if let Some(value) = read.get(Duration::from_secs(1), move || {
                current.lock().unwrap().clone()
            }) {
                assert_eq!(value, vec![2]);
                break;
            }
            assert!(std::time::Instant::now() < limit, "read never completed");
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_waiting_credential_prompt_is_not_reported_as_a_locked_store() {
        let provider: Arc<CredentialStore> = keyring_core::mock::Store::new().unwrap();
        let entry = provider.build(SERVICE, ACCOUNT, None).unwrap();
        let credential = entry
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .unwrap();
        let locked = credential.inner.lock().unwrap();
        let store = KeyringStore::new(provider.into(), ACCOUNT, Turn::Start).unwrap();
        let result = store.load();
        drop(locked);
        assert_eq!(result, Err(SeatStoreError::Waiting));
    }
    #[test]
    fn a_native_access_failure_does_not_claim_the_store_is_locked() {
        let error = keyring_core::Error::NoStorageAccess(Box::new(std::io::Error::other("access")));
        assert_eq!(keyring_error(&error), SeatStoreError::Denied);
        let error = keyring_core::Error::PlatformFailure(Box::new(std::io::Error::other("access")));
        assert_eq!(keyring_error(&error), SeatStoreError::Denied);
    }

    #[test]
    fn concurrent_backup_attempts_share_the_unanswered_read() {
        let provider: Arc<CredentialStore> = keyring_core::mock::Store::new().unwrap();
        let backup = provider.build(SERVICE, "seat-2026-12-24-0", None).unwrap();
        let credential = backup
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .unwrap();
        let locked = credential.inner.lock().unwrap();
        let keyring = KeyringStore::new(provider.into(), ACCOUNT, Turn::Start).unwrap();
        assert_eq!(
            keyring.backup("2026-12-24", b"original"),
            Err(SeatStoreError::Waiting)
        );
        std::thread::scope(|scope| {
            let first = scope.spawn(|| keyring.backup("2026-12-24", b"original"));
            let second = scope.spawn(|| keyring.backup("2026-12-24", b"original"));
            assert_eq!(first.join().unwrap(), Err(SeatStoreError::Waiting));
            assert_eq!(second.join().unwrap(), Err(SeatStoreError::Waiting));
        });
        assert!(keyring.read.pending.lock().unwrap().is_some());
        drop(locked);
        let limit = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            match keyring.backup("2026-12-24", b"original") {
                Ok(()) => break,
                Err(SeatStoreError::Waiting) => {
                    assert!(std::time::Instant::now() < limit, "backup never completed");
                    std::thread::yield_now();
                }
                Err(error) => panic!("backup failed: {error}"),
            }
        }
        assert_eq!(backup.get_secret().unwrap(), b"original");
    }

    /// A process that did not opt in, as every test binary, keeps the seat in
    /// the private file and never opens the platform store, so no prompt shows.
    #[test]
    fn the_platform_store_is_opened_only_after_the_opt_in() {
        let dir = tempfile::tempdir().unwrap();
        let fallback = dir.path().join("seat.json");

        let seat = store(fallback.clone(), Turn::Start);
        seat.save(b"state").unwrap();

        assert_eq!(std::fs::read(&fallback).unwrap(), b"state");
        assert_eq!(seat.load().unwrap(), Some(b"state".to_vec()));
        assert_eq!(NATIVE_OPENS.load(Ordering::SeqCst), 0);
    }

    /// The session's credential store keeps the seat state, with its secret and
    /// lease, gives it back and forgets it when the entry is deleted.
    #[test]
    #[ignore = "live: writes to the session's credential store; run with --ignored in a desktop session"]
    fn the_session_store_keeps_the_seat_state() {
        let native = native_store().expect("the session has a credential store");
        let live = KeyringStore::new(native, "seat-live-check", Turn::Start).unwrap();

        let state = br#"{"installation":"i","seats":[{"license":"l","generation":1,"secret":"s","lease":"tessera-lease.p.s","issued":1,"expires":2}],"floor":1}"#;

        // A record that an earlier run left is written over only after a read.
        let _ = live.load();
        live.save(state).unwrap();
        let loaded = live.load();
        let _ = live.entry.delete_credential();

        assert_eq!(loaded, Ok(Some(state.to_vec())));
        assert_eq!(live.load(), Ok(None));
    }
}

#[cfg(test)]
mod live;

#[cfg(test)]
mod locked;

#[cfg(test)]
mod backup {
    use super::*;
    use tessera_backend_test_support::assert_eq;

    #[test]
    fn a_dated_copy_keeps_the_original_bytes_private() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore(dir.path().join("seat.json"));
        store.save(b"original").unwrap();
        store.backup("2026-12-24", b"original").unwrap();
        store.save(b"next").unwrap();
        let copy = dir.path().join("seat-2026-12-24-0.json");
        assert_eq!(std::fs::read(&copy).unwrap(), b"original");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(copy.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
    }
}
