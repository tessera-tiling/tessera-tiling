// SPDX-License-Identifier: GPL-3.0-or-later
//! Executes the shipped `extension.js` under `node` against fake gi modules
//! (`tests/js/session.mjs`, run once) and checks the per-connection epoch/seq, the peer limits and
//! the socket mode. Node is required to run these tests.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

use tessera_backend_gnome::integrity::peers_manifest;
use tessera_backend_gnome::protocol::{
    REASON_CONTROLLER_BUSY, REASON_FOREIGN_PEER, REASON_INVALID_TOKEN,
};

/// The script is one scenario run: it executes once and every test reads its JSON.
static OUT: LazyLock<serde_json::Value> = LazyLock::new(spawn_session);

fn spawn_session() -> serde_json::Value {
    let manifest = crate::support::manifest_dir();
    let extension = manifest.join("extension/extension.js");
    let output = Command::new("node")
        .arg(manifest.join("tests/js/session.mjs"))
        .arg(&extension)
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .env(
            "TESSERA_PEERS_MANIFEST",
            String::from_utf8(peers_manifest(Path::new("/home/fake"))).expect("utf-8 manifest"),
        )
        .output()
        .expect("node is required for the GNOME session contract tests");
    assert!(
        output.status.success(),
        "session.mjs failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("session.mjs prints one JSON document")
}

fn numbers(v: &serde_json::Value) -> Vec<u64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .collect()
}

