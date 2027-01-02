// SPDX-License-Identifier: Elastic-2.0
//! The seat: activation, renewal and release against a fake issuer, and the
//! lease that lets a verified key grant Pro.

use std::sync::atomic::Ordering;

use rstest::rstest;
use serde_json::{Value, json};
use tessera_app_test_support::assert_eq;
use tessera_i18n::{Message, ids};
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::seat::{IssuerError, REFRESH_AFTER, SeatStoreError};

use crate::seat_fakes::{IAT, LICENSE, LIFETIME, Rig, Script, rig};

const DAY: u64 = 86_400;

#[test]
fn without_a_seat_the_key_waits_for_activation() {
    assert_eq!(rig().lease(), Err(pro_ids::ERROR_LEASE_PENDING));
}

#[test]
fn activation_sends_the_key_and_keeps_a_lease_that_verifies() {
    let rig = rig().activated();
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
    let body = rig.issuer.last();
    assert_eq!(body["key"], "key");
    assert_eq!(body["kids"], json!(["test1"]));
    assert_eq!(body["installation"].as_str().unwrap().len(), 32);
    assert_eq!(body["receipt"].as_str().unwrap().len(), 32);
}

#[test]
fn a_held_seat_is_kept_without_asking_the_issuer_again() {
    let rig = rig().activated();
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate"]);
}

/// The store shows its unlock prompt first, so the first reads get no answer.
#[test]
fn one_activation_waits_for_the_unlock_prompt() {
    let rig = rig();
    rig.store.waiting.store(2, Ordering::SeqCst);
    rig.issuer.then(Script::Grant);
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[test]
fn a_dismissed_unlock_prompt_ends_the_activation_before_the_issuer() {
    let rig = rig();
    rig.store.waiting.store(2, Ordering::SeqCst);
    *rig.store.failure.lock().unwrap() = Some(SeatStoreError::Locked);
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_STORE_LOCKED);
    assert_eq!(rig.issuer.routes(), [""; 0]);
}

#[test]
fn one_release_waits_for_the_unlock_prompt() {
    let rig = rig().activated();
    rig.store.waiting.store(2, Ordering::SeqCst);
    rig.issuer.then(Script::Answer(json!({ "outcome": "ok" })));
    rig.seats.deactivate(LICENSE).unwrap();
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_PENDING));
}

/// KeePassXC locks the record again after each use that the user allowed for one time.
#[test]
fn only_an_action_unlocks_the_store_for_its_saves() {
    let rig = rig();
    rig.store.locks_again.store(true, Ordering::SeqCst);
    let rig = rig.activated();

    let error = rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_STORE_LOCKED);
    assert_eq!(rig.issuer.routes(), ["activate"]);

    rig.issuer.then(Script::Answer(json!({ "outcome": "ok" })));
    rig.seats.deactivate(LICENSE).unwrap();
    rig.store.locks_again.store(false, Ordering::SeqCst);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_PENDING));
}

#[test]
fn a_failed_key_write_reports_its_error_and_keeps_the_seat() {
    let rig = rig();
    rig.issuer.then(Script::Grant);
    let error = rig
        .seats
        .activate("key", LICENSE, || {
            Err(tessera_app::AppError::new(
                pro_ids::ERROR_LICENSE_FILE_WRITE,
            ))
        })
        .unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_LICENSE_FILE_WRITE);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[rstest]
#[case::limit(
    json!({ "outcome": "seat_limit_reached", "retry_at": IAT + 3_600 }),
    "error-seat-limit-reached: time=2027-01-03 19:13 UTC"
)]
#[case::old_issuer_churn_limit(
    json!({ "outcome": "churn_limit" }),
    "error-seat-issuer-unavailable"
)]
#[case::invalid_key(json!({ "outcome": "invalid_key" }), "error-seat-invalid-key")]
#[case::exists(json!({ "outcome": "seat_exists" }), "error-seat-exists")]
#[case::update(json!({ "outcome": "update_required" }), "error-seat-update-required")]
#[case::unknown(json!({ "outcome": "unavailable" }), "error-seat-issuer-unavailable")]
fn a_refused_activation_names_why_and_when_to_retry(#[case] answer: Value, #[case] text: &str) {
    let rig = rig();
    rig.issuer.then(Script::Answer(answer));
    let mut stored = false;
    let error = rig
        .seats
        .activate("key", LICENSE, || {
            stored = true;
            Ok(())
        })
        .unwrap_err();
    assert_eq!(error.to_string(), text);
    assert!(!stored, "a refused activation writes no key");
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_PENDING));
}

