// SPDX-License-Identifier: GPL-3.0-or-later
//! Test suite validating StatusNotifierItem (ksni) resilience to disconnection
//! and reconnection of `org.kde.StatusNotifierWatcher` without panicking.
//!
//! Scenarios tested:
//! 1. Watcher abruptly drops off D-Bus while tray item is live: updates and localizer
//!    changes continue to succeed without panic, item service stays running.
//! 2. Watcher reappears on D-Bus: the tray item automatically re-registers on the
//!    new watcher without panic or manual intervention.
//! 3. Rapid flapping cycles (repeated disconnect/reconnect) survive without deadlock
//!    or panic.
//! 4. Shutdown initiated while watcher is offline succeeds cleanly.
//! 5. Tray spawn refusal and notification delivery when daemons are absent report typed
//!    errors and never panic.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::fake_watcher::{FakeWatcher, model};
use crate::watcher_lock::WatcherLock;
use futures_lite::future::block_on;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::{NotificationError, NotificationStrategy};
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayAction, TrayActionCallback, TrayError, TrayProvider};
use tessera_ui_platform_freedesktop::{sni_tray_provider, system_notification_provider};
use zbus::Connection;

fn start_watcher(items: Arc<Mutex<Vec<String>>>) -> Connection {
    block_on(
        zbus::connection::Builder::session()
            .name("org.kde.StatusNotifierWatcher")
            .serve_at("/StatusNotifierWatcher", FakeWatcher { items })
            .build(),
    )
    .expect("connect fake StatusNotifierWatcher")
}

