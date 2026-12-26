// SPDX-License-Identifier: GPL-3.0-or-later
//! Hello handshake, owner verification and session ownership contracts.

use crate::fake_script::{Daemon, QUICK, Script};
use crate::{appeared, refused};
use std::sync::Arc;
use std::time::Duration;
use tessera_backend::registry::BackendFactory;
use tessera_backend::registry::UnavailableReason;
use tessera_backend_bridge::MAX_FRAME_BYTES;
use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::protocol::{
    BUS_NAME, HelloAck, KWIN_NAME, KWinPush, KWinReply, KWinResponse, PROTOCOL_VERSION,
    SCRIPT_PLUGIN_ID,
};
use tessera_backend_kwin::service::PEER_UNVERIFIED;
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};

#[test]
fn the_default_timeouts_are_the_shared_timing_budgets() {
    let timeouts = Timeouts::default();
    assert_eq!(timeouts.poll, tessera_backend::timing::SCRIPT_POLL_WAIT);
    assert_eq!(timeouts.liveness, tessera_backend::timing::SESSION_LIVENESS);
    assert_eq!(
        timeouts.command,
        tessera_backend::timing::BACKEND_CALL_TIMEOUT
    );
    assert_eq!(
        timeouts.snapshot_walk,
        tessera_backend::timing::SNAPSHOT_WALK_LIMIT
    );
}

/// Whether a refusal is the typed "this peer is not proven to be KWin" reason.
fn unverified(reply: KWinReply) -> String {
    let reason = refused(reply);
    assert!(
        reason.starts_with(PEER_UNVERIFIED),
        "expected the unverified-peer refusal, got {reason}"
    );
    reason
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hello_opens_an_epoch_and_a_poll_without_a_command_answers_idle() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    assert!(!daemon.client.is_connected());
    assert_eq!(daemon.client.epoch(), 0);
    assert!(refused(script.poll(1)).contains("no session"));

    assert_eq!(
        script.hello(),
        KWinReply::HelloAck(HelloAck {
            protocol_version: PROTOCOL_VERSION,
            session_epoch: 1
        })
    );
    assert!(daemon.client.is_connected());
    assert_eq!(daemon.client.epoch(), 1);
    assert_eq!(script.poll(1), KWinReply::Idle);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_production_gate_refuses_even_the_compositor_connection() {
    let Some(daemon) = Daemon::start_unverifiable(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    unverified(script.hello());
    assert!(!daemon.client.is_connected());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_incompatible_or_malformed_hello_is_refused_in_band_and_opens_no_session() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.open();
    assert!(daemon.client.is_connected());

    let wrong_version = script.hello_as(PROTOCOL_VERSION + 1, SCRIPT_PLUGIN_ID);
    assert!(refused(wrong_version).contains("incompatible"));
    assert!(
        !daemon.client.is_connected(),
        "an incompatible peer must not keep the session it replaces"
    );
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    let probe = adapter.probe();
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::IntegrationIncompatible {
            kind: tessera_backend::IntegrationKind::CompositorScript,
            detail: format!(
                "protocol {} plugin {SCRIPT_PLUGIN_ID}",
                PROTOCOL_VERSION + 1
            ),
        })
    );
    let wrong_plugin = script.hello_as(PROTOCOL_VERSION, "someone-else");
    assert!(refused(wrong_plugin).contains("incompatible"));
    assert!(refused(script.call("Hello", "{not json")).contains("malformed"));
    let unknown_field = serde_json::json!({
        "protocol_version": PROTOCOL_VERSION,
        "script_plugin_id": SCRIPT_PLUGIN_ID,
        "supported_operations": [],
        "eval": "1",
    });
    assert!(refused(script.call("Hello", &unknown_field.to_string())).contains("malformed"));
    let oversized = " ".repeat(MAX_FRAME_BYTES + 1);
    assert!(refused(script.call("Hello", &oversized)).contains("too large"));
    assert!(!daemon.client.is_connected());
}