#[test]
fn an_unreachable_issuer_is_reported_and_retried_from_scratch() {
    let rig = rig();
    rig.issuer.then(Script::Fail(IssuerError::Unreachable));
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_ISSUER_UNREACHABLE);
    rig.issuer.then(Script::Grant);
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate", "activate"]);
}

#[test]
fn a_lost_answer_is_recovered_by_its_receipt() {
    let rig = rig();
    rig.issuer.then(Script::LoseAnswer);
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_ISSUER_UNCERTAIN);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_PENDING));
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate", "receipt"]);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[test]
fn a_lost_refresh_answer_is_recovered_before_the_old_secret_is_sent_again() {
    let rig = rig().activated();
    rig.clock.set(IAT + REFRESH_AFTER);
    rig.issuer.then(Script::LoseAnswer);
    rig.seats.refresh(LICENSE).unwrap_err();
    rig.issuer.then(Script::Grant);
    rig.seats.refresh(LICENSE).unwrap();
    assert_eq!(
        rig.issuer.routes(),
        ["activate", "refresh", "receipt", "refresh"]
    );
    assert_eq!(rig.issuer.last()["secret"], "secret-2");
}

#[rstest]
#[case::rate_limited("rate_limited", pro_ids::ERROR_SEAT_RATE_LIMITED)]
#[case::unavailable("unavailable", pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE)]
fn a_transient_receipt_answer_keeps_a_lost_activation(#[case] outcome: &str, #[case] id: Message) {
    let rig = rig();
    rig.issuer.then(Script::LoseAnswer);
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    rig.issuer
        .then(Script::Receipt(json!({ "outcome": outcome })));
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), id);
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate", "receipt", "receipt"]);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[rstest]
#[case::rate_limited("rate_limited", pro_ids::ERROR_SEAT_RATE_LIMITED)]
#[case::unavailable("unavailable", pro_ids::ERROR_SEAT_ISSUER_UNAVAILABLE)]
fn a_transient_receipt_answer_never_sends_the_retired_secret(
    #[case] outcome: &str,
    #[case] id: Message,
) {
    let rig = rig().activated();
    rig.clock.set(IAT + REFRESH_AFTER);
    rig.issuer.then(Script::LoseAnswer);
    rig.seats.refresh(LICENSE).unwrap_err();
    rig.issuer
        .then(Script::Receipt(json!({ "outcome": outcome })));
    let error = rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(error.message_id(), id);
    rig.issuer.then(Script::Grant);
    rig.seats.refresh(LICENSE).unwrap();
    assert_eq!(
        rig.issuer.routes(),
        ["activate", "refresh", "receipt", "receipt", "refresh"]
    );
    assert_eq!(rig.issuer.last()["secret"], "secret-2");
}

#[test]
fn a_refresh_rotates_the_secret_and_extends_the_lease() {
    let rig = rig().activated();
    assert_eq!(rig.seats.refresh_due(LICENSE), Some(IAT + REFRESH_AFTER));
    rig.clock.set(IAT + REFRESH_AFTER);
    rig.issuer.then(Script::Grant);
    rig.seats.refresh(LICENSE).unwrap();
    assert_eq!(rig.issuer.last()["secret"], "secret-1");
    assert_eq!(rig.lease(), Ok(Some(IAT + REFRESH_AFTER + LIFETIME)));
    assert_eq!(
        rig.seats.refresh_due(LICENSE),
        Some(IAT + 2 * REFRESH_AFTER)
    );
}

