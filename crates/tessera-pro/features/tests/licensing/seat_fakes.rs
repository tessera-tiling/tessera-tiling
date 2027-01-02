// SPDX-License-Identifier: Elastic-2.0
//! Hand-written seat fakes: a store, a clock and a scripted issuer that
//! grants leases signed with the published test lease key, for a licence of the test key.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use tessera_i18n::Message;
use tessera_license::{IdPolicy, TrustedKey, TrustedLeaseKey, secret_commitment};
use tessera_pro::seat::{Issuer, IssuerError, SeatStore, SeatStoreError, Seats, UnixClock};

/// The issue time of the test licence; the clock starts here.
pub(crate) const IAT: u64 = 1_799_000_000;
const DAY: u64 = 86_400;
/// How long a granted lease lasts (30 days).
pub(crate) const LIFETIME: u64 = 30 * DAY;
pub(crate) const LICENSE: &str = "lic-test";

/// The published test key (seed `[7; 32]`, kid `test1`); never in a production trust list.
pub(crate) static TEST_TRUST: [TrustedKey; 1] = [TrustedKey {
    kid: "test1",
    public: [
        234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118, 174,
        190, 190, 123, 146, 66, 30, 234, 105, 20, 70, 210, 44,
    ],
    ids: IdPolicy::Any,
}];

/// A licence signed with the test key for the holder "Vector Name".
pub(crate) const VALID: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLXRlc3QiLCJuYW1lIjoiVmVjdG9yIE5hbWUiLCJpYXQiOjE3OTkwMDAwMDAsImVudCI6WyJwcm8iXSwic3JjIjoic3RyaXBlIn0.xB9XMvWXKDbGPXLM0FJIX4pyxAo6FRFetDa9Q7f0cBFno4Kng02SCmr-yH-W3OapktPBtHPaXoRc5OcK197wCA";

/// The published test lease key (seed `[7; 32]`, kid `test1`).
static LEASE_KEYS: LazyLock<[TrustedLeaseKey; 1]> = LazyLock::new(|| {
    [TrustedLeaseKey {
        kid: "test1",
        public: SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes(),
    }]
});

fn mint(installation: &str, generation: u64, secret: &str, iat: u64) -> String {
    let payload = B64.encode(format!(
        r#"{{"v":1,"kid":"test1","lic":"{LICENSE}","ins":"{installation}","gen":{generation},"com":"{}","iat":{iat},"exp":{}}}"#,
        secret_commitment(secret),
        iat + LIFETIME,
    ));
    let signature =
        SigningKey::from_bytes(&[7; 32]).sign(format!("tessera-lease-v1:{payload}").as_bytes());
    format!(
        "tessera-lease.{payload}.{}",
        B64.encode(signature.to_bytes())
    )
}

#[derive(Default)]
pub(crate) struct FakeStore {
    pub(crate) reads: AtomicU64,
    pub(crate) fail_backup: std::sync::atomic::AtomicBool,
    pub(crate) copies: Mutex<Vec<(String, Vec<u8>)>>,
    pub(crate) bytes: Mutex<Option<Vec<u8>>>,
    pub(crate) failure: Mutex<Option<SeatStoreError>>,
    /// How many reads the store leaves without an answer, as while its unlock prompt is open.
    pub(crate) waiting: AtomicU64,
    /// Whether the store is locked again after each read and each save.
    pub(crate) locks_again: std::sync::atomic::AtomicBool,
    /// Whether the user acted, so the next use may ask to unlock.
    allowed: std::sync::atomic::AtomicBool,
}

impl FakeStore {
    /// Opens the store for one use.
    fn open(&self) -> Result<(), SeatStoreError> {
        let allowed = self.allowed.swap(false, Ordering::SeqCst);
        if self.locks_again.load(Ordering::SeqCst) && !allowed {
            return Err(SeatStoreError::Locked);
        }
        match *self.failure.lock().unwrap() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl SeatStore for FakeStore {
    fn read_ready(&self) -> bool {
        self.failure.lock().unwrap().is_none()
    }

    fn allow_prompt(&self) {
        self.allowed.store(true, Ordering::SeqCst);
    }

    fn load(&self) -> Result<Option<Vec<u8>>, SeatStoreError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let left = |left: u64| left.checked_sub(1);
        if self
            .waiting
            .try_update(Ordering::SeqCst, Ordering::SeqCst, left)
            .is_ok()
        {
            return Err(SeatStoreError::Waiting);
        }
        self.open()?;
        Ok(self.bytes.lock().unwrap().clone())
    }

    fn backup(&self, date: &str, bytes: &[u8]) -> Result<(), SeatStoreError> {
        if self.fail_backup.load(Ordering::Relaxed) {
            return Err(SeatStoreError::Unavailable);
        }
        self.copies
            .lock()
            .unwrap()
            .push((date.to_owned(), bytes.to_vec()));
        Ok(())
    }

    fn save(&self, bytes: &[u8]) -> Result<(), SeatStoreError> {
        self.open()?;
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
}

pub(crate) struct FakeClock(pub(crate) AtomicU64);

impl FakeClock {
    pub(crate) fn set(&self, now: u64) {
        self.0.store(now, Ordering::SeqCst);
    }
}

impl UnixClock for FakeClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// What the fake issuer does with the next request.
pub(crate) enum Script {
    /// Grants a seat: a fresh secret and a lease from the clock's time.
    Grant,
    /// Grants a seat with a lease from this time, while the system clock says another.
    GrantAt(u64),
    /// Answers as the inner step does, once the test sends the signal.
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "the session tests run on Unix only")
    )]
    Late(Receiver<()>, Box<Script>),
    /// Grants a seat, keeps it under the receipt and loses the answer.
    LoseAnswer,
    /// Answers this outcome.
    Answer(Value),
    /// Gives no answer.
    Fail(IssuerError),
    /// Answers the next receipt request with this outcome instead of the stored answer.
    Receipt(Value),
}

