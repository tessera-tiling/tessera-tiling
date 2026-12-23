// SPDX-License-Identifier: Elastic-2.0
//! Placeholder signer for tests. Never the production key.
#![allow(dead_code)]

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::{Signer, SigningKey};
use tessera_license::{IdPolicy, TrustedKey};

/// The published test key: seed `[7; 32]`, kid `test1`. Never in a production trust list.
pub const TEST1_SEED: u8 = 7;

pub fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub fn trusted(kid: &'static str, seed: u8) -> TrustedKey {
    TrustedKey {
        kid,
        public: signing_key(seed).verifying_key().to_bytes(),
        ids: IdPolicy::Any,
    }
}

pub fn sign(seed: u8, payload_json: &str) -> String {
    let payload = B64.encode(payload_json);
    let signature = signing_key(seed).sign(payload.as_bytes());
    format!("tessera.{payload}.{}", B64.encode(signature.to_bytes()))
}

/// A version 2 payload in the issuer's field order.
pub fn payload(kid: &str, id: &str, name: &str) -> String {
    let name = serde_json::to_string(name).unwrap();
    format!(
        r#"{{"v":2,"kid":"{kid}","id":"{id}","name":{name},"iat":1799000000,"ent":["pro"],"src":"stripe"}}"#
    )
}

pub fn valid_key(name: &str) -> String {
    sign(1, &payload("k2", "lic-1", name))
}

/// Shared vectors signed with the `test1` key; the issuer reproduces them byte for byte.
pub const VECTOR_STANDARD: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLXRlc3QiLCJuYW1lIjoiVmVjdG9yIE5hbWUiLCJpYXQiOjE3OTkwMDAwMDAsImVudCI6WyJwcm8iXSwic3JjIjoic3RyaXBlIn0.xB9XMvWXKDbGPXLM0FJIX4pyxAo6FRFetDa9Q7f0cBFno4Kng02SCmr-yH-W3OapktPBtHPaXoRc5OcK197wCA";
pub const VECTOR_EMOJI: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLWVtb2ppIiwibmFtZSI6IvCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIDwn5iA8J-YgPCfmIAiLCJpYXQiOjE3OTkwMDAwMDAsImVudCI6WyJwcm8iXSwic3JjIjoic3RyaXBlIn0.qdbxyquEwzQIWvZ7kgiBgLMWXm6-vdPy3Flz5fujyt7CN9P4yXkYKzrAjLwf5mS-HmxvIfNPAT0xaEn5w9a4DA";
pub const VECTOR_EMPTY: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLWVtcHR5IiwibmFtZSI6IiIsImlhdCI6MTc5OTAwMDAwMCwiZW50IjpbInBybyJdLCJzcmMiOiJzdHJpcGUifQ.HmXc5BLA4JIShSE-yEbb_HqzvBLQ6OxVi24jnuyxHx1B9W2pnUuc89USiWPlo9SwUkrQR6vya4w72X8Elm4ADQ";

pub fn test1() -> TrustedKey {
    trusted("test1", TEST1_SEED)
}

/// Regenerates the vectors from their payloads: standard, emoji, empty.
pub fn generated_vectors() -> [String; 3] {
    let emoji_input = "\u{1F600}".repeat(70);
    let emoji_signed: String = emoji_input.chars().take(64).collect();
    [
        sign(TEST1_SEED, &vector_payload("lic-test", "Vector Name")),
        sign(TEST1_SEED, &vector_payload("lic-emoji", &emoji_signed)),
        sign(TEST1_SEED, &vector_payload("lic-empty", "")),
    ]
}

fn vector_payload(id: &str, name: &str) -> String {
    payload("test1", id, name)
}
