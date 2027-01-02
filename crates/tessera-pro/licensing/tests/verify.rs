// SPDX-License-Identifier: Elastic-2.0
mod common;

use common::*;
use tessera_license::{IdPolicy, LicenseError, TrustedKey, verify};

fn keys() -> Vec<TrustedKey> {
    vec![trusted("k2", 1)]
}

fn only(ids: &'static [&'static str]) -> Vec<TrustedKey> {
    vec![TrustedKey {
        ids: IdPolicy::Only(ids),
        ..trusted("k2", 1)
    }]
}

#[test]
fn valid_key_is_accepted() {
    let license = verify(&valid_key("Fulano"), &keys()).unwrap();
    assert_eq!(license.holder(), Some("Fulano"));
    assert_eq!(license.id(), "lic-1");
}

#[test]
fn empty_name_has_no_holder() {
    assert_eq!(verify(&valid_key(""), &keys()).unwrap().holder(), None);
}

#[test]
fn whitespace_from_email_is_stripped() {
    let key = valid_key("Fulano");
    let wrapped: String = key
        .chars()
        .enumerate()
        .flat_map(|(i, c)| {
            if i % 20 == 19 {
                vec![c, '\r', '\n', ' ', '\u{3000}']
            } else {
                vec![c]
            }
        })
        .collect();
    assert!(verify(&wrapped, &keys()).is_ok());
}

#[test]
fn edited_payload_is_a_bad_signature() {
    let key = valid_key("Fulano");
    let mut parts: Vec<String> = key.split('.').map(String::from).collect();
    let flipped = if parts[1].starts_with('e') { 'f' } else { 'e' };
    parts[1].replace_range(0..1, &flipped.to_string());
    let err = verify(&parts.join("."), &keys()).unwrap_err();
    assert!(
        matches!(err, LicenseError::BadSignature | LicenseError::Malformed),
        "{err:?}"
    );
}

#[test]
fn edited_name_keeping_the_signature_is_refused() {
    let signature = valid_key("Fulano").rsplit('.').next().unwrap().to_owned();
    let forged = valid_key("Beltrano");
    let forged_payload = forged.split('.').nth(1).unwrap();
    let key = format!("tessera.{forged_payload}.{signature}");
    assert_eq!(verify(&key, &keys()), Err(LicenseError::BadSignature));
}

#[test]
fn signature_by_another_key_is_refused() {
    let key = sign(9, &payload("k2", "lic-1", "X"));
    assert_eq!(verify(&key, &keys()), Err(LicenseError::BadSignature));
}

#[test]
fn unknown_kid_is_refused() {
    let key = sign(1, &payload("zzz", "lic-1", "X"));
    assert_eq!(verify(&key, &keys()), Err(LicenseError::UnknownKeyId));
}

#[test]
fn retired_k1_is_an_unknown_key_id() {
    let v1 = r#"{"v":1,"kid":"k1","id":"abc","name":"X","email":"a@b.c","iat":1,"exp":2,"ent":["supporter"],"src":"github"}"#;
    assert_eq!(
        verify(&sign(1, v1), &keys()),
        Err(LicenseError::UnknownKeyId)
    );
}

#[test]
fn version_1_under_a_trusted_kid_is_malformed() {
    let v1 = r#"{"v":1,"kid":"k2","id":"abc","name":"X","iat":1,"ent":["pro"],"src":"github"}"#;
    assert_eq!(verify(&sign(1, v1), &keys()), Err(LicenseError::Malformed));
}

