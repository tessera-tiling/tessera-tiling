// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::io;
use std::path::Path;

/// `1 << 23`, the bit `CAP_SYS_NICE` occupies in the capability words.
const CAP_SYS_NICE_HEX: &str = "0000000000800000";
const NO_CAPS: &str = "0000000000000000";
const UID_TIMES_4: &str = "1000\t1000\t1000\t1000";

fn status(name: &str, uids: &str, cap_prm: &str, cap_eff: &str, cap_amb: &str) -> String {
    format!(
        "Name:\t{name}\nUid:\t{uids}\nCapPrm:\t{cap_prm}\n\
         CapEff:\t{cap_eff}\nCapAmb:\t{cap_amb}\n"
    )
}

fn own_status() -> String {
    status("tessera", UID_TIMES_4, NO_CAPS, NO_CAPS, NO_CAPS)
}

fn peer_status() -> String {
    status(
        KWIN_COMM,
        UID_TIMES_4,
        CAP_SYS_NICE_HEX,
        CAP_SYS_NICE_HEX,
        NO_CAPS,
    )
}

fn capability(
    own: impl FnOnce() -> io::Result<String>,
    peer: impl FnOnce() -> io::Result<String>,
    maps: impl Fn() -> (io::Result<String>, io::Result<String>),
) -> Result<(), PeerRefusal> {
    attest_kwin_capability(1000, own, peer, |_| maps())
}

fn same_maps() -> (io::Result<String>, io::Result<String>) {
    (Ok("map".to_owned()), Ok("map".to_owned()))
}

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

#[test]
fn each_incomplete_binary_fact_is_refused_with_its_own_reason() {
    assert_eq!(
        attest_kwin_binary(
            42,
            std::path::Path::new("/usr/bin/kwin_wayland (deleted)"),
            |_| Ok((0, 0o755))
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "pid 42 runs a KWin binary that was replaced or removed \
             (/usr/bin/kwin_wayland (deleted)): restart the session"
                .to_owned()
        ))
    );
    assert_eq!(
        attest_kwin_binary(42, std::path::Path::new("/usr/bin/kwin_x11"), |_| {
            Ok((0, 0o755))
        }),
        Err(PeerRefusal::UnverifiableProcess(
            r#"pid 42 runs "/usr/bin/kwin_x11", not KWin"#.to_owned()
        ))
    );
    assert_eq!(
        attest_kwin_binary(42, std::path::Path::new("/usr/bin/kwin_wayland"), |_| {
            Err(io::Error::other("gone"))
        }),
        Err(PeerRefusal::UnverifiableProcess(
            "cannot stat /usr/bin/kwin_wayland: gone".to_owned()
        ))
    );
    let untrusted_binary =
        "/usr/bin/kwin_wayland is not a root-owned, non-group/other-writable binary".to_owned();
    assert_eq!(
        attest_kwin_binary(42, std::path::Path::new("/usr/bin/kwin_wayland"), |_| {
            Ok((1000, 0o755))
        }),
        Err(PeerRefusal::UnverifiableProcess(untrusted_binary.clone()))
    );
    assert_eq!(
        attest_kwin_binary(42, std::path::Path::new("/usr/bin/kwin_wayland"), |_| {
            Ok((0, 0o777))
        }),
        Err(PeerRefusal::UnverifiableProcess(untrusted_binary))
    );
}

#[test]
fn each_incomplete_capability_fact_is_refused_with_its_own_reason() {
    assert_eq!(
        capability(
            || Err(io::Error::other("denied")),
            || Ok(peer_status()),
            same_maps
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "cannot read this daemon's capabilities: denied".to_owned()
        ))
    );
    assert_eq!(
        capability(
            || Ok("CapAmb:\t0000000000000000\n".to_owned()),
            || Ok(peer_status()),
            same_maps
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "cannot read this daemon's CapPrm".to_owned()
        ))
    );
    for key in ["CapPrm", "CapAmb"] {
        let own = match key {
            "CapPrm" => status("tessera", UID_TIMES_4, CAP_SYS_NICE_HEX, NO_CAPS, NO_CAPS),
            _ => status("tessera", UID_TIMES_4, NO_CAPS, NO_CAPS, CAP_SYS_NICE_HEX),
        };
        assert_eq!(
            capability(|| Ok(own), || Ok(peer_status()), same_maps),
            Err(PeerRefusal::UnverifiableProcess(format!(
                "is not attestable by CAP_SYS_NICE: this session grants the capability to \
                 the daemon itself ({key})"
            )))
        );
    }
    // An inheritable bit alone grants a child nothing, so it stays attestable.
    assert_eq!(
        capability(
            || Ok(format!("CapInh:\t{CAP_SYS_NICE_HEX}\n{}", own_status())),
            || Ok(peer_status()),
            same_maps
        ),
        Ok(())
    );

    assert_eq!(
        capability(
            || Ok(own_status()),
            || Err(io::Error::other("hidden")),
            same_maps
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "cannot be inspected: hidden".to_owned()
        ))
    );
    assert_eq!(
        capability(
            || Ok(own_status()),
            || Ok(status(
                "kwin_wayland-x",
                UID_TIMES_4,
                NO_CAPS,
                NO_CAPS,
                NO_CAPS
            )),
            same_maps
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "is not named kwin_wayland".to_owned()
        ))
    );
    assert_eq!(
        capability(
            || Ok(own_status()),
            || Ok(status(
                KWIN_COMM,
                "1000\t1000\t1000",
                CAP_SYS_NICE_HEX,
                CAP_SYS_NICE_HEX,
                NO_CAPS
            )),
            same_maps
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "does not run as uid 1000 (Uid: [1000, 1000, 1000])".to_owned()
        ))
    );
    for key in ["CapPrm", "CapEff"] {
        let peer = match key {
            "CapPrm" => status(KWIN_COMM, UID_TIMES_4, NO_CAPS, CAP_SYS_NICE_HEX, NO_CAPS),
            _ => status(KWIN_COMM, UID_TIMES_4, CAP_SYS_NICE_HEX, NO_CAPS, NO_CAPS),
        };
        assert_eq!(
            capability(|| Ok(own_status()), || Ok(peer), same_maps),
            Err(PeerRefusal::UnverifiableProcess(format!(
                "does not hold CAP_SYS_NICE ({key})"
            )))
        );
    }
    assert_eq!(
        capability(
            || Ok(own_status()),
            || Ok(peer_status()),
            || (Ok("theirs".to_owned()), Ok("ours".to_owned()))
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "runs in another user namespace".to_owned()
        ))
    );
    assert_eq!(
        capability(
            || Ok(own_status()),
            || Ok(peer_status()),
            || (Err(io::Error::other("unreadable")), Ok("ours".to_owned()))
        ),
        Err(PeerRefusal::UnverifiableProcess(
            "user namespace cannot be compared (uid_map): unreadable".to_owned()
        ))
    );
}

#[test]
fn the_complete_origin_facts_are_admitted() {
    assert_eq!(
        attest_kwin_binary(42, std::path::Path::new("/usr/bin/kwin_wayland"), |_| {
            Ok((0, 0o755))
        }),
        Ok(())
    );
    assert_eq!(
        capability(|| Ok(own_status()), || Ok(peer_status()), same_maps),
        Ok(())
    );
}