/// An issuer that follows a script and records each request.
pub(crate) struct FakeIssuer {
    clock: Arc<FakeClock>,
    script: Mutex<VecDeque<Script>>,
    receipts: Mutex<HashMap<String, Value>>,
    generation: AtomicU64,
    calls: Mutex<Vec<(String, Value)>>,
}

impl FakeIssuer {
    pub(crate) fn then(&self, step: Script) {
        self.script.lock().unwrap().push_back(step);
    }

    pub(crate) fn routes(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|(route, _)| route.clone())
            .collect()
    }

    pub(crate) fn last(&self) -> Value {
        self.calls.lock().unwrap().last().unwrap().1.clone()
    }

    fn grant(&self, body: &Value, now: u64) -> Value {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let secret = format!("secret-{generation}");
        let installation = body["installation"].as_str().unwrap();
        json!({
            "outcome": "ok",
            "license": LICENSE,
            "now": now,
            "lease": mint(installation, generation, &secret, now),
            "secret": secret,
            "generation": generation,
            "expires": now + LIFETIME,
        })
    }
}

impl Issuer for FakeIssuer {
    fn post(&self, route: &str, body: &Value) -> Result<Value, IssuerError> {
        self.calls
            .lock()
            .unwrap()
            .push((route.to_owned(), body.clone()));
        if route == "receipt" {
            let mut script = self.script.lock().unwrap();
            if let Some(Script::Receipt(_)) = script.front()
                && let Some(Script::Receipt(answer)) = script.pop_front()
            {
                return Ok(answer);
            }
            drop(script);
            let stored = self
                .receipts
                .lock()
                .unwrap()
                .get(body["receipt"].as_str().unwrap())
                .cloned();
            return Ok(stored.unwrap_or_else(|| json!({ "outcome": "receipt_unavailable" })));
        }
        let mut step = self
            .script
            .lock()
            .unwrap()
            .pop_front()
            .expect("a scripted answer");
        if let Script::Late(signal, late) = step {
            // Bounded, so a session that waits for the answer fails its test instead of hanging.
            let _ = signal.recv_timeout(Duration::from_secs(5));
            step = *late;
        }
        match step {
            Script::Grant => Ok(self.grant(body, self.clock.now())),
            Script::GrantAt(now) => Ok(self.grant(body, now)),
            Script::LoseAnswer => {
                let answer = self.grant(body, self.clock.now());
                let receipt = body["receipt"].as_str().unwrap().to_owned();
                self.receipts.lock().unwrap().insert(receipt, answer);
                Err(IssuerError::Uncertain)
            }
            Script::Answer(answer) => Ok(answer),
            Script::Fail(error) => Err(error),
            Script::Late(..) => panic!("a late answer inside a late answer"),
            Script::Receipt(_) => panic!("a receipt answer scripted for {route}"),
        }
    }
}

pub(crate) struct Rig {
    pub(crate) seats: Seats,
    pub(crate) store: Arc<FakeStore>,
    pub(crate) issuer: Arc<FakeIssuer>,
    pub(crate) clock: Arc<FakeClock>,
}

/// Seats with nothing stored, at [`IAT`].
pub(crate) fn rig() -> Rig {
    let clock = Arc::new(FakeClock(AtomicU64::new(IAT)));
    let store = Arc::new(FakeStore::default());
    let issuer = Arc::new(FakeIssuer {
        clock: clock.clone(),
        script: Mutex::default(),
        receipts: Mutex::default(),
        generation: AtomicU64::new(0),
        calls: Mutex::default(),
    });
    Rig {
        seats: Seats {
            store: store.clone(),
            issuer: issuer.clone(),
            clock: clock.clone(),
            lock: None,
            lease_keys: &*LEASE_KEYS,
            stop: Arc::default(),
        },
        store,
        issuer,
        clock,
    }
}

/// Seats that hold a lease for the test licence, issued at [`IAT`].
pub(crate) fn seated() -> Seats {
    rig().activated().seats
}

/// Seats whose issuer grants one activation and nothing else.
pub(crate) fn granting() -> Seats {
    let rig = rig();
    rig.issuer.then(Script::Grant);
    rig.seats
}

impl Rig {
    /// This rig once it holds a seat for the test licence.
    pub(crate) fn activated(self) -> Self {
        self.issuer.then(Script::Grant);
        self.seats.activate("key", LICENSE, || Ok(())).unwrap();
        self
    }

    pub(crate) fn lease(&self) -> Result<Option<u64>, Message> {
        self.seats.lease(LICENSE)
    }
}