#[test]
fn version_3_is_unsupported_without_reading_fields() {
    let key = sign(1, r#"{"v":3,"kid":"k2","anything":[1,2]}"#);
    assert_eq!(verify(&key, &keys()), Err(LicenseError::UnsupportedVersion));
}

#[test]
fn missing_name_is_malformed() {
    let json = r#"{"v":2,"kid":"k2","id":"i","iat":1,"ent":["pro"],"src":"stripe"}"#;
    assert_eq!(
        verify(&sign(1, json), &keys()),
        Err(LicenseError::Malformed)
    );
}

#[test]
fn exp_or_email_is_malformed() {
    for extra in [r#""exp":1830000000"#, r#""email":"a@b.c""#] {
        let json = format!(
            r#"{{"v":2,"kid":"k2","id":"i","name":"X","iat":1,"ent":["pro"],"src":"stripe",{extra}}}"#
        );
        assert_eq!(
            verify(&sign(1, &json), &keys()),
            Err(LicenseError::Malformed),
            "{extra}"
        );
    }
}

#[test]
fn key_without_pro_has_no_entitlement() {
    let json =
        r#"{"v":2,"kid":"k2","id":"i","name":"X","iat":1,"ent":["supporter"],"src":"manual"}"#;
    assert_eq!(
        verify(&sign(1, json), &keys()),
        Err(LicenseError::NoProEntitlement)
    );
}

#[test]
fn unknown_fields_and_entitlements_are_ignored() {
    let json = r#"{"v":2,"kid":"k2","id":"i","name":"X","iat":1,"ent":["pro","future"],"src":"stripe","extra":{"a":1}}"#;
    assert!(verify(&sign(1, json), &keys()).is_ok());
}

#[test]
fn id_policy_any_accepts_every_id() {
    assert!(verify(&sign(1, &payload("k2", "b", "X")), &keys()).is_ok());
}

#[test]
fn id_policy_only_accepts_listed_ids_and_refuses_others() {
    let list = only(&["a"]);
    assert!(verify(&sign(1, &payload("k2", "a", "X")), &list).is_ok());
    assert_eq!(
        verify(&sign(1, &payload("k2", "b", "X")), &list),
        Err(LicenseError::IdNotAllowed)
    );
}

#[test]
fn id_policy_only_empty_refuses_all() {
    assert_eq!(
        verify(&sign(1, &payload("k2", "a", "X")), &only(&[])),
        Err(LicenseError::IdNotAllowed)
    );
}

#[test]
fn two_trusted_keys_are_accepted_and_a_removed_one_is_not() {
    let both = vec![trusted("k2", 1), trusted("k3", 2)];
    let old = sign(1, &payload("k2", "i", "X"));
    let new = sign(2, &payload("k3", "i", "X"));
    assert!(verify(&old, &both).is_ok());
    assert!(verify(&new, &both).is_ok());
    assert_eq!(
        verify(&old, &[trusted("k3", 2)]),
        Err(LicenseError::UnknownKeyId)
    );
}

#[test]
fn truncated_and_garbage_keys_are_malformed() {
    let key = valid_key("Fulano");
    for bad in [
        &key[..key.len() - 10],
        "",
        "tessera..",
        "tsk2.a.b",
        "hello",
        "tessera.a.b.c",
        "tessera.!!!.???",
    ] {
        assert_eq!(verify(bad, &keys()), Err(LicenseError::Malformed), "{bad}");
    }
}

#[test]
fn retired_tsk1_prefix_is_malformed() {
    let key = valid_key("Fulano").replacen("tessera.", "tsk1.", 1);
    assert_eq!(verify(&key, &keys()), Err(LicenseError::Malformed));
}

#[test]
fn oversized_key_is_refused() {
    let key = format!("tessera.{}.{}", "A".repeat(3000), "A");
    assert_eq!(verify(&key, &keys()), Err(LicenseError::TooLarge));
}

#[test]
fn oversized_payload_is_refused() {
    let big = format!(r#"{{"v":2,"kid":"k2","pad":"{}"}}"#, "x".repeat(1100));
    assert_eq!(verify(&sign(1, &big), &keys()), Err(LicenseError::TooLarge));
}

#[test]
fn random_input_never_panics() {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let alphabet: Vec<char> = "tessera.-_ABCxyz019={}\":,\u{200B}\u{1F600} \n"
        .chars()
        .collect();
    for _ in 0..2000 {
        let len = (state % 300) as usize;
        let text: String = (0..len)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                alphabet[(state >> 33) as usize % alphabet.len()]
            })
            .collect();
        let _ = verify(&text, &keys());
        let _ = verify(&format!("tessera.{text}"), &keys());
    }
}

#[test]
fn debug_output_never_carries_the_name() {
    let license = verify(&valid_key("Fulano"), &keys()).unwrap();
    assert!(!format!("{license:?}").contains("Fulano"));
}

#[test]
fn error_display_is_the_catalog_id() {
    assert_eq!(
        LicenseError::IdNotAllowed.to_string(),
        "error-license-id-not-allowed"
    );
    assert_eq!(
        LicenseError::NoProEntitlement.to_string(),
        "error-license-no-pro-entitlement"
    );
}
