// SPDX-License-Identifier: GPL-3.0-or-later
//! Against the shipped `main.js` in a real headless `kwin_wayland --virtual`, the daemon is
//! stopped and started again while the KWin script stays loaded: the script's own `Hello` retry
//! (no window event) re-establishes the session within the daemon's grace, and the open windows
//! are re-reported, so the restarted daemon re-adopts them. The compositor is never replaced, so
//! this shares the first compositor with the other live tests and must not run after
//! `wayland_restart`. Outside that profile it reports UNRUN.

use std::thread;
use std::time::{Duration, Instant};

use tessera_backend_kwin::Timeouts;
use tessera_backend_kwin::protocol::LIVENESS_MS;

use crate::kwin_live;
use crate::test_env;

use kwin_live::{Client, Kind, Start, await_hello, serving, wait_for};

/// The daemon's `Hello` grace (`HELLO_GRACE`, `crates/tessera-app/src/platform/linux.rs`): a
/// restarted daemon waits this long for the script's `Hello` before giving up.
const HELLO_GRACE: Duration = Duration::from_secs(10);

/// The outage outlasts the script's session watch (`LIVENESS_MS`, 30 s in the shipped `main.js`)
/// so the parked `Poll` chain is certainly dead and `Hello` retries are already running: a failed
/// retry re-arms after the 5 s backoff, so the next `Hello` lands within the grace below.
const OUTAGE: Duration = Duration::from_millis(LIVENESS_MS + 5_000);

/// The daemon stops and restarts while the script stays loaded. The retry `Hello` reconnects to
/// the restarted daemon within the grace, and the windows of the former session are reported
/// again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_daemon_reconnects_and_re_adopts_the_open_windows() {
    if !test_env::require_profile("wayland_daemon_restart", &["kwin-wayland"]) {
        return;
    }
    // The task record: KWin and Plasma versions and the session type of the evidence session.
    for cmd in ["kwin_wayland", "plasmashell"] {
        if let Ok(out) = std::process::Command::new(cmd).arg("--version").output() {
            eprintln!(
                "{} --version: {}",
                cmd,
                String::from_utf8_lossy(&out.stdout).trim()
            );
        }
    }
    eprintln!(
        "session: XDG_SESSION_TYPE={:?} WAYLAND_DISPLAY={:?}",
        std::env::var("XDG_SESSION_TYPE"),
        std::env::var("WAYLAND_DISPLAY")
    );
    let dir = tempfile::tempdir().unwrap();
    let (client, service) = serving(Timeouts::default());
    let mut windows = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-daemon-restart",
    )];
    await_hello(&client, dir.path(), &mut windows);
    let former = client.epoch();
    assert_ne!(former, 0);
    let before = wait_for("the open windows in the inventory", || {
        let snapshot = client.fetch_snapshot().ok()?;
        (snapshot.windows.len() >= windows.len()).then(|| {
            snapshot
                .windows
                .iter()
                .map(|w| w.window)
                .collect::<Vec<_>>()
        })
    });

    // The daemon stops: its connection closes as a process exit closes it, so the bus releases
    // `app.tesseratiling.Tessera.KWin` and fails the parked `Poll` now, while the script stays
    // loaded and gets no window event. The retry `Hello` then runs on the backoff. A dropped
    // connection would live on until the parked `Poll` is answered (up to `Timeouts::poll`),
    // and the script would re-poll and watch for `LIVENESS_MS` from then on.
    futures_lite::future::block_on(service.close()).expect("close the daemon's connection");
    drop(client);
    thread::sleep(OUTAGE);

    // A restarted daemon: it never takes the name over, and the retry `Hello` is a new session
    // (the epoch counter is the restarted daemon's own, so the session is proven by the windows
    // it re-reports, not by the epoch number).
    let (client, _service) = serving(Timeouts::default());
    let started = Instant::now();
    wait_for("the script's retry Hello", || {
        client.is_connected().then_some(())
    });
    assert!(
        started.elapsed() <= HELLO_GRACE,
        "the retry Hello took {:?}, past the {:?} grace",
        started.elapsed(),
        HELLO_GRACE
    );
    assert_ne!(client.epoch(), 0);

    // The windows of the former session are reported again: the daemon re-adopts them.
    let epoch = client.epoch();
    let after = client
        .fetch_snapshot()
        .expect("a snapshot from the restarted daemon");
    let after: Vec<_> = after.windows.iter().map(|w| w.window).collect();
    eprintln!(
        "EVIDENCE retry Hello after {:?}; windows before={before:?} after={after:?}",
        started.elapsed()
    );
    for id in &before {
        assert!(
            after.contains(id),
            "window {id:?} must be re-reported after the restart"
        );
    }
    assert_eq!(client.epoch(), epoch);
}