fn wait_for_item(items: &Arc<Mutex<Vec<String>>>, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        {
            let lock = items.lock().expect("items lock");
            if let Some(first) = lock.first() {
                return Some(first.clone());
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn wait_name_owner(
    bus: &zbus::fdo::DBusProxy<'_>,
    name: &str,
    owned: bool,
    timeout: Duration,
) -> bool {
    let bus_name = match zbus::names::BusName::try_from(name.to_owned()) {
        Ok(n) => n,
        Err(_) => return false,
    };
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if block_on(bus.name_has_owner(bus_name.clone())).unwrap_or(!owned) == owned {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn watcher_disconnect_and_reconnect_re_registers_without_panic() {
    let _lock = WatcherLock::acquire_for("tray_resilience");

    let client = block_on(Connection::session()).expect("client session connection");
    let bus_proxy = block_on(zbus::fdo::DBusProxy::new(&client)).expect("dbus proxy");

    // Start with the watcher online.
    let items_1 = Arc::new(Mutex::new(Vec::new()));
    let watcher_1 = start_watcher(items_1.clone());

    let localizer = Arc::new(Localizer::with_locale("en"));
    let activations = Arc::new(Mutex::new(Vec::<TrayAction>::new()));
    let on_action: TrayActionCallback = {
        let activations = activations.clone();
        Arc::new(move |action| activations.lock().expect("activations lock").push(action))
    };

    let handle = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .spawn(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            localizer.clone(),
            on_action,
        )
        .expect("tray item spawns successfully with active watcher");

    let registered_1 = wait_for_item(&items_1, Duration::from_secs(5))
        .expect("item registered on initial watcher");

    // Disconnect the watcher abruptly.
    drop(watcher_1);
    assert!(
        wait_name_owner(
            &bus_proxy,
            "org.kde.StatusNotifierWatcher",
            false,
            Duration::from_secs(5)
        ),
        "StatusNotifierWatcher ownership released"
    );

    // Tray operations remain safe while the watcher is offline.
    let mut updated_model = model();
    updated_model.tiling_enabled = false;
    assert!(
        handle
            .update(
                updated_model.icon(),
                &tray_menu(&updated_model),
                &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            )
            .is_ok(),
        "tray model update succeeds while watcher is offline"
    );

    let pt_localizer = Arc::new(Localizer::with_locale("pt-BR"));
    assert!(
        handle.set_localizer(pt_localizer.clone()).is_ok(),
        "localizer update succeeds while watcher is offline"
    );

    // Reconnect the watcher.
    let items_2 = Arc::new(Mutex::new(Vec::new()));
    let watcher_2 = start_watcher(items_2.clone());
    assert!(
        wait_name_owner(
            &bus_proxy,
            "org.kde.StatusNotifierWatcher",
            true,
            Duration::from_secs(5)
        ),
        "StatusNotifierWatcher ownership acquired by watcher 2"
    );

    // Tray automatically re-registers on the reconnected watcher without panic
    let registered_2 = wait_for_item(&items_2, Duration::from_secs(5))
        .expect("item automatically re-registered on reconnected watcher");
    assert_eq!(
        registered_2, registered_1,
        "re-registered service path matches original item path"
    );

    // Operations continue after reconnection.
    updated_model.tiling_enabled = true;
    assert!(
        handle
            .update(
                updated_model.icon(),
                &tray_menu(&updated_model),
                &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            )
            .is_ok(),
        "tray model update succeeds after watcher reconnected"
    );

    // Shut down cleanly.
    handle.shutdown().expect("tray shuts down cleanly");
    drop(watcher_2);
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn watcher_flapping_cycles_survived_without_panic_or_deadlock() {
    let _lock = WatcherLock::acquire_for("tray_resilience");

    let client = block_on(Connection::session()).expect("client session connection");
    let bus_proxy = block_on(zbus::fdo::DBusProxy::new(&client)).expect("dbus proxy");

    // Spawn watcher 0
    let items = Arc::new(Mutex::new(Vec::new()));
    let mut current_watcher = Some(start_watcher(items.clone()));

    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});
    let handle = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .spawn(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            localizer,
            callback,
        )
        .expect("initial tray spawn");
    wait_for_item(&items, Duration::from_secs(5)).expect("registered on watcher 0");

    // Perform multiple rapid disconnect/reconnect flapping cycles
    for cycle in 1..=3 {
        // Disconnect
        drop(current_watcher.take());
        assert!(
            wait_name_owner(
                &bus_proxy,
                "org.kde.StatusNotifierWatcher",
                false,
                Duration::from_secs(5)
            ),
            "cycle {cycle}: watcher disconnected"
        );

        // Update during disconnected state
        let mut m = model();
        m.tiling_enabled = cycle % 2 == 0;
        assert!(
            handle
                .update(
                    m.icon(),
                    &tray_menu(&m),
                    &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                )
                .is_ok(),
            "cycle {cycle}: update during offline state succeeds"
        );

        // Reconnect
        let cycle_items = Arc::new(Mutex::new(Vec::new()));
        current_watcher = Some(start_watcher(cycle_items.clone()));
        assert!(
            wait_name_owner(
                &bus_proxy,
                "org.kde.StatusNotifierWatcher",
                true,
                Duration::from_secs(5)
            ),
            "cycle {cycle}: watcher reconnected"
        );

        wait_for_item(&cycle_items, Duration::from_secs(5)).unwrap_or_else(|| {
            panic!("cycle {cycle}: item failed to re-register on reconnected watcher")
        });
    }

    // Clean shutdown after stress cycles
    handle.shutdown().expect("tray shuts down after the cycles");
    drop(current_watcher);
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn shutdown_during_watcher_offline_completes_without_panic() {
    let _lock = WatcherLock::acquire_for("tray_resilience");

    let client = block_on(Connection::session()).expect("client session connection");
    let bus_proxy = block_on(zbus::fdo::DBusProxy::new(&client)).expect("dbus proxy");

    let items = Arc::new(Mutex::new(Vec::new()));
    let watcher = start_watcher(items.clone());

    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});
    let handle = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .spawn(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            localizer,
            callback,
        )
        .expect("tray spawn");

    wait_for_item(&items, Duration::from_secs(5)).expect("registered");

    // Watcher drops
    drop(watcher);
    assert!(
        wait_name_owner(
            &bus_proxy,
            "org.kde.StatusNotifierWatcher",
            false,
            Duration::from_secs(5)
        ),
        "watcher offline"
    );

    // Shutdown invoked while watcher is completely offline (MUST NOT PANIC OR HANG)
    handle
        .shutdown()
        .expect("shutdown completes without the watcher");
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn tray_and_notification_resilience_under_absent_daemons() {
    let _lock = WatcherLock::acquire_for("tray_resilience");

    // Verify tray spawn failure returns typed error without panic when watcher absent
    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});
    let spawn_result = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT).spawn(
        model().icon(),
        &tray_menu(&model()),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        localizer,
        callback,
    );
    match spawn_result {
        Err(TrayError::SpawnFailed(_)) => {}
        Err(err) => panic!("spawn without watcher returns SpawnFailed, got error: {err:?}"),
        Ok(_) => panic!("spawn without watcher returns SpawnFailed, got Ok(handle)"),
    }

    // Verify desktop notification strategy handles absent notification daemon gracefully
    let strategy = system_notification_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT);
    let try_result = strategy.try_deliver(
        "Tessera Test",
        &HudNotice::from("Absent daemon message".to_owned()),
    );
    assert!(
        matches!(try_result, Err(NotificationError::DeliveryFailed(_))),
        "try_deliver returns DeliveryFailed when daemon absent: {try_result:?}"
    );

    // Rapid successive deliveries respect the stall/failure window and never panic
    for i in 1..=5 {
        let res = strategy.try_deliver("Spam Test", &HudNotice::from(format!("Message {i}")));
        assert!(
            res.is_err(),
            "rapid notification attempt {i} gracefully returns error without panic"
        );
    }
}
