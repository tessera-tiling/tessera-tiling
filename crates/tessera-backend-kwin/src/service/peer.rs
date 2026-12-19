// SPDX-License-Identifier: GPL-3.0-or-later
//! Peer checks: who sent a call, whether the compositor owns the bus name, and the refusals.

use super::*;

/// The owner of `org.kde.KWin` as the bus reported it, with the epoch observed before the
/// query began: a query that raced a session change is stale and must not be used.
#[derive(Clone, Debug)]
pub(crate) struct OwnerAnswer {
    pub(crate) owner: Result<Option<String>, KWinIpcError>,
    pub(crate) observed_epoch: u64,
}

impl OwnerAnswer {
    pub(crate) fn new(owner: Result<Option<String>, KWinIpcError>, observed_epoch: u64) -> Self {
        Self {
            owner,
            observed_epoch,
        }
    }
}

/// Whether `peer` may hold the session, decided by the origin verifier.
///
/// The verifier sees the bus-stamped sender and the current owner of `org.kde.KWin`; it
/// decides whether that is proof enough of the compositor's identity. A failed owner
/// query refuses, and a query that raced a session change is stale and refuses.
///
/// This only authorizes the caller and never touches the session: whether the owner moved
/// away from the session's opener is not for a `Poll` or `Push` to act on (a stranger's call
/// would close the opener's live session). Only a `Hello` replaces a session, and only once
/// it has been silent past the liveness window.
///
/// When nobody owns the compositor name, no caller can be the compositor.
pub(super) fn verify_peer(
    state: &State,
    answer: OwnerAnswer,
    authorization: Result<(), KWinIpcError>,
) -> Result<(), KWinIpcError> {
    let owner = answer.owner?;
    if answer.observed_epoch != state.epoch {
        return Err(KWinIpcError::StaleOwnerQuery);
    }
    if owner.is_none() {
        return Err(KWinIpcError::NoOwner);
    };
    authorization
}

/// The session an authorized `Poll` or `Push` from `peer` belongs to. A session opened by
/// another peer (a restarted compositor that has not said `Hello` yet) is not the caller's:
/// it is left untouched until a `Hello` after its liveness window replaces it.
pub(super) fn session_of(state: &State, peer: &str) -> Result<Arc<Session>, KWinReply> {
    match &state.session {
        None => Err(refused("no session: send Hello first")),
        Some(session) if session.peer != peer => Err(refused(UNAUTHORIZED_PEER)),
        Some(session) => Ok(Arc::clone(session)),
    }
}

/// The origin verdict for `peer` against the answer's owner. It may block on a bus round trip,
/// so callers run it before taking the state lock; a missing owner or failed query is refused by
/// [`verify_peer`] regardless of this verdict.
pub(super) fn authorize_owner(
    answer: &OwnerAnswer,
    peer: &str,
    origin: &dyn PeerOrigin,
) -> Result<(), KWinIpcError> {
    match &answer.owner {
        Ok(Some(owner)) => origin.authorize(peer, owner),
        _ => Ok(()),
    }
}

pub(super) fn unverified(detail: &str) -> KWinReply {
    refused(format!("{PEER_UNVERIFIED}: {detail}"))
}

pub(super) fn refused(reason: impl Into<String>) -> KWinReply {
    KWinReply::Refused {
        reason: reason.into(),
    }
}

/// Unique bus name of the caller; the bus stamps it, so the peer cannot forge it.
pub(super) fn sender(header: &zbus::message::Header<'_>) -> Option<String> {
    header.sender().map(ToString::to_string)
}

/// Current unique-name owner of `org.kde.KWin` on this bus: `Ok(None)` when nobody owns it, `Err`
/// (the cause) when the bus could not be asked. KWin's scripting `callDBus` goes out on KWin's own
/// session-bus connection, the one that owns the name, so the owner's unique name is the only
/// sender that may speak for the script; equal unique names mean equal credentials, so no
/// `GetConnectionCredentials` comparison is needed.
pub(super) async fn compositor_owner(
    connection: &zbus::Connection,
) -> Result<Option<String>, KWinIpcError> {
    let query_failed = |error: &dyn std::fmt::Display| KWinIpcError::OwnerQuery(error.to_string());
    let bus = zbus::fdo::DBusProxy::new(connection)
        .await
        .map_err(|error| query_failed(&error))?;
    let name = zbus::names::BusName::try_from(KWIN_NAME).map_err(|error| query_failed(&error))?;
    match bus.get_name_owner(name).await {
        Ok(owner) => Ok(Some(owner.to_string())),
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => Ok(None),
        Err(error) => Err(query_failed(&error)),
    }
}
