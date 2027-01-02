// SPDX-License-Identifier: Elastic-2.0
//! Live check of the seat life against the staging issuer.

use super::*;

/// The seat life against the staging issuer, with the real `HttpsIssuer` and
/// the staging lease key `ls1`: activation, a copied cache, a dead network,
/// a long pause (the clock jumps forward), grace past expiry and a clock rollback.
///
/// `TESSERA_STAGING_ISSUER` is the staging base URL ending in `/v1/seats/`,
/// `TESSERA_STAGING_PUBLIC_FILE` the raw 32-byte `s1` public key,
/// `TESSERA_STAGING_LEASE_PUBLIC_FILE` the raw 32-byte `ls1` public key and
/// `TESSERA_STAGING_KEY_FILE` a licence key minted under `s1`.
#[test]
#[ignore = "live: calls the staging issuer; needs the TESSERA_STAGING_* variables named in its doc"]
fn the_seat_lives_against_the_staging_issuer() {
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::seat::UnixClock;

    struct Shifted(Arc<AtomicU64>);
    impl UnixClock for Shifted {
        fn now(&self) -> u64 {
            SystemUnixClock.now() + self.0.load(Ordering::SeqCst)
        }
    }
    const DAY: u64 = 86_400;

    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is unset"));
    let raw = |name: &str| -> [u8; 32] {
        std::fs::read(env(name))
            .unwrap()
            .try_into()
            .expect("32 raw bytes")
    };
    let base = env("TESSERA_STAGING_ISSUER");
    let key = std::fs::read_to_string(env("TESSERA_STAGING_KEY_FILE")).unwrap();
    let license = tessera_license::verify(
        &key,
        &[tessera_license::TrustedKey {
            kid: "s1",
            public: raw("TESSERA_STAGING_PUBLIC_FILE"),
            ids: tessera_license::IdPolicy::Any,
        }],
    )
    .unwrap()
    .id()
    .to_owned();
    let lease_keys: &'static [tessera_license::TrustedLeaseKey] =
        Box::leak(Box::new([tessera_license::TrustedLeaseKey {
            kid: "ls1",
            public: raw("TESSERA_STAGING_LEASE_PUBLIC_FILE"),
        }]));

    let shift = Arc::new(AtomicU64::new(0));
    let live: Arc<dyn Issuer> = Arc::new(HttpsIssuer::with(&base, None));
    let dead: Arc<dyn Issuer> = Arc::new(HttpsIssuer::with(
        &base,
        Some(ureq::Proxy::new("http://127.0.0.1:9").unwrap()),
    ));
    let dir = tempfile::tempdir().unwrap();
    let seats = |file: &str, issuer: &Arc<dyn Issuer>| Seats {
        store: Arc::new(FileStore(dir.path().join(file))),
        issuer: Arc::clone(issuer),
        clock: Arc::new(Shifted(Arc::clone(&shift))),
        lock: None,
        lease_keys,
        stop: Arc::default(),
    };
    let say = |line: &str| {
        let _ = writeln!(std::io::stderr(), "LIVE: {line}");
    };

    // Activation: a 30-day lease signed by ls1.
    let first = seats("a.json", &live);
    first.activate(&key, &license, || Ok(())).unwrap();
    let end = first.lease(&license).unwrap().unwrap();
    let left = end - SystemUnixClock.now();
    assert!((29 * DAY..=31 * DAY).contains(&left), "{left}");
    say("activated, 30-day lease verified against ls1");

    // A dead network: the refresh fails, the cached lease keeps working, then recovery.
    let offline = seats("a.json", &dead);
    let error = offline.refresh(&license).unwrap_err();
    assert!(offline.lease(&license).is_ok());
    say(&format!(
        "network lost: refresh failed ({error:?}), cached lease valid"
    ));
    first.refresh(&license).unwrap();
    say("network back: refresh ok");

    // A long pause: eight days on, the lease is valid and a renewal is due.
    shift.store(8 * DAY, Ordering::SeqCst);
    assert!(first.refresh_due(&license).unwrap() <= SystemUnixClock.now() + 8 * DAY);
    assert!(first.lease(&license).is_ok());
    first.advance_floor().unwrap();
    let before = first.lease(&license).unwrap().unwrap();
    first.refresh(&license).unwrap();
    assert!(first.lease(&license).unwrap().unwrap() >= before);
    say("resume after 8 days: lease valid, renewal done");

    // The clock set back after the floor moved is a rollback.
    shift.store(0, Ordering::SeqCst);
    assert!(first.lease(&license).is_err());
    say("clock rolled back: lease refused");

    // A pause past the lease end with no network: no renewal was refused, so Pro stays on.
    shift.store(40 * DAY, Ordering::SeqCst);
    assert!(offline.refresh(&license).is_err());
    assert_eq!(first.lease(&license), Ok(None));
    say("resume after 40 days, offline: lease ended, Pro kept in grace");

    // Back at day eight the seat is healthy again for the clone check.
    shift.store(8 * DAY, Ordering::SeqCst);
    assert!(first.lease(&license).is_ok());

    // A cached copy of the seat file: the first refresh wins and the copy is a
    // clone. The issuer then quarantines the seat, so the holder is refused too.
    std::fs::copy(dir.path().join("a.json"), dir.path().join("b.json")).unwrap();
    first.refresh(&license).unwrap();
    let copy = seats("b.json", &live);
    assert!(copy.refresh(&license).is_err());
    assert!(copy.lease(&license).is_err());
    assert!(first.lease(&license).is_ok());
    assert!(first.refresh(&license).is_err());
    say("copied seat file refused as cloned, seat quarantined for the holder too");

    // Release what can be released; the quarantine may refuse it.
    let released = first.deactivate(&license);
    say(&format!("seat release after quarantine: {released:?}"));
}