#[rstest]
#[case::unreachable(
    Script::Fail(IssuerError::Unreachable),
    pro_ids::ERROR_SEAT_ISSUER_UNREACHABLE
)]
#[case::rate_limited(Script::Answer(json!({ "outcome": "rate_limited" })), pro_ids::ERROR_SEAT_RATE_LIMITED)]
fn a_failed_refresh_keeps_pro_past_the_lease_end(#[case] step: Script, #[case] id: Message) {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.issuer.then(step);
    assert_eq!(rig.seats.refresh(LICENSE).unwrap_err().message_id(), id);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
    rig.clock.set(IAT + LIFETIME);
    assert_eq!(rig.lease(), Ok(None));
    rig.clock.set(IAT + 400 * DAY);
    assert_eq!(rig.lease(), Ok(None));
}

#[test]
fn a_refused_renewal_past_the_lease_end_ends_pro() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 40 * DAY);
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "cloned" })));
    rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_SEAT_CLONED));
}

#[test]
fn a_place_taken_while_the_lease_was_over_ends_pro_until_a_place_frees() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 40 * DAY);
    rig.issuer.then(Script::Answer(
        json!({ "outcome": "seat_limit_reached", "retry_at": IAT + 50 * DAY }),
    ));
    rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_SEAT_LIMIT_REACHED));
    rig.issuer.then(Script::Grant);
    rig.seats.refresh(LICENSE).unwrap();
    assert!(matches!(rig.lease(), Ok(Some(_))));
}

#[test]
fn a_forged_lease_past_its_end_is_refused() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    let stored = rig.store.bytes.lock().unwrap().clone().unwrap();
    let mut state: Value = serde_json::from_slice(&stored).unwrap();
    let lease = state["seats"][0]["lease"].as_str().unwrap().to_owned();
    let (signed, signature) = lease.rsplit_once('.').unwrap();
    let flipped = if signature.starts_with('A') { "B" } else { "A" };
    state["seats"][0]["lease"] = format!("{signed}.{flipped}{}", &signature[1..]).into();
    *rig.store.bytes.lock().unwrap() = Some(serde_json::to_vec(&state).unwrap());
    rig.clock.set(IAT + 40 * DAY);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_BAD_SIGNATURE));
}

#[test]
fn a_clock_set_back_past_the_trusted_time_ends_pro_after_the_lease_end() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 50 * DAY);
    rig.seats.advance_floor().unwrap();
    rig.clock.set(IAT + 40 * DAY);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_CLOCK_ROLLBACK));
    rig.clock.set(IAT + 50 * DAY);
    assert_eq!(rig.lease(), Ok(None));
}

#[rstest]
#[case::cloned("cloned", pro_ids::ERROR_SEAT_CLONED)]
#[case::released("seat_inactive", pro_ids::ERROR_SEAT_INACTIVE)]
#[case::unknown_secret("invalid_secret", pro_ids::ERROR_SEAT_INACTIVE)]
#[case::inactive_licence("licence_inactive", pro_ids::ERROR_SEAT_LICENSE_INACTIVE)]
fn a_lost_seat_ends_pro_at_once_and_says_why(#[case] outcome: &str, #[case] id: Message) {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": outcome })));
    assert_eq!(rig.seats.refresh(LICENSE).unwrap_err().message_id(), id);
    assert_eq!(rig.lease(), Err(id));
    assert_eq!(rig.seats.refresh_due(LICENSE), None);
}

#[test]
fn an_outdated_app_keeps_its_lease_and_says_why_once_it_ends() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "update_required" })));
    rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
    rig.clock.set(IAT + LIFETIME);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_SEAT_UPDATE_REQUIRED));
}

#[test]
fn a_clock_set_back_past_the_trusted_time_ends_pro() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 10 * DAY);
    rig.seats.advance_floor().unwrap();
    rig.clock.set(IAT + DAY);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_CLOCK_ROLLBACK));
    rig.clock.set(IAT + 10 * DAY);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[rstest]
#[case::released("ok")]
#[case::already_gone("invalid_secret")]
fn deactivation_releases_the_seat_and_forgets_it(#[case] outcome: &str) {
    let rig = rig().activated();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": outcome })));
    rig.seats.deactivate(LICENSE).unwrap();
    assert_eq!(rig.issuer.last()["secret"], "secret-1");
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_PENDING));
}

