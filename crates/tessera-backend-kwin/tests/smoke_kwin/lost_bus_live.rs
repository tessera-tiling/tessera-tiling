// SPDX-License-Identifier: GPL-3.0-or-later
//! The bus connection of the daemon ends under the shipped `main.js` in a real `kwin_wayland`,
//! while both keep running: the driver serves the endpoint again, the script's own `Hello` retry
//! opens a session on it, and a window is moved in that session. Outside that profile it reports
//! UNRUN.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tessera_backend::operation::{OperationId, OperationResult};
use tessera_backend::registry::SessionDriver;
use tessera_backend::timing::{HELLO_BACKOFF_MAX, SESSION_LIVENESS};
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::{KWinSessionDriver, Timeouts};
use tessera_core::geometry::Rect;

use crate::kwin_live::{Client, Kind, Start, await_hello, serving, wait_for};
use crate::test_env;

/// The script notices the loss within its session watch and then retries at most this far apart.
const RETURN: Duration = SESSION_LIVENESS
    .saturating_add(HELLO_BACKOFF_MAX)
    .saturating_add(Duration::from_secs(10));

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_is_moved_again_after_the_bus_connection_was_lost() {
    if !test_env::require_profile("lost_bus_live", &["kwin-wayland"]) {
        return;
    }
    const TITLE: &str = "tessera-lost-bus";
    let dir = tempfile::tempdir().unwrap();
    let (client, service) = serving(Timeouts::default());
    let mut windows = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        TITLE,
    )];
    await_hello(&client, dir.path(), &mut windows);
    let former = client.epoch();
    let driver = KWinSessionDriver::new(Arc::clone(&client));
    let listed = || {
        let snapshot = client.fetch_snapshot().ok()?;
        let titled = |window| {
            client
                .window_metadata(window)
                .is_some_and(|metadata| metadata.title == TITLE)
        };
        snapshot.windows.into_iter().find(|w| titled(w.window))
    };
    wait_for("the window in the inventory", listed);

    futures_lite::future::block_on(service.close()).expect("close the daemon's connection");
    let lost = Instant::now();
    assert!(!client.is_connected());
    let mut served = None;
    while !client.is_connected() {
        assert!(lost.elapsed() < RETURN, "no Hello on the new connection");
        driver.tick().expect("a loss never fails the tick");
        if served.is_none() && driver.next_deadline().is_none() {
            served = Some(lost.elapsed());
        }
        thread::sleep(Duration::from_millis(50));
    }
    eprintln!(
        "EVIDENCE endpoint served again after {served:?}; script back after {:?}",
        lost.elapsed()
    );
    assert_ne!(client.epoch(), former);

    let window = wait_for("the window in the new session", listed);
    let frame = window.frame;
    let target = Rect::new(
        frame.x() + 40,
        frame.y() + 30,
        frame.width(),
        frame.height(),
    )
    .unwrap();
    let moved = submit_and_observe_geometry(
        &mut transport(&client),
        client.epoch(),
        OperationId(1),
        window.window,
        target,
    )
    .expect("the move is sent");
    assert!(
        matches!(&moved, OperationResult::Applied { observed, .. } if observed.effective == target),
        "{moved:?}"
    );
    client.leave();
}
