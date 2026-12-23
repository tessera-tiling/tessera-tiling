// SPDX-License-Identifier: Elastic-2.0
//! A v2 key written by a lease-less build, now running the lease-enforcing
//! app: the key still verifies, but Pro waits for online activation, and
//! capacity, revocation, cloning and local removal follow the seat rules.

use serde_json::json;
use tessera_app_test_support::assert_eq;
use tessera_license::verify;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::i18n::ids;
use tessera_pro::license_file::{LicenseFile, read_license_file};
use tessera_pro::{activate, remove, resolve};
use tessera_ui::Platform;

use crate::seat_fakes::{IAT, LICENSE, LIFETIME, Script, rig};
use crate::wiring_license::{TEST_TRUST, VALID};

fn free(id: &str) -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Free(FreeReason::Refused(id.to_owned())))
}

fn licensed() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Licensed {
        holder: Some("Vector Name".into()),
    })
    .with_valid_until(IAT + LIFETIME)
}

fn read(path: &std::path::Path) -> LicenseFile {
    read_license_file(path)
}

#[test]
fn an_upgraded_key_verifies_but_waits_for_activation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig();
    assert!(verify(VALID, &TEST_TRUST).is_ok());
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        free(ids::ERROR_LEASE_PENDING.as_str())
    );
    // Status is fully offline: nothing is sent before activation.
    assert_eq!(rig.issuer.routes(), Vec::<String>::new());
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
}

#[test]
fn activating_an_upgraded_key_grants_pro_without_touching_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig();
    rig.issuer.then(Script::Grant);
    // Empty text activates the key already on disk.
    activate(&path, "", &TEST_TRUST, Some(&rig.seats)).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate"]);
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        licensed()
    );
    // The second status check sends nothing: the lease verifies offline.
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        licensed()
    );
    assert_eq!(rig.issuer.routes(), ["activate"]);
}

#[test]
fn a_key_over_seat_capacity_keeps_its_file_but_not_pro() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "seat_limit_reached" })));
    let error = activate(&path, "", &TEST_TRUST, Some(&rig.seats)).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_SEAT_LIMIT_REACHED);
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        free(ids::ERROR_LEASE_PENDING.as_str())
    );
}

#[test]
fn a_revoked_licence_ends_pro_at_once() {
    tessera_pro::i18n::register();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig().activated();
    assert_eq!(rig.seats.lease(LICENSE), Ok(Some(IAT + LIFETIME)));
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "licence_inactive" })));
    let error = rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_SEAT_LICENSE_INACTIVE);
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        free(ids::ERROR_SEAT_LICENSE_INACTIVE.as_str())
    );
}

#[test]
fn a_copied_seat_is_suspended_at_renewal() {
    tessera_pro::i18n::register();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig().activated();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "cloned" })));
    let error = rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_SEAT_CLONED);
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        free(ids::ERROR_SEAT_CLONED.as_str())
    );
}

#[test]
fn removal_after_upgrade_forgets_the_key_but_keeps_the_server_seat() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig().activated();
    remove(&path, &TEST_TRUST).unwrap();
    assert_eq!(read(&path), LicenseFile::Absent);
    // Local removal needs no network: the issuer still holds the seat.
    assert_eq!(rig.issuer.routes(), ["activate"]);
    assert_eq!(rig.seats.lease(LICENSE), Ok(Some(IAT + LIFETIME)));
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            LicenseFile::Absent,
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
    );
}

#[test]
fn a_tampered_key_is_refused_before_any_network() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig();
    // Same payload, first signature byte flipped: the kid still resolves,
    // and the length (hence the base64 padding) is unchanged.
    let mut parts = VALID.split('.');
    let tampered = format!(
        "{}.{}.y{}",
        parts.next().unwrap(),
        parts.next().unwrap(),
        &parts.next().unwrap()[1..]
    );
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            LicenseFile::Text(tampered.clone()),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        free(ids::ERROR_LICENSE_BAD_SIGNATURE.as_str())
    );
    let error = activate(&path, &tampered, &TEST_TRUST, Some(&rig.seats)).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_LICENSE_BAD_SIGNATURE);
    assert_eq!(rig.issuer.routes(), Vec::<String>::new());
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
}
