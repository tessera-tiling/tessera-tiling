// SPDX-License-Identifier: Elastic-2.0
//! The credential store refuses every read from some moment of the session on, as a Secret Service
//! that restarted does with the session it no longer knows.

use serde_json::json;
use tessera_app_test_support::assert_eq;
use tessera_pro::LicenseSource;
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::seat::SeatStoreError;

use crate::seat_fakes::{IAT, LICENSE, LIFETIME, TEST_TRUST, VALID, rig};
use crate::wiring_license::{granted, session};

#[test]
fn a_store_that_restarts_under_the_session_costs_no_seat() {
    tessera_pro::i18n::register();
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("license.key");
    std::fs::write(&key, VALID).unwrap();
    let rig = rig().activated();
    let start = || {
        let source = LicenseSource {
            path: Some(key.clone()),
            trusted: &TEST_TRUST,
            seats: Some(rig.seats.clone()),
        };
        session(dir.path(), source)
    };
    let mut app = start();
    let stored = rig.store.bytes.lock().unwrap().clone();

    *rig.store.failure.lock().unwrap() = Some(SeatStoreError::Denied);
    app.reload_license();

    let report = app.license_report().unwrap();
    assert_eq!(report["status"], json!("licensed"));
    assert_eq!(report["reason"], json!("error-seat-store-denied"));
    for refused in [
        rig.seats.advance_floor(),
        rig.seats.refresh(LICENSE),
        rig.seats.activate("key", LICENSE, || Ok(())),
        rig.seats.deactivate(LICENSE),
    ] {
        assert_eq!(
            refused.unwrap_err().message_id(),
            pro_ids::ERROR_SEAT_STORE_DENIED
        );
    }
    assert_eq!(*rig.store.bytes.lock().unwrap(), stored);
    assert_eq!(std::fs::read_to_string(&key).unwrap(), VALID);
    assert_eq!(rig.issuer.routes(), ["activate"]);

    drop(app);
    *rig.store.failure.lock().unwrap() = None;
    assert_eq!(granted(&start()).valid_until(), Some(IAT + LIFETIME));
}