/// A script newer than the daemon (its Hello carries a field this daemon does not know) is
/// installed and running: the probe must say "incompatible", never "absent". Only the owner of
/// the compositor name may write that diagnosis; the earlier `Hello`s of the test above cannot
/// show this, because their refusals already left `Incompatible` behind.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_hello_with_an_unknown_field_is_diagnosed_incompatible_and_only_when_the_owner_sent_it() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    let hello = serde_json::json!({
        "protocol_version": PROTOCOL_VERSION,
        "script_plugin_id": SCRIPT_PLUGIN_ID,
        "supported_operations": [],
        "eval": "1",
    })
    .to_string();

    let intruder = Script::stranger();
    assert!(unverified(intruder.call("Hello", &hello)).contains(KWIN_NAME));
    // A non-owner's refusal leaves the status untouched.
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript
        })
    ));

    assert!(refused(script.call("Hello", &hello)).contains("malformed"));
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::IntegrationIncompatible { kind: tessera_backend::IntegrationKind::CompositorScript, detail }) if detail.contains("malformed")
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_bus_peer_that_did_not_open_the_session_cannot_poll_or_push_into_it() {
    let Some(_daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    // A second connection has its own unique bus name, hence is another peer.
    let intruder = Script::stranger();

    assert!(refused(intruder.poll(epoch)).contains("unauthorized peer"));
    let forged = KWinPush::Response {
        epoch,
        response: KWinResponse::Refused {
            reason: "forged".to_owned(),
        },
    };
    assert!(refused(intruder.push(&forged)).contains("unauthorized peer"));
    // The session owner is unaffected.
    assert_eq!(script.poll(epoch), KWinReply::Idle);
}

/// A stranger's `Poll` or `Push` while the opener still owns `org.kde.KWin` is refused and
/// closes nothing: the session keeps its epoch, stays connected, and keeps what the opener
/// already pushed (a close would drop the queued event and refuse the opener's next call).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_strangers_poll_or_push_does_not_close_the_live_session() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let compositor = crate::fake_script::connect_script();
    let epoch = compositor.open();
    assert_eq!(
        compositor.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    let stranger = Script::stranger();

    assert!(refused(stranger.poll(epoch)).contains("unauthorized peer"));
    assert!(
        refused(stranger.push(&KWinPush::Event(appeared(2, epoch, 9))))
            .contains("unauthorized peer")
    );
    assert!(refused(stranger.poll(epoch + 1)).contains("unauthorized peer"));

    assert!(daemon.client.is_connected(), "the session stayed open");
    assert_eq!(daemon.client.epoch(), epoch);
    assert_eq!(daemon.client.drain_events(), [appeared(1, epoch, 7)]);
    assert_eq!(compositor.poll(epoch), KWinReply::Idle);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_hello_from_another_peer_is_refused_while_the_session_is_alive() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let owner = crate::fake_script::connect_script();
    let epoch = owner.open();
    let intruder = Script::stranger();

    assert!(unverified(intruder.hello()).contains(KWIN_NAME));
    // The owner keeps its session and its epoch.
    assert_eq!(daemon.client.epoch(), epoch);
    assert_eq!(owner.poll(epoch), KWinReply::Idle);
    // The same peer may say Hello again (script reload inside one KWin).
    assert_eq!(owner.open(), epoch + 1);
}

/// The caller must own `org.kde.KWin`: any other same-user connection is refused with the
/// typed reason and opens no session, so it can never be mistaken for the compositor. A
/// non-owner's refused Hello is not recorded as the status: the probe still says the script is
/// absent, since any bus peer could otherwise relabel it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn only_the_owner_of_the_compositor_name_may_open_a_session() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let stranger = Script::stranger();
    let refused_hello = unverified(stranger.hello());
    assert!(refused_hello.contains(KWIN_NAME));
    assert_eq!(daemon.client.epoch(), 0, "a refused Hello opens no epoch");
    assert!(!daemon.client.is_connected());
    assert_eq!(
        KWinWaylandAdapter::with_client(Arc::clone(&daemon.client))
            .probe()
            .reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript
        })
    );

    let compositor = crate::fake_script::connect_script();
    assert!(!daemon.client.is_connected());
    let epoch = compositor.open();
    // The refusal before the compositor spoke changes nothing after it did.
    assert!(
        KWinWaylandAdapter::with_client(Arc::clone(&daemon.client))
            .probe()
            .is_available()
    );
    assert_eq!(compositor.poll(epoch), KWinReply::Idle);
    assert_eq!(
        compositor.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    assert!(unverified(stranger.hello()).contains(KWIN_NAME));
    assert_eq!(daemon.client.epoch(), epoch);
    assert_eq!(daemon.client.drain_events(), [appeared(1, epoch, 7)]);
}

/// A KWin restart: the new owner's `Hello` is refused while the former compositor's session is
/// live, and admitted once that session has been silent past the liveness window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_compositor_waits_out_the_liveness_of_the_former_session() {
    let timeouts = Timeouts {
        liveness: Duration::from_millis(500),
        ..QUICK
    };
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(timeouts, clock.clone()) else {
        return;
    };
    let former = crate::fake_script::connect_script();
    let epoch = former.open();
    // The restart: the former compositor is gone and another connection owns the name.
    drop(former);
    let restarted = crate::fake_script::connect_script();
    let third = Script::stranger();
    assert!(refused(restarted.hello()).contains("unauthorized peer"));
    // A stranger's Hello during the live window is refused and touches nothing either.
    assert!(unverified(third.hello()).contains(KWIN_NAME));
    assert_eq!(daemon.client.epoch(), epoch);
    assert!(daemon.client.is_connected());

    clock.advance(Duration::from_millis(501));
    assert_eq!(restarted.open(), epoch + 1);
    assert!(daemon.client.is_connected());
    assert_eq!(
        restarted.push(&KWinPush::Event(appeared(1, epoch + 1, 7))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(1, epoch + 1, 7)]);
}

