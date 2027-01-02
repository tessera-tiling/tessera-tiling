// SPDX-License-Identifier: Elastic-2.0
//! Shared vectors from the published seed `[7; 32]`, kid `test1`.
mod common;

use common::*;
use tessera_license::verify;

#[test]
fn committed_vectors_equal_the_generated_texts() {
    let [standard, emoji, empty] = generated_vectors();
    assert_eq!(VECTOR_STANDARD, standard);
    assert_eq!(VECTOR_EMOJI, emoji);
    assert_eq!(VECTOR_EMPTY, empty);
}

#[test]
fn standard_vector_verifies() {
    let license = verify(VECTOR_STANDARD, &[test1()]).unwrap();
    assert_eq!(license.id(), "lic-test");
    assert_eq!(license.holder(), Some("Vector Name"));
}

#[test]
fn emoji_vector_verifies_with_64_code_points() {
    let license = verify(VECTOR_EMOJI, &[test1()]).unwrap();
    assert_eq!(license.id(), "lic-emoji");
    assert_eq!(license.holder(), Some("\u{1F600}".repeat(64).as_str()));
}

#[test]
fn empty_vector_verifies_without_holder() {
    let license = verify(VECTOR_EMPTY, &[test1()]).unwrap();
    assert_eq!(license.id(), "lic-empty");
    assert_eq!(license.holder(), None);
}
