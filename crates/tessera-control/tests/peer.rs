// SPDX-License-Identifier: GPL-3.0-or-later
//! The peer check of a user-only local socket.
#![cfg(unix)]

use std::os::unix::net::UnixStream;

use tessera_control::peer::{PeerError, verify_peer, verify_peer_as};

#[test]
fn verify_peer_accepts_the_same_uid() {
    let (accepted, _client) = UnixStream::pair().unwrap();
    let pid = verify_peer(&accepted).expect("same-uid peer is accepted");
    // `getpeereid` (macOS) reports no pid; only `SO_PEERCRED` does.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    assert_eq!(pid, std::process::id(), "the peer is this very process");
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    assert_eq!(pid, 0, "getpeereid carries no pid");
}

#[test]
fn verify_peer_as_refuses_a_peer_of_another_uid() {
    let (accepted, _client) = UnixStream::pair().unwrap();
    let me = rustix::process::geteuid().as_raw();
    let owner = me.wrapping_add(1);
    match verify_peer_as(&accepted, owner) {
        Err(PeerError::Foreign { peer, owner: o }) => {
            assert_eq!(peer, me);
            assert_eq!(o, owner);
        }
        other => panic!("expected a foreign peer, got {other:?}"),
    }
}
