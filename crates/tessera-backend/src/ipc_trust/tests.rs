// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::path::Path;

#[test]
fn the_expected_binary_needs_root_ownership_and_a_protected_mode() {
    let exe = Path::new("/usr/bin/kwin_wayland");
    assert_eq!(attest_kwin_binary(12, exe, |_| Ok((0, 0o755))), Ok(()));
    for facts in [(1000, 0o755), (0, 0o775), (0, 0o757)] {
        assert!(matches!(
            attest_kwin_binary(12, exe, |_| Ok(facts)),
            Err(PeerRefusal::UnverifiableProcess(_))
        ));
    }
}

#[test]
fn missing_namespace_evidence_refuses_capability_based_attestation() {
    let daemon = || Ok("CapPrm: 0\nCapAmb: 0\n".to_owned());
    let peer = || {
        Ok(format!(
            "Name: kwin_wayland\nUid: 1000 1000 1000 1000\nCapPrm: {CAP_SYS_NICE_BIT:x}\nCapEff: {CAP_SYS_NICE_BIT:x}\n"
        ))
    };
    let mapping = || Ok("0 0 4294967295".to_owned());
    assert_eq!(
        attest_kwin_capability(1000, daemon, peer, |_| (mapping(), mapping())),
        Ok(())
    );
    assert!(matches!(
        attest_kwin_capability(1000, daemon, peer, |name| {
            let theirs = if name == "gid_map" {
                Err(std::io::ErrorKind::NotFound.into())
            } else {
                mapping()
            };
            (theirs, mapping())
        }),
        Err(PeerRefusal::UnverifiableProcess(_))
    ));
}
