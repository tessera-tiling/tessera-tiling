// SPDX-License-Identifier: Elastic-2.0
//! Checks a staging key against the staging public key (`s1`), both read from files named by
//! `TESSERA_STAGING_KEY_FILE` and `TESSERA_STAGING_PUBLIC_FILE`. The staging key never enters the
//! production trust list. Both files hold owner secrets: without them the test prints the `UNRUN`
//! line the gate collects and returns, which is never a pass.
use std::io::Write;

use tessera_license::{IdPolicy, TrustedKey, verify};

#[test]
#[ignore = "needs TESSERA_STAGING_KEY_FILE and TESSERA_STAGING_PUBLIC_FILE"]
fn staging_key_verifies_against_s1() {
    let (Some(key_file), Some(public_file)) = (
        std::env::var_os("TESSERA_STAGING_KEY_FILE"),
        std::env::var_os("TESSERA_STAGING_PUBLIC_FILE"),
    ) else {
        let _ = writeln!(
            std::io::stderr(),
            "UNRUN: staging_key_verifies_against_s1: needs the owner's staging key files \
             (TESSERA_STAGING_KEY_FILE and TESSERA_STAGING_PUBLIC_FILE)"
        );
        return;
    };
    let key = std::fs::read_to_string(key_file).unwrap();
    let public: [u8; 32] = std::fs::read(public_file)
        .unwrap()
        .try_into()
        .expect("the public key file holds the raw 32 bytes");
    let s1 = TrustedKey {
        kid: "s1",
        public,
        ids: IdPolicy::Any,
    };
    let license = verify(&key, &[s1]).unwrap();
    assert!(!license.id().is_empty());
}