#[test]
fn epoch_is_strictly_increasing_across_reconnects() {
    let out = &*OUT;
    let sessions = out["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 3);
    let epochs: Vec<u64> = sessions
        .iter()
        .map(|s| s["epoch"].as_u64().unwrap())
        .collect();
    assert!(epochs.windows(2).all(|w| w[0] < w[1]), "epochs {epochs:?}");
    for s in sessions {
        let epoch = s["epoch"].as_u64().unwrap();
        assert!(numbers(&s["event_epochs"]).iter().all(|e| *e == epoch));
    }
}

#[test]
fn seq_restarts_at_one_and_increments_per_connection() {
    let out = &*OUT;
    for s in out["sessions"].as_array().unwrap() {
        assert_eq!(numbers(&s["seqs"]), vec![1, 2]);
    }
}

#[test]
fn at_the_cap_the_oldest_peer_that_has_not_handshaken_makes_room() {
    let out = &*OUT;
    let cap = &out["cap"];
    // 12 silent peers against the cap of 8: the Shell never tracks more than 8, and each
    // newcomer evicts the oldest peer that has not handshaken, so the newest 8 remain.
    assert_eq!(cap["opened"].as_u64().unwrap(), 8, "{cap}");
    assert_eq!(cap["refused"].as_u64().unwrap(), 4, "{cap}");
    assert_eq!(cap["oldest_closed"], true, "{cap}");
    assert_eq!(cap["newest_open"], true, "{cap}");
}

#[test]
fn a_peer_that_never_handshakes_is_dropped_after_the_handshake_deadline() {
    let out = &*OUT;
    let limit = &out["limits"]["handshake_deadline"];
    assert_eq!(limit["alive_before"], true, "{limit}");
    assert_eq!(limit["closed_after"], true, "{limit}");
    let late_timer = &out["limits"]["handshake_deadline_late_timer"];
    assert_eq!(late_timer["closed_by_deadline"], true, "{late_timer}");
    let handshaken = &out["limits"]["handshake_clears_the_deadline"];
    assert_eq!(handshaken["alive"], true, "{handshaken}");
}

#[test]
fn a_controller_is_dropped_after_the_idle_deadline_unless_it_keeps_asking() {
    let out = &*OUT;
    let limit = &out["limits"]["idle_deadline"];
    assert_eq!(limit["alive_at_599"], true, "{limit}");
    assert_eq!(limit["quiet_closed_at_601"], true, "{limit}");
    let chatty = &out["limits"]["idle_deadline_chatty"];
    assert_eq!(chatty["chatty_alive_at_601"], true, "{chatty}");
    assert_eq!(chatty["chatty_closed_later"], true, "{chatty}");
}

#[test]
fn silent_peers_cannot_keep_a_daemon_out() {
    let out = &*OUT;
    let reserved = &out["limits"]["daemon_reserved_slot"];
    assert_eq!(reserved["acked"], true, "{reserved}");
    assert_eq!(reserved["daemon_open"], true, "{reserved}");
    assert_eq!(reserved["oldest_squatter_closed"], true, "{reserved}");
    assert_eq!(
        reserved["open_squatters"].as_u64().unwrap(),
        7,
        "{reserved}"
    );
}

#[test]
fn a_second_peer_that_handshakes_is_refused_explicitly_and_the_controller_is_untouched() {
    let out = &*OUT;
    let second = &out["limits"]["second_controller"];
    assert_eq!(second["daemon_acked"], true, "{second}");
    assert_eq!(second["daemon_open"], true, "{second}");
    assert_eq!(second["intruder_closed"], true, "{second}");
    assert_eq!(
        second["intruder_frames"],
        serde_json::json!([{"type": "refused", "payload": {"reason": REASON_CONTROLLER_BUSY}}]),
        "{second}"
    );
}

#[test]
fn controller_loss_frees_the_slot_for_the_next_peer() {
    let out = &*OUT;
    let freed = &out["limits"]["controller_loss_frees_slot"];
    assert_eq!(freed["intruder_closed"], true, "{freed}");
    assert_eq!(freed["successor_acked"], true, "{freed}");
    assert_eq!(freed["successor_open"], true, "{freed}");
}

#[test]
fn a_peer_that_never_handshook_cannot_act_whatever_token_it_shows() {
    let out = &*OUT;
    let stranger = &out["limits"]["unhandshaken_peer_cannot_act"];
    assert_eq!(
        stranger["stranger_types"],
        serde_json::json!(["refused", "refused"]),
        "{stranger}"
    );
    assert_eq!(stranger["daemon_open"], true, "{stranger}");
}

#[test]
fn every_request_needs_the_token_issued_at_the_handshake() {
    let out = &*OUT;
    let token = &out["limits"]["token"];
    let issued = token["issued"].as_str().unwrap();
    assert_eq!(issued.len(), 32, "128 bits, hex: {token}");
    assert!(issued.bytes().all(|b| b.is_ascii_hexdigit()), "{token}");
    assert_eq!(
        token["right"],
        serde_json::json!([["hotkeys_released", null]]),
        "{token}"
    );
    let invalid = serde_json::json!([["refused", REASON_INVALID_TOKEN]]);
    assert_eq!(token["wrong"], invalid, "{token}");
    assert_eq!(token["missing"], invalid, "{token}");
    assert_eq!(token["open"], true, "{token}");
}

/// The controller must be the Tessera
/// executable, read from `/proc/<pid>/exe` of the peer the socket credentials name.
#[test]
fn a_peer_running_another_executable_is_refused_by_name_and_closed() {
    let out = &*OUT;
    let foreign = &out["foreign"];
    let refused =
        serde_json::json!([{"type": "refused", "payload": {"reason": REASON_FOREIGN_PEER}}]);
    for case in [
        "other_executable",
        "deleted_executable",
        "unreadable_executable",
        "no_pid",
        "unlisted_test_binary",
        "home_executable_without_peers_file",
        "malformed_peers_file",
        "foreign_executable_with_empty_list",
    ] {
        assert_eq!(foreign[case]["frames"], refused, "{case}: {foreign}");
        assert_eq!(foreign[case]["closed"], true, "{case}: {foreign}");
    }
    assert_eq!(
        foreign["slot_after_refusal"]["intruder_closed"], true,
        "{foreign}"
    );
    assert_eq!(
        foreign["slot_after_refusal"]["daemon_acked"], true,
        "{foreign}"
    );
}

#[test]
fn the_installed_and_explicitly_listed_tessera_executables_are_admitted() {
    let out = &*OUT;
    let foreign = &out["foreign"];
    for case in [
        "home_executable",
        "listed_test_binary",
        "system_executable_with_empty_list",
    ] {
        let frames = foreign[case]["frames"].as_array().unwrap();
        assert_eq!(frames.len(), 1, "{case}: {foreign}");
        assert_eq!(frames[0]["type"], "handshake_ack", "{case}: {foreign}");
        assert_eq!(foreign[case]["closed"], false, "{case}: {foreign}");
    }
}

#[test]
fn the_byte_bucket_refills_with_time_but_never_beyond_its_burst() {
    let out = &*OUT;
    let b = &out["limits"]["byte_bucket_caps_at_burst"];
    assert_eq!(b["drained"].as_u64().unwrap(), 2, "{b}");
    assert_eq!(b["after_one_second"].as_u64().unwrap(), 3, "{b}");
    assert_eq!(b["open_after_refill"], true, "{b}");
    assert_eq!(b["answered_after_silence"].as_u64().unwrap(), 2, "{b}");
    assert_eq!(b["closed_after_silence"], true, "{b}");
}

#[test]
fn a_peer_exceeding_the_byte_budget_is_dropped_before_parsing_while_a_moderate_one_is_not() {
    let out = &*OUT;
    let bytes = &out["limits"]["byte_limit"];
    assert_eq!(bytes["big_closed"], true, "{bytes}");
    // Burst of 2 MiB: two 900 KB frames are answered, the third is never parsed.
    assert_eq!(bytes["big_answered"].as_u64().unwrap(), 2, "{bytes}");
    assert_eq!(bytes["steady_open"], true, "{bytes}");
}

#[test]
fn a_peer_flooding_requests_is_dropped_while_a_steady_one_is_not() {
    let out = &*OUT;
    let rate = &out["limits"]["rate_limit"];
    assert_eq!(rate["flood_closed"], true, "{rate}");
    // 400 sent back to back by a peer that never handshook, burst of 256: the rest are never read.
    assert_eq!(rate["flood_answered"].as_u64().unwrap(), 256, "{rate}");
    assert_eq!(rate["steady_open"], true, "{rate}");
}

#[test]
fn socket_is_chmodded_to_0600_and_renamed_to_its_final_path() {
    let out = &*OUT;
    let socket = out["socket_path"].as_str().unwrap();
    let tmp = format!("{socket}.tmp");
    let chmods = out["chmods"].as_array().unwrap();
    assert_eq!(chmods.len(), 1, "{chmods:?}");
    assert_eq!(chmods[0]["path"], tmp.as_str());
    assert_eq!(chmods[0]["mode"].as_u64().unwrap(), 0o600);
    let renames = out["renames"].as_array().unwrap();
    assert_eq!(renames.len(), 1, "{renames:?}");
    assert_eq!(renames[0]["from"], tmp.as_str());
    assert_eq!(renames[0]["to"], socket);
}

/// Runs the shipped `admit` of `transport.js` over `vectors` and returns its verdicts.
fn js_admit(vectors: &[(f64, f64, f64, f64)]) -> Vec<serde_json::Value> {
    let manifest = crate::support::manifest_dir();
    let script = r#"
        const { loadModule } = await import(`file://${process.env.FAKE_GI}`);
        globalThis.__gi = new Proxy({}, { get: () => ({ _promisify() {}, InputStream: { prototype: {} }, OutputStream: { prototype: {} } }) });
        const { admit } = await loadModule(process.env.EXTENSION, 'transport.js');
        console.log(JSON.stringify(JSON.parse(process.env.VECTORS).map(v => admit(...v))));
    "#;
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .env("FAKE_GI", manifest.join("tests/js/fake_gi.mjs"))
        .env("EXTENSION", manifest.join("extension/extension.js"))
        .env("VECTORS", serde_json::to_string(vectors).unwrap())
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .output()
        .expect("node is required for the GNOME admission contract test");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("a JSON array")
}

#[test]
fn the_extension_admit_equals_the_rust_admit_on_burst_refill_and_cap_vectors() {
    use tessera_backend::{BYTES_BURST, Buckets, RATE_BURST, admit};
    // (tokens, byte tokens, elapsed seconds, frame bytes)
    let vectors = [
        (RATE_BURST, BYTES_BURST, 0.0, 100.0),
        (1.0, 100.0, 0.0, 100.0),
        (0.5, BYTES_BURST, 0.0, 1.0),
        (0.0, BYTES_BURST, 0.0, 1.0),
        (0.5, BYTES_BURST, 0.01, 1.0),
        (0.0, 0.0, 1.0, 900_000.0),
        (0.0, 0.0, 1.0, 1_048_577.0),
        (3.0, 10.0, 500.0, BYTES_BURST),
        (2.0, 5.0, 0.25, 5.0),
    ];
    let js = js_admit(&vectors);
    for ((tokens, byte_tokens, elapsed, bytes), got) in vectors.into_iter().zip(js) {
        let want = admit(
            Buckets {
                tokens,
                byte_tokens,
            },
            elapsed,
            bytes,
        )
        .map(|b| (b.tokens, b.byte_tokens));
        // JSON numbers: node prints 255, serde_json prints 255.0; compare as f64.
        let got = got.as_object().map(|o| {
            (
                o["tokens"].as_f64().unwrap(),
                o["byteTokens"].as_f64().unwrap(),
            )
        });
        assert_eq!(got, want, "vector {tokens} {byte_tokens} {elapsed} {bytes}");
    }
}

#[test]
fn the_extension_admits_a_peer_as_the_backend_does() {
    use tessera_backend::limits::{MAX_EXTENSION_CONNECTIONS, PeerAdmission, admit_peer};
    let full = |pending: &[usize]| {
        let mut peers = vec![true; MAX_EXTENSION_CONNECTIONS];
        for &at in pending {
            peers[at] = false;
        }
        peers
    };
    let vectors = [vec![], vec![false; 7], full(&[]), full(&[0, 3]), full(&[5])];
    let manifest = crate::support::manifest_dir();
    let script = r#"
        const { loadModule } = await import(`file://${process.env.FAKE_GI}`);
        globalThis.__gi = new Proxy({}, { get: () => ({ _promisify() {}, InputStream: { prototype: {} }, OutputStream: { prototype: {} } }) });
        const { admitPeer } = await loadModule(process.env.EXTENSION, 'transport.js');
        console.log(JSON.stringify(JSON.parse(process.env.VECTORS).map(v => admitPeer(v, Number(process.env.CAP)))));
    "#;
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .env("FAKE_GI", manifest.join("tests/js/fake_gi.mjs"))
        .env("EXTENSION", manifest.join("extension/extension.js"))
        .env("CAP", MAX_EXTENSION_CONNECTIONS.to_string())
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .env("VECTORS", serde_json::to_string(&vectors).unwrap())
        .output()
        .expect("node is required for the GNOME admission contract test");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let got: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).expect("a JSON array");
    for (peers, got) in vectors.iter().zip(got) {
        let want = match admit_peer(peers) {
            PeerAdmission::Accept => serde_json::json!(-1),
            PeerAdmission::Evict(at) => serde_json::json!(at),
            PeerAdmission::Refuse => serde_json::Value::Null,
        };
        assert_eq!(got, want, "{peers:?}");
    }
}
