// SPDX-License-Identifier: Elastic-2.0
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::{Signer, SigningKey};
use tessera_license::{
    LeaseError, SeatProof, TRUSTED_LEASE_KEYS, TrustedLeaseKey, secret_commitment, verify_lease,
};

/// Signed by seed `[7; 32]` with kid `test1`; the issuer test asserts the same text.
const VECTOR_LEASE: &str = "tessera-lease.eyJ2IjoxLCJraWQiOiJ0ZXN0MSIsImxpYyI6ImxpYy10ZXN0IiwiaW5zIjoiaW5zLXZlY3RvciIsImdlbiI6MSwiY29tIjoiTDdtSlZrZmJDd2lFOW9YTzdPTW0tTjUySkF0aUpydElfQ0FheG9HNngyUSIsImlhdCI6MTc5OTAwMDAwMCwiZXhwIjoxODAxNTkyMDAwfQ.RX9Dlfpo6ixTfC8U4DcpMGN0WE09BJOt6H1UFv_2JVCRQcpWpE6rSOcTrQIEhINweOuBxxUmmPlzUUnehzzIDg";
const IAT: u64 = 1_799_000_000;
const EXP: u64 = 1_801_592_000;

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn test1() -> Vec<TrustedLeaseKey> {
    vec![TrustedLeaseKey {
        kid: "test1",
        public: key(7).verifying_key().to_bytes(),
    }]
}

fn proof() -> SeatProof<'static> {
    SeatProof {
        license_id: "lic-test",
        installation_id: "ins-vector",
        generation: 1,
        secret: "secret-vector",
    }
}

fn payload(generation: u64, iat: u64, exp: u64) -> String {
    let com = secret_commitment("secret-vector");
    format!(
        r#"{{"v":1,"kid":"test1","lic":"lic-test","ins":"ins-vector","gen":{generation},"com":"{com}","iat":{iat},"exp":{exp}}}"#
    )
}

fn sign_with(seed: u8, domain: &str, json: &str) -> String {
    let p = B64.encode(json);
    let sig = key(seed).sign(format!("{domain}{p}").as_bytes());
    format!("tessera-lease.{p}.{}", B64.encode(sig.to_bytes()))
}

fn sign(json: &str) -> String {
    sign_with(7, "tessera-lease-v1:", json)
}

#[test]
fn shared_vector_is_reproduced_and_accepted() {
    assert_eq!(sign(&payload(1, IAT, EXP)), VECTOR_LEASE);
    let lease = verify_lease(VECTOR_LEASE, &test1(), &proof(), IAT).unwrap();
    assert_eq!(
        (lease.generation(), lease.issued_at(), lease.expires_at()),
        (1, IAT, EXP)
    );
}

#[test]
fn expiry_is_exclusive() {
    assert!(verify_lease(VECTOR_LEASE, &test1(), &proof(), EXP - 1).is_ok());
    assert_eq!(
        verify_lease(VECTOR_LEASE, &test1(), &proof(), EXP),
        Err(LeaseError::Expired)
    );
}

#[test]
fn issued_at_may_lead_by_five_minutes_only() {
    assert!(verify_lease(VECTOR_LEASE, &test1(), &proof(), IAT - 300).is_ok());
    assert_eq!(
        verify_lease(VECTOR_LEASE, &test1(), &proof(), IAT - 301),
        Err(LeaseError::FutureIssued)
    );
}

#[test]
fn lifetime_above_thirty_days_is_refused() {
    let long = sign(&payload(1, IAT, IAT + 30 * 86_400 + 1));
    assert_eq!(
        verify_lease(&long, &test1(), &proof(), IAT),
        Err(LeaseError::LifetimeTooLong)
    );
    let inverted = sign(&payload(1, IAT, IAT));
    assert_eq!(
        verify_lease(&inverted, &test1(), &proof(), IAT),
        Err(LeaseError::LifetimeTooLong)
    );
}

#[test]
fn every_seat_binding_must_match() {
    let base = proof();
    for p in [
        SeatProof {
            license_id: "lic-other",
            ..base
        },
        SeatProof {
            installation_id: "ins-other",
            ..base
        },
        SeatProof {
            generation: 2,
            ..base
        },
        SeatProof {
            secret: "secret-other",
            ..base
        },
    ] {
        assert_eq!(
            verify_lease(VECTOR_LEASE, &test1(), &p, IAT),
            Err(LeaseError::SeatMismatch)
        );
    }
}

#[test]
fn purchase_key_domain_signature_is_refused() {
    // Same payload signed without the lease domain tag, as a purchase key would be.
    let crossed = sign_with(7, "", &payload(1, IAT, EXP));
    assert_eq!(
        verify_lease(&crossed, &test1(), &proof(), IAT),
        Err(LeaseError::BadSignature)
    );
}

#[test]
fn wrong_signer_and_unknown_kid_are_refused() {
    let forged = sign_with(9, "tessera-lease-v1:", &payload(1, IAT, EXP));
    assert_eq!(
        verify_lease(&forged, &test1(), &proof(), IAT),
        Err(LeaseError::BadSignature)
    );
    assert_eq!(
        verify_lease(VECTOR_LEASE, &[], &proof(), IAT),
        Err(LeaseError::UnknownKeyId)
    );
}

#[test]
fn altered_payload_is_refused() {
    let (head, sig) = VECTOR_LEASE.rsplit_once('.').unwrap();
    let altered = sign(&payload(2, IAT, EXP));
    let (altered_head, _) = altered.rsplit_once('.').unwrap();
    assert_ne!(altered_head, head);
    assert_eq!(
        verify_lease(&format!("{altered_head}.{sig}"), &test1(), &proof(), IAT),
        Err(LeaseError::BadSignature)
    );
}

#[test]
fn version_and_shape_failures_are_typed() {
    let future = sign(&payload(1, IAT, EXP).replace(r#""v":1"#, r#""v":2"#));
    assert_eq!(
        verify_lease(&future, &test1(), &proof(), IAT),
        Err(LeaseError::UnsupportedVersion)
    );
    let missing = sign(r#"{"v":1,"kid":"test1"}"#);
    assert_eq!(
        verify_lease(&missing, &test1(), &proof(), IAT),
        Err(LeaseError::Malformed)
    );
    for text in [
        "",
        "tessera.a.b",
        "tessera-lease.!!.x",
        VECTOR_LEASE.trim_end_matches('g'),
    ] {
        assert_eq!(
            verify_lease(text, &test1(), &proof(), IAT),
            Err(LeaseError::Malformed),
            "{text}"
        );
    }
    assert_eq!(
        verify_lease(&"a".repeat(1025), &test1(), &proof(), IAT),
        Err(LeaseError::TooLarge)
    );
}

#[test]
fn production_lease_trust_list_holds_no_test_key() {
    assert!(TRUSTED_LEASE_KEYS.iter().all(|k| k.kid != "test1"));
    assert_eq!(
        verify_lease(VECTOR_LEASE, TRUSTED_LEASE_KEYS, &proof(), IAT),
        Err(LeaseError::UnknownKeyId)
    );
}

#[test]
fn verification_is_deterministic() {
    let a = verify_lease(VECTOR_LEASE, &test1(), &proof(), IAT + 10);
    assert_eq!(a, verify_lease(VECTOR_LEASE, &test1(), &proof(), IAT + 10));
}
