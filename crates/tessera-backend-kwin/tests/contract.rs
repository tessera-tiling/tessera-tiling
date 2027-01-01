// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Contract tests for the KWin script IPC over a real D-Bus: the daemon serves
//! `app.tesseratiling.Tessera.KWin` and a fake script drives it the way KWin's `callDBus` would.
//!
//! The tests claim the well-known name on the session bus, so they run only inside the private
//! bus of the `all` live session.

#[path = "support/test_env.rs"]
mod test_env;

#[path = "support/origin.rs"]
mod origin;

#[path = "support/fake_script.rs"]
mod fake_script;

#[path = "kwin_contracts/events.rs"]
mod events;
#[path = "kwin_contracts/geometry.rs"]
mod geometry;
#[path = "kwin_contracts/handshake.rs"]
mod handshake;
#[path = "kwin_contracts/hotkeys.rs"]
mod hotkeys;
#[path = "kwin_contracts/lost_bus.rs"]
mod lost_bus;
#[path = "kwin_contracts/operations.rs"]
mod operations;
#[path = "kwin_contracts/probe.rs"]
mod probe;
#[path = "kwin_contracts/snapshot.rs"]
mod snapshot;

use crate::fake_script::{Script, answer, page, window};
use crate::origin::AdmitOwnerOrigin;
use std::sync::Arc;
use tessera_backend::operation::OperationResult;
use tessera_backend_kwin::protocol::{KWinEvent, KWinReply, KWinResponse, OperationReply};
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};

/// The reason of a refusal; any other reply fails the test.
pub(crate) fn refused(reply: KWinReply) -> String {
    match reply {
        KWinReply::Refused { reason } => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// An adapter whose serving client admits the compositor connection: for the protocol
/// contracts, which need a session to talk to. The production gate is tested on its own.
pub(crate) fn admitting_adapter() -> KWinWaylandAdapter {
    KWinWaylandAdapter::with_client(Arc::new(KWinIpcClient::with_origin(
        Timeouts::default(),
        Arc::new(AdmitOwnerOrigin),
    )))
}

pub(crate) fn outcome(result: OperationReply) -> KWinResponse {
    KWinResponse::OperationOutcome(result)
}

pub(crate) fn appeared(seq: u64, epoch: u64, window_id: u64) -> KWinEvent {
    KWinEvent::WindowAppeared {
        seq,
        epoch,
        window_id,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
    }
}

/// The value of an `Applied` result; any other result is `None`.
pub(crate) fn applied<T: Copy>(result: &OperationResult<T>) -> Option<T> {
    result
        .is_applied()
        .then(|| result.observed().copied())
        .flatten()
}

/// One snapshot of the current session: what a `Hello` demands before any mutation.
pub(crate) fn resync(client: &KWinIpcClient, script: &Script, epoch: u64) {
    let thread = answer(script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    client.fetch_snapshot().expect("a snapshot of the session");
    thread.join().expect("the script thread ends");
}

/// The identity of the output the script calls `name`: the connector, never the positional wire id.
pub(crate) fn connector(name: &str) -> tessera_backend::facets::OutputId {
    tessera_backend::facets::OutputId::from_stable_key(name)
}

#[test]
#[ignore = "requires a private D-Bus session"]
fn private_bus_refuses_occupied_names() {
    use std::{env, process::Command};
    use tessera_backend_kwin::protocol::{BUS_NAME, KWIN_NAME};
    use tessera_backend_test_support::live_session::{EXIT_UNRUN, skip_line};

    test_env::private_session_bus(env!("CARGO_CRATE_NAME"));
    let claim = || {
        let client = KWinIpcClient::with_timeouts(fake_script::QUICK);
        fake_script::claim_bus(|builder| client.serve(builder))
    };
    if let Ok(peer) = env::var("TESSERA_TEST_COLLISION") {
        if peer == "script" {
            let _second = crate::fake_script::connect_script();
        } else {
            let _second = claim();
        }
        panic!("a second {peer} claimed the same name");
    }
    let _script = crate::fake_script::connect_script();
    let _daemon = claim();
    for (peer, name) in [("script", KWIN_NAME), ("daemon", BUS_NAME)] {
        let output = Command::new(env::current_exe().expect("contract binary"))
            .args(env::args_os().skip(1))
            .env("TESSERA_TEST_COLLISION", peer)
            .output()
            .expect("second claimant");
        assert_eq!(output.status.code(), Some(EXIT_UNRUN), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        let line = skip_line(
            "KWin",
            &format!("{name} already taken (needs private D-Bus)"),
        );
        assert!(error.contains(&line), "{error}");
    }
}
