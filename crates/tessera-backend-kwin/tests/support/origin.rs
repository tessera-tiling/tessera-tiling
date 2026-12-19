// SPDX-License-Identifier: GPL-3.0-or-later
//! The protocol fixture: a peer gate that admits the connection owning `org.kde.KWin`.
//!
//! The library's default gate ([`UnverifiableOrigin`]) admits nobody, because the session bus
//! proves which connection owns the name and never which executable it is; the daemon installs
//! `OwnerProcessOrigin`. The protocol tests need a session to talk to, so they install this
//! fixture: it exercises the protocol, not the identity proof. The proof itself is covered by
//! the `OwnerProcessOrigin` tests and the live KWin profile.

use tessera_backend_kwin::{KWinIpcError, PeerOrigin};

/// Admits the peer that currently owns `org.kde.KWin` and refuses every other one.
pub struct AdmitOwnerOrigin;

impl PeerOrigin for AdmitOwnerOrigin {
    fn authorize(&self, peer: &str, owner: &str) -> Result<(), KWinIpcError> {
        if peer == owner {
            Ok(())
        } else {
            Err(KWinIpcError::PeerNotOwner {
                peer: peer.to_owned(),
            })
        }
    }
}