#[test]
fn a_refused_deactivation_keeps_the_seat() {
    let rig = rig().activated();
    rig.issuer.then(Script::Answer(
        json!({ "outcome": "rate_limited", "retry_at": IAT }),
    ));
    let error = rig.seats.deactivate(LICENSE).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_RATE_LIMITED);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[test]
fn a_lease_for_another_installation_is_refused() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    let stored = rig.store.bytes.lock().unwrap().clone().unwrap();
    let mut state: Value = serde_json::from_slice(&stored).unwrap();
    state["installation"] = "another".into();
    *rig.store.bytes.lock().unwrap() = Some(serde_json::to_vec(&state).unwrap());
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_SEAT_MISMATCH));
    rig.clock.set(IAT + 40 * DAY);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_SEAT_MISMATCH));
}

#[rstest]
#[case::locked(SeatStoreError::Locked, pro_ids::ERROR_SEAT_STORE_LOCKED)]
#[case::unavailable(SeatStoreError::Unavailable, ids::ERROR_ACCESS_STORE_UNAVAILABLE)]
fn a_store_that_cannot_be_used_is_reported(#[case] failure: SeatStoreError, #[case] id: Message) {
    tessera_pro::i18n::register();
    let rig = rig();
    *rig.store.failure.lock().unwrap() = Some(failure);
    assert_eq!(rig.lease(), Err(id));
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), id);
    assert_eq!(rig.issuer.routes(), Vec::<String>::new());
}

#[test]
fn the_lock_file_is_taken_while_the_state_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = rig();
    rig.seats.lock = Some(dir.path().join("seat.lock"));
    let rig = rig.activated();
    assert!(dir.path().join("seat.lock").exists());
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

/// The clock was ahead while Tessera ran, then it was corrected. A renewal that the issuer
/// grants at the true time gives Pro back.
#[test]
fn a_clock_that_was_ahead_and_is_corrected_gets_pro_back_at_the_next_renewal() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 2 * DAY);
    rig.seats.advance_floor().unwrap();
    rig.clock.set(IAT + 3_600);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_CLOCK_ROLLBACK));
    rig.issuer.then(Script::Grant);
    rig.seats.refresh(LICENSE).unwrap();
    assert_eq!(rig.lease(), Ok(Some(IAT + 3_600 + LIFETIME)));
}

#[test]
fn a_clock_set_back_stays_refused_while_the_issuer_gives_no_answer() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    rig.clock.set(IAT + 2 * DAY);
    rig.seats.advance_floor().unwrap();
    rig.clock.set(IAT + 2 * DAY - 301);
    rig.issuer.then(Script::Fail(IssuerError::Unreachable));
    rig.seats.refresh(LICENSE).unwrap_err();
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_LEASE_CLOCK_ROLLBACK));
}

/// The trusted time is the time the lease signs, not the clock of the computer.
#[test]
fn a_renewal_while_the_clock_is_ahead_keeps_pro_after_the_correction() {
    let rig = rig().activated();
    rig.clock.set(IAT + 2 * DAY);
    rig.seats.advance_floor().unwrap();
    rig.issuer.then(Script::GrantAt(IAT + 3_600));
    rig.seats.refresh(LICENSE).unwrap();
    rig.clock.set(IAT + 3_600);
    assert_eq!(rig.lease(), Ok(Some(IAT + 3_600 + LIFETIME)));
}

/// The command line holds the lock while it waits for the issuer; the daemon writes the
/// trusted time on the thread that arranges windows, so it never waits for that lock.
#[test]
fn the_trusted_time_is_not_written_while_another_process_holds_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let mut rig = rig();
    let lock = dir.path().join("seat.lock");
    rig.seats.lock = Some(lock.clone());
    let rig = rig.activated();
    let before = rig.store.bytes.lock().unwrap().clone();
    let other = std::fs::File::options().write(true).open(lock).unwrap();
    other.lock().unwrap();
    rig.clock.set(IAT + DAY);
    let (done, written) = std::sync::mpsc::channel();
    let seats = rig.seats.clone();
    std::thread::spawn(move || done.send(seats.advance_floor().is_ok()));
    assert_eq!(
        written.recv_timeout(std::time::Duration::from_secs(5)),
        Ok(true),
        "the write waits for the lock"
    );
    assert_eq!(*rig.store.bytes.lock().unwrap(), before);
    drop(other);
    rig.seats.advance_floor().unwrap();
    assert_ne!(*rig.store.bytes.lock().unwrap(), before);
}

