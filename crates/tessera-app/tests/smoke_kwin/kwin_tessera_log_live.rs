// SPDX-License-Identifier: GPL-3.0-or-later
//! Against the real compositor: the `tessera` binary runs in the headless `kwin_wayland`
//! session with `TESSERA_LANG=pt-BR`, a process that is not KWin sends a `Hello` to the endpoint
//! the daemon serves, and the daemon's own log (stderr, read back from a file) carries the refusal
//! as the Portuguese catalog sentence with the stranger's bus name and the typed cause.
//! the `kwin-wayland` live session runs `<this test binary>`; outside that profile it reports UNRUN.

use std::process::Stdio;
use std::time::{Duration, Instant};

use tessera_backend_kwin::protocol::{
    BUS_NAME, CommandKind, HelloRequest, KWinReply, OBJECT_PATH, PROTOCOL_VERSION, SCRIPT_PLUGIN_ID,
};
use tessera_backend_kwin::service::PEER_UNVERIFIED;

#[allow(unused_imports)]
use crate::common;
use crate::live_harness::{Controller, tessera};
use common::test_env;

/// A `Hello` from `connection`, as one blocking call: what the script's `callDBus` does. `None`
/// while the daemon has not claimed the endpoint yet.
fn hello_from(connection: &zbus::Connection) -> Option<KWinReply> {
    let request = HelloRequest {
        protocol_version: PROTOCOL_VERSION,
        script_plugin_id: SCRIPT_PLUGIN_ID.to_owned(),
        supported_operations: CommandKind::ALL
            .into_iter()
            .map(|kind| kind.wire_name().to_owned())
            .collect(),
    };
    let frame = serde_json::to_string(&request).expect("a Hello serializes");
    let reply = futures_lite::future::block_on(connection.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some("app.tesseratiling.Tessera.KWin1"),
        "Hello",
        &frame,
    ))
    .ok()?;
    let body: String = reply.body().deserialize().expect("a reply is one string");
    Some(serde_json::from_str(&body).expect("a reply is a KWinReply"))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_daemon_logs_a_strangers_refused_hello_in_portuguese_under_the_real_kwin() {
    if !test_env::require_profile("kwin_tessera_log_live", &["kwin-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch directory");
    let log_path = dir.path().join("tessera.log");
    let log = std::fs::File::create(&log_path).expect("the log file");
    // The container's XDG_DATA_HOME stays: it holds the shipped KWin script KWin loaded.
    let _controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &dir.path().join("config"),
        )
        .args(["--autostart", "--tiling-enabled"])
        .env("TESSERA_LANG", "pt-BR")
        // The shared harness `tessera()` presents a GNOME session; this test runs under KWin.
        .env("XDG_CURRENT_DESKTOP", "KDE")
        .stdout(Stdio::from(log.try_clone().expect("the log handle")))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );

    let stranger = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .method_timeout(Duration::from_secs(10))
            .build(),
    )
    .expect("the stranger reaches the session bus");
    let peer = stranger
        .unique_name()
        .expect("a bus connection has a unique name")
        .to_string();

    let deadline = Instant::now() + Duration::from_secs(60);
    let reply = loop {
        if let Some(reply) = hello_from(&stranger) {
            break reply;
        }
        assert!(
            Instant::now() < deadline,
            "the daemon never served the KWin endpoint\n--- tessera log ---\n{}",
            std::fs::read_to_string(&log_path).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(500));
    };
    let KWinReply::Refused { reason } = reply else {
        panic!("the stranger's Hello must be refused, got {reply:?}");
    };
    let detail = reason
        .strip_prefix(&format!("{PEER_UNVERIFIED}: "))
        .unwrap_or_else(|| panic!("unexpected refusal: {reason}"));

    let expected = tessera_i18n::Localizer::with_locale("pt-BR").text_with_pairs(
        "log-warning-kwin-hello-unverified",
        &[("peer", peer.clone()), ("detail", detail.to_owned())],
    );
    assert!(
        !expected.starts_with("log-warning-"),
        "the catalog must carry the sentence: {expected}"
    );
    let written = std::fs::read_to_string(&log_path).expect("the log is readable");
    eprintln!("--- tessera log ---\n{written}");
    assert!(
        written.contains(&expected),
        "the daemon log must carry {expected:?}\n--- tessera log ---\n{written}"
    );
}
