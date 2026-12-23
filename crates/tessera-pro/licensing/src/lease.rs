// SPDX-License-Identifier: Elastic-2.0
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

const PREFIX: &str = "tessera-lease";
/// Signed bytes are this domain tag followed by the payload segment, so a lease
/// signature can never be replayed as a purchase-key signature or the reverse.
const DOMAIN: &[u8] = b"tessera-lease-v1:";
const COMMITMENT_DOMAIN: &[u8] = b"tessera-seat-secret-v1:";
const MAX_LEASE_BYTES: usize = 1024;
const SUPPORTED_VERSION: u64 = 1;
/// Longest lease lifetime the app accepts, in seconds (30 days).
pub const MAX_LEASE_LIFETIME: u64 = 30 * 86_400;
/// How far `iat` may lie ahead of effective time, in seconds.
pub const MAX_FUTURE_SKEW: u64 = 300;

/// A lease public key the app accepts, selected by the lease `kid`.
#[derive(Debug, Clone, Copy)]
pub struct TrustedLeaseKey {
    pub kid: &'static str,
    pub public: [u8; 32],
}

/// Production lease public keys. Separate from the purchase-key `TRUSTED` list;
/// test and staging keys never enter it.
pub const TRUSTED_LEASE_KEYS: &[TrustedLeaseKey] = &[TrustedLeaseKey {
    kid: "l1",
    public: [
        0xaf, 0xb8, 0x7f, 0x91, 0x4a, 0xe4, 0x41, 0xbc, 0xc3, 0x34, 0x60, 0x74, 0xc1, 0xd6, 0x4b,
        0xd7, 0xb5, 0x04, 0xe5, 0x47, 0x2e, 0x5f, 0x6c, 0x7e, 0x82, 0xf1, 0xfc, 0x9c, 0xe7, 0xac,
        0xd4, 0x3e,
    ],
}];

/// What the local installation holds for its seat; the lease must match all of it.
#[derive(Clone, Copy)]
pub struct SeatProof<'a> {
    pub license_id: &'a str,
    pub installation_id: &'a str,
    pub generation: u64,
    pub secret: &'a str,
}

// Hand-written so the refresh secret is never formatted.
impl std::fmt::Debug for SeatProof<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeatProof")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LeaseError {
    #[error("error-lease-too-large")]
    TooLarge,
    #[error("error-lease-malformed")]
    Malformed,
    #[error("error-lease-unknown-key-id")]
    UnknownKeyId,
    #[error("error-lease-bad-signature")]
    BadSignature,
    #[error("error-lease-unsupported-version")]
    UnsupportedVersion,
    #[error("error-lease-seat-mismatch")]
    SeatMismatch,
    #[error("error-lease-lifetime-too-long")]
    LifetimeTooLong,
    #[error("error-lease-future-issued")]
    FutureIssued,
    #[error("error-lease-expired")]
    Expired,
}

/// A verified lease for the local seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lease {
    generation: u64,
    issued_at: u64,
    expires_at: u64,
}

impl Lease {
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    #[must_use]
    pub fn issued_at(&self) -> u64 {
        self.issued_at
    }

    /// Pro ends when effective time reaches this instant (Unix seconds).
    #[must_use]
    pub fn expires_at(&self) -> u64 {
        self.expires_at
    }
}

#[derive(Deserialize)]
struct Header<'a> {
    kid: &'a str,
}

#[derive(Deserialize)]
struct Version {
    v: u64,
}

#[derive(Deserialize)]
struct Payload {
    lic: String,
    ins: String,
    #[serde(rename = "gen")]
    generation: u64,
    com: String,
    iat: u64,
    exp: u64,
}

/// The commitment a lease signs for a refresh secret.
#[must_use]
pub fn secret_commitment(secret: &str) -> String {
    let mut h = Sha256::new();
    h.update(COMMITMENT_DOMAIN);
    h.update(secret.as_bytes());
    URL_SAFE_NO_PAD.encode(h.finalize())
}

/// Verifies `lease_text` for `proof` at effective time `now` (Unix seconds).
/// Nothing in the payload is trusted before the signature.
///
/// # Errors
/// A [`LeaseError`] naming why the lease does not grant Pro.
pub fn verify_lease(
    lease_text: &str,
    trusted: &[TrustedLeaseKey],
    proof: &SeatProof<'_>,
    now: u64,
) -> Result<Lease, LeaseError> {
    let text = lease_text.trim();
    if text.len() > MAX_LEASE_BYTES {
        return Err(LeaseError::TooLarge);
    }
    let mut parts = text.split('.');
    let (Some(PREFIX), Some(payload_text), Some(signature_text), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LeaseError::Malformed);
    };
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_text)
        .map_err(|_| LeaseError::Malformed)?;
    let signature_bytes: [u8; 64] = URL_SAFE_NO_PAD
        .decode(signature_text)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(LeaseError::Malformed)?;

    let header: Header =
        serde_json::from_slice(&payload_bytes).map_err(|_| LeaseError::Malformed)?;
    let key = trusted
        .iter()
        .find(|k| k.kid == header.kid)
        .ok_or(LeaseError::UnknownKeyId)?;
    let public = VerifyingKey::from_bytes(&key.public).map_err(|_| LeaseError::BadSignature)?;
    let signed = [DOMAIN, payload_text.as_bytes()].concat();
    public
        .verify_strict(&signed, &Signature::from_bytes(&signature_bytes))
        .map_err(|_| LeaseError::BadSignature)?;

    let version: Version =
        serde_json::from_slice(&payload_bytes).map_err(|_| LeaseError::Malformed)?;
    if version.v != SUPPORTED_VERSION {
        return Err(if version.v > SUPPORTED_VERSION {
            LeaseError::UnsupportedVersion
        } else {
            LeaseError::Malformed
        });
    }
    let p: Payload = serde_json::from_slice(&payload_bytes).map_err(|_| LeaseError::Malformed)?;
    if p.lic != proof.license_id
        || p.ins != proof.installation_id
        || p.generation != proof.generation
        || p.com != secret_commitment(proof.secret)
    {
        return Err(LeaseError::SeatMismatch);
    }
    if p.exp <= p.iat || p.exp - p.iat > MAX_LEASE_LIFETIME {
        return Err(LeaseError::LifetimeTooLong);
    }
    if p.iat > now.saturating_add(MAX_FUTURE_SKEW) {
        return Err(LeaseError::FutureIssued);
    }
    if now >= p.exp {
        return Err(LeaseError::Expired);
    }
    Ok(Lease {
        generation: p.generation,
        issued_at: p.iat,
        expires_at: p.exp,
    })
}
