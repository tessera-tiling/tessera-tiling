// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The picker facet against the real KWin selector: a click through KWin's EIS endpoint names the
//! window under it. Needs the `kwin-wayland` live session.

use std::sync::Arc;
use std::time::Duration;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_kwin::fake_script::transport;

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{BackendEvent, BackendFactory};
use tessera_backend_kwin::KWinWaylandAdapter;
use tessera_backend_test_support::pointer::Pointer;
use tessera_core::layout::WindowId;

use crate::kwin_live::{Client, Kind, Start, await_hello, clear_desktop, serving, wait_for};
use crate::test_env;
use tessera_backend_test_support::pick::picks;

/// Against the real headless `kwin_wayland` and the shipped script: a click delivered through
/// KWin's EIS endpoint into the real click selector names the window under it with the id the
/// snapshot uses, and a click on no window cancels.
/// the `kwin-wayland` live session runs `<compiled smoke_kwin test binary>`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_real_click_in_kwins_selector_picks_the_window_under_it() {
    if !test_env::require_profile("window_pick", &["kwin-wayland"]) {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (client, _service) = serving(tessera_backend_kwin::Timeouts::default());
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-pick-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    clients.push(Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-pick-b",
    ));
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&client));
    let driver = adapter.open(&adapter.probe()).expect("an open session");

    let titled = |title: &str| {
        wait_for("both windows in the inventory", || {
            let snapshot = driver.snapshot().ok()?;
            snapshot.windows.iter().map(|w| w.window).find(|id| {
                client
                    .window_metadata(*id)
                    .is_some_and(|m| m.title == title)
            })
        })
    };
    let (first, second) = (titled("tessera-pick-a"), titled("tessera-pick-b"));
    clear_desktop(&client, &[first, second]);
    // Apart from each other, so the click lands on exactly one of them.
    let apart = |window: WindowId, x: i32, y: i32| {
        let target = tessera_core::geometry::Rect::new(x, y, 500, 400).expect("a rectangle");
        submit_and_observe_geometry(
            &mut transport(&client),
            client.epoch(),
            tessera_backend::operation::OperationId::FIRST,
            window,
            target,
        )
        .expect("the move is sent");
        wait_for("the window to settle", || {
            let frame = driver.snapshot().ok()?.window(window)?.frame;
            (frame.x() == x && frame.y() == y).then_some(())
        });
    };
    apart(first, 0, 0);
    apart(second, 1000, 400);

    wait_for("the facet", || driver.picker().map(|_| ()));
    let facet = driver
        .picker()
        .expect("the facet is announced under real KWin");
    assert!(
        adapter
            .probe()
            .operations()
            .contains(BackendOperation::WindowPick)
    );
    let mut pointer = Pointer::start();

    facet.begin_pick().expect("KWin starts its selector");
    std::thread::sleep(Duration::from_secs(1));
    pointer.click_at(1250, 600);
    let picked = wait_for("the pick event", || {
        let found = picks(driver.as_ref(), Duration::from_millis(200));
        (!found.is_empty()).then_some(found)
    });
    assert_eq!(picked, [BackendEvent::WindowPicked { window: second }]);

    facet.begin_pick().expect("KWin starts its selector again");
    std::thread::sleep(Duration::from_secs(1));
    pointer.click_at(1700, 100);
    let none = wait_for("the cancel event", || {
        let found = picks(driver.as_ref(), Duration::from_millis(200));
        (!found.is_empty()).then_some(found)
    });
    assert_eq!(none, [BackendEvent::PickCancelled]);
}