#[test]
fn damaged_bytes_wait_for_confirmation() {
    tessera_pro::i18n::register();
    let rig = rig();
    let bytes = b"not json".to_vec();
    *rig.store.bytes.lock().unwrap() = Some(bytes.clone());
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_SEAT_DAMAGED));
    assert!(rig.seats.advance_floor().is_err());
    assert!(rig.seats.refresh(LICENSE).is_err());
    assert!(rig.seats.deactivate(LICENSE).is_err());
    assert_eq!(
        rig.seats
            .activate("key", LICENSE, || Ok(()))
            .unwrap_err()
            .message_id(),
        pro_ids::ERROR_SEAT_CONFIRM
    );
    assert_eq!(*rig.store.bytes.lock().unwrap(), Some(bytes));
    assert!(rig.store.copies.lock().unwrap().is_empty());
    assert!(rig.issuer.routes().is_empty());
}

/// What a write that stopped in front of the lease leaves: the credential is whole.
fn cut_before_the_lease(rig: &Rig) -> Vec<u8> {
    let mut stored = rig.store.bytes.lock().unwrap();
    let bytes = stored.clone().unwrap();
    let cut = bytes
        .windows(7)
        .position(|part| part == br#""lease""#)
        .unwrap();
    *stored = Some(bytes[..cut].to_vec());
    bytes[..cut].to_vec()
}

#[test]
fn a_partial_record_renews_the_same_installation() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    let bytes = rig.store.bytes.lock().unwrap().clone().unwrap();
    let stored: Value = serde_json::from_slice(&bytes).unwrap();
    let partial = cut_before_the_lease(&rig);
    assert_eq!(rig.lease(), Err(pro_ids::ERROR_SEAT_DAMAGED));
    assert_eq!(*rig.store.bytes.lock().unwrap(), Some(partial.clone()));
    rig.issuer.then(Script::Grant);
    rig.seats.activate("key", LICENSE, || Ok(())).unwrap();
    assert_eq!(
        *rig.store.copies.lock().unwrap(),
        [("2027-01-03".to_owned(), partial)]
    );
    assert_eq!(rig.issuer.routes(), ["activate", "refresh"]);
    assert_eq!(rig.issuer.last()["installation"], stored["installation"]);
    assert_eq!(rig.issuer.last()["secret"], stored["seats"][0]["secret"]);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
}

#[test]
fn an_older_record_keeps_its_lease() {
    let rig = rig().activated();
    let mut bytes = rig.store.bytes.lock().unwrap();
    let stored: Value = serde_json::from_slice(bytes.as_ref().unwrap()).unwrap();
    let old = json!({"installation": stored["installation"], "seats": stored["seats"]});
    *bytes = Some(serde_json::to_vec(&old).unwrap());
    drop(bytes);
    assert_eq!(rig.lease(), Ok(Some(IAT + LIFETIME)));
    assert_eq!(
        *rig.store.bytes.lock().unwrap(),
        Some(serde_json::to_vec(&old).unwrap())
    );
    assert!(rig.store.copies.lock().unwrap().is_empty());
    assert_eq!(rig.issuer.routes(), ["activate"]);
}

#[test]
fn a_failed_copy_stops_activation() {
    tessera_pro::i18n::register();
    let rig = rig().activated();
    let partial = cut_before_the_lease(&rig);
    rig.store
        .fail_backup
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let error = rig.seats.activate("key", LICENSE, || Ok(())).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_ACCESS_STORE_UNAVAILABLE);
    assert_eq!(*rig.store.bytes.lock().unwrap(), Some(partial));
    assert_eq!(rig.issuer.routes(), ["activate"]);
}
