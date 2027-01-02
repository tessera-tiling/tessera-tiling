// SPDX-License-Identifier: Elastic-2.0
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use thiserror::Error;

use crate::display::sanitize;

const PREFIX: &str = "tessera";
const MAX_KEY_BYTES: usize = 2048;
const MAX_PAYLOAD_BYTES: usize = 1024;
const SUPPORTED_VERSION: u64 = 2;
const PRO: &str = "pro";

/// Which licence ids a trusted key may sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdPolicy {
    /// Every id.
    Any,
    /// Only the listed ids; an empty list refuses every id.
    Only(&'static [&'static str]),
}

/// A public key the app accepts, selected by the `kid` in the payload.
#[derive(Debug, Clone, Copy)]
pub struct TrustedKey {
    pub kid: &'static str,
    pub public: [u8; 32],
    pub ids: IdPolicy,
}

/// Production public keys embedded in the binary. Test and staging keys never enter this list.
pub const TRUSTED: &[TrustedKey] = &[TrustedKey {
    kid: "k2",
    public: [
        0x71, 0x96, 0xf8, 0x36, 0x19, 0x76, 0x72, 0xae, 0x44, 0x30, 0x4d, 0x62, 0x1b, 0xa9, 0xef,
        0xf6, 0x7d, 0x51, 0x1d, 0x6e, 0xc5, 0x14, 0x68, 0x10, 0xbd, 0xbc, 0xae, 0x8b, 0x4f, 0x4e,
        0xf7, 0xf8,
    ],
    ids: IdPolicy::Any,
}];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LicenseError {
    #[error("error-license-malformed")]
    Malformed,
    #[error("error-license-unknown-key-id")]
    UnknownKeyId,
    #[error("error-license-bad-signature")]
    BadSignature,
    #[error("error-license-unsupported-version")]
    UnsupportedVersion,
    #[error("error-license-id-not-allowed")]
    IdNotAllowed,
    #[error("error-license-no-pro-entitlement")]
    NoProEntitlement,
    #[error("error-license-too-large")]
    TooLarge,
}

/// A verified licence granting Pro.
#[derive(Clone, PartialEq, Eq)]
pub struct License {
    id: String,
    holder: Option<String>,
}

// Hand-written so a logged value never carries the holder.
impl std::fmt::Debug for License {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("License")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl License {
    /// The licence id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sanitised holder name; `None` means the caller shows its localized generic label.
    #[must_use]
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_deref()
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
    id: String,
    name: String,
    ent: Vec<String>,
    exp: Option<serde::de::IgnoredAny>,
    email: Option<serde::de::IgnoredAny>,
}

/// Verifies `key_text` against `trusted`. Nothing in the payload is trusted before the signature.
///
/// # Errors
/// A [`LicenseError`] naming why the key is not accepted.
pub fn verify(key_text: &str, trusted: &[TrustedKey]) -> Result<License, LicenseError> {
    let text: String = key_text.chars().filter(|c| !c.is_whitespace()).collect();
    if text.len() > MAX_KEY_BYTES {
        return Err(LicenseError::TooLarge);
    }
    let mut parts = text.split('.');
    let (Some(PREFIX), Some(payload_text), Some(signature_text), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LicenseError::Malformed);
    };
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_text)
        .map_err(|_| LicenseError::Malformed)?;
    if payload_bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(LicenseError::TooLarge);
    }
    let signature_bytes: [u8; 64] = URL_SAFE_NO_PAD
        .decode(signature_text)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(LicenseError::Malformed)?;

    let header: Header =
        serde_json::from_slice(&payload_bytes).map_err(|_| LicenseError::Malformed)?;
    let trusted_key = trusted
        .iter()
        .find(|k| k.kid == header.kid)
        .ok_or(LicenseError::UnknownKeyId)?;
    let public =
        VerifyingKey::from_bytes(&trusted_key.public).map_err(|_| LicenseError::BadSignature)?;
    public
        .verify_strict(
            payload_text.as_bytes(),
            &Signature::from_bytes(&signature_bytes),
        )
        .map_err(|_| LicenseError::BadSignature)?;

    let version: Version =
        serde_json::from_slice(&payload_bytes).map_err(|_| LicenseError::Malformed)?;
    if version.v > SUPPORTED_VERSION {
        return Err(LicenseError::UnsupportedVersion);
    }
    if version.v < SUPPORTED_VERSION {
        return Err(LicenseError::Malformed);
    }
    let payload: Payload =
        serde_json::from_slice(&payload_bytes).map_err(|_| LicenseError::Malformed)?;
    if payload.exp.is_some() || payload.email.is_some() {
        return Err(LicenseError::Malformed);
    }
    let allowed = match trusted_key.ids {
        IdPolicy::Any => true,
        IdPolicy::Only(ids) => ids.contains(&payload.id.as_str()),
    };
    if !allowed {
        return Err(LicenseError::IdNotAllowed);
    }
    if !payload.ent.iter().any(|e| e == PRO) {
        return Err(LicenseError::NoProEntitlement);
    }
    Ok(License {
        id: payload.id,
        holder: sanitize(&payload.name),
    })
}