/// After a restart the new owner's `Poll` or `Push` (it has not said `Hello`) is refused and
/// closes nothing: only a `Hello` after the liveness window may replace the former session.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_compositors_poll_or_push_does_not_close_the_former_live_session() {
    let timeouts = Timeouts {
        liveness: Duration::from_millis(500),
        ..QUICK
    };
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(timeouts, clock.clone()) else {
        return;
    };
    let former = crate::fake_script::connect_script();
    let epoch = former.open();
    drop(former);
    let restarted = crate::fake_script::connect_script();

    assert!(refused(restarted.poll(epoch)).contains("unauthorized peer"));
    let forged = KWinPush::Event(appeared(1, epoch, 7));
    assert!(refused(restarted.push(&forged)).contains("unauthorized peer"));
    assert!(daemon.client.is_connected(), "the session stayed open");
    assert_eq!(daemon.client.epoch(), epoch);
    // The liveness wait is not skipped: an early Hello is still refused.
    assert!(refused(restarted.hello()).contains("unauthorized peer"));
    assert_eq!(daemon.client.epoch(), epoch);

    clock.advance(Duration::from_millis(501));
    assert_eq!(restarted.open(), epoch + 1);
}

/// The verified owner keeps the association across `Hello`, `Poll` and `Push` even while
/// other same-user peers try to join.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_owner_of_the_compositor_name_keeps_its_association_across_every_call() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let compositor = crate::fake_script::connect_script();
    let epoch = compositor.open();
    let stranger = Script::stranger();
    assert!(refused(stranger.poll(epoch)).contains("unauthorized peer"));
    assert!(unverified(stranger.hello()).contains(KWIN_NAME));
    assert!(
        refused(stranger.push(&KWinPush::Event(appeared(1, epoch, 9))))
            .contains("unauthorized peer")
    );

    assert_eq!(compositor.poll(epoch), KWinReply::Idle);
    assert_eq!(
        compositor.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(1, epoch, 7)]);
    assert_eq!(compositor.open(), epoch + 1);
    assert_eq!(compositor.poll(epoch + 1), KWinReply::Idle);
    assert_eq!(
        compositor.push(&KWinPush::Event(appeared(1, epoch + 1, 8))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(1, epoch + 1, 8)]);
    assert!(unverified(stranger.hello()).contains(KWIN_NAME));
    assert_eq!(daemon.client.epoch(), epoch + 1);
}

/// An expired session is not a free seat: only the verified owner of the compositor name may open
/// the next one. A stranger is refused after the liveness window exactly as while the session was
/// alive; the compositor that took the name over is accepted without waiting any further.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_expired_session_is_taken_over_only_by_the_new_owner_of_the_compositor_name() {
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(
        Timeouts {
            liveness: Duration::from_millis(150),
            ..QUICK
        },
        clock.clone(),
    ) else {
        return;
    };
    let former = crate::fake_script::connect_script();
    let epoch = former.open();
    let stranger = Script::stranger();

    clock.advance(Duration::from_millis(151));
    assert!(!daemon.client.is_connected(), "the silent script expired");
    assert!(unverified(stranger.hello()).contains(KWIN_NAME));
    assert!(
        !daemon.client.is_connected(),
        "a refused Hello opens nothing"
    );
    assert_eq!(daemon.client.epoch(), epoch);

    drop(former);
    let restarted = crate::fake_script::connect_script();
    assert_eq!(restarted.open(), epoch + 1);
    assert!(daemon.client.is_connected());
}

/// A process that already owns the service name is reported as such, not as a generic bus
/// failure: the script would talk to it instead of the daemon.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn serving_a_name_another_peer_owns_is_reported_as_name_taken() {
    let Some(_squatter) = Daemon::start(QUICK) else {
        return;
    };
    let latecomer = KWinIpcClient::with_timeouts(QUICK);
    let error = latecomer
        .serve(zbus::connection::Builder::session())
        .expect_err("the name is taken");
    assert_eq!(error, KWinIpcError::NameTaken);
}

/// The running daemon does not let a peer take the name over with `ReplaceExisting`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_peer_cannot_replace_the_daemon_as_owner_of_the_service_name() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let thief = futures_lite::future::block_on(async {
        let connection = zbus::Connection::session().await.expect("a bus connection");
        connection
            .request_name_with_flags(
                BUS_NAME,
                zbus::fdo::RequestNameFlags::REPLACE_EXISTING
                    | zbus::fdo::RequestNameFlags::DO_NOT_QUEUE,
            )
            .await
    });
    assert!(matches!(thief, Err(zbus::Error::NameTaken)), "{thief:?}");
    // The daemon still answers: the script's Hello reaches it.
    let script = crate::fake_script::connect_script();
    assert_eq!(script.open(), daemon.client.epoch());
}
