// SPDX-License-Identifier: GPL-3.0-or-later
//! Live `system_notification_provider` smoke test over two D-Bus buses (`dbus-notify` profile).
//!
//! `DBUS_SESSION_BUS_ADDRESS` is a bus with no notification servicedir, and
//! `TESSERA_NOTIFICATION_DAEMON_BUS` is a bus that `dunst` owns. The test reads the delivered
//! notification back through `dunst`'s `org.dunstproject.cmd0` history.
//!
//! libdbus keeps the first session bus it connects to for the life of the process, so each case
//! that needs another bus runs in a child process of this test binary with its own
//! `DBUS_SESSION_BUS_ADDRESS`.
#![cfg(target_os = "linux")]

#[path = "smoke_notification/notification_real_desktop.rs"]
mod notification_real_desktop;

#[path = "support/test_env.rs"]
mod test_env;

use std::cell::RefCell;
use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tessera_ui::toolkit::component::Level;

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::{NotificationError, NotificationStrategy, Notifier};
use tessera_ui_platform_freedesktop::system_notification_provider;

/// Names the case a child process runs. Unset in the parent.
const CASE_ENV: &str = "TESSERA_NOTIFICATION_DBUS_CASE";
/// The name libtest matches with `--exact`, of the two-bus test below.
const TEST_NAME: &str = "system_notifications_reach_a_real_daemon_and_fall_back_without_one";

/// Records every message the HUD would show.
#[derive(Default)]
struct Hud(RefCell<Vec<String>>);

impl NotificationStrategy for Hud {
    fn try_deliver(&self, title: &str, _: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(title.to_owned());
        Ok(())
    }
}

/// dunst's history, as text: the closed notifications it kept.
fn dunst_history(daemon_bus: &str) -> String {
    futures_lite::future::block_on(async {
        let bus = zbus::connection::Builder::address(daemon_bus)
            .build()
            .await
            .expect("the observer connects to the daemon's bus");
        let reply = bus
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.dunstproject.cmd0"),
                "NotificationListHistory",
                &(),
            )
            .await
            .expect("dunst answers its history");
        let history: Vec<HashMap<String, zbus::OwnedVariant>> = reply
            .body()
            .deserialize()
            .expect("the history is a list of dictionaries");
        format!("{history:?}")
    })
}

fn notifier(style: NotificationStyle, hud: &Rc<Hud>) -> Notifier {
    Notifier::with_strategies(
        style,
        Rc::new(system_notification_provider(
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )),
        Rc::clone(hud) as Rc<dyn NotificationStrategy>,
    )
}

/// Runs one case in a child process of this test binary whose session bus is `address`.
fn run_child(case: &str, address: &str) {
    let status = Command::new(std::env::current_exe().expect("the test binary path"))
        .args([
            "--ignored",
            "--exact",
            TEST_NAME,
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CASE_ENV, case)
        .env("DBUS_SESSION_BUS_ADDRESS", address)
        .status()
        .expect("the test binary runs its own case");
    assert!(status.success(), "{case}: the child case failed");
}

/// A bus with no notification daemon: the system path fails, the HUD catches
/// the message, and the typed failure is returned, localized.
fn absent_daemon_case() {
    let hud = Rc::new(Hud::default());
    let started = Instant::now();
    let outcome = notifier(NotificationStyle::System, &hud).try_notify(
        Level::Info,
        "absent",
        "body",
        &Localizer::with_locale("en"),
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "an absent daemon must not hang the notifier"
    );
    let error = match outcome {
        Ok(Some(error @ NotificationError::DeliveryFailed(_))) => error,
        other => panic!("absent daemon: expected a caught DeliveryFailed, got {other:?}"),
    };
    assert_eq!(hud.0.borrow().as_slice(), ["absent"]);
    // The shared contract: undeliverable is `false`, typed and localized.
    assert!(matches!(
        tessera_ui_test_support::conformance::notification_refuses(&system_notification_provider(
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )),
        NotificationError::DeliveryFailed(_)
    ));
    for locale in ["en", "pt-BR"] {
        let text = error.text(&Localizer::with_locale(locale));
        assert!(
            !text.contains(error.message_id().as_str()),
            "{locale}: {text}"
        );
    }
}

/// A bus nobody listens on: same fallback.
fn unreachable_bus_case() {
    let hud = Rc::new(Hud::default());
    let outcome = notifier(NotificationStyle::System, &hud).try_notify(
        Level::Info,
        "unreachable",
        "body",
        &Localizer::with_locale("en"),
    );
    assert!(
        matches!(outcome, Ok(Some(NotificationError::DeliveryFailed(_)))),
        "unreachable bus: {outcome:?}"
    );
    assert_eq!(hud.0.borrow().as_slice(), ["unreachable"]);
}

/// The real daemon. The Hud style goes first and must stay off the daemon;
/// the system style must land in dunst's history and never reach the HUD.
fn daemon_case(daemon_bus: &str) {
    let pid = std::process::id();
    let hud = Rc::new(Hud::default());
    let hud_title = format!("tessera-hud-{pid}");
    let system_title = format!("tessera-system-{pid}");
    assert_eq!(
        notifier(NotificationStyle::Hud, &hud).try_notify(
            Level::Info,
            &hud_title,
            "a < b & c",
            &Localizer::with_locale("en")
        ),
        Ok(None)
    );
    assert_eq!(hud.0.borrow().as_slice(), [hud_title.as_str()]);

    assert_eq!(
        notifier(NotificationStyle::System, &hud).try_notify(
            Level::Info,
            &system_title,
            "a < b & c",
            &Localizer::with_locale("en")
        ),
        Ok(None),
        "a running daemon takes the notification"
    );
    assert_eq!(
        hud.0.borrow().len(),
        1,
        "a delivered system notification never reaches the HUD"
    );

    // The notification times out and is kept in the history.
    let deadline = Instant::now() + Duration::from_secs(15);
    let history = loop {
        let history = dunst_history(daemon_bus);
        if history.contains(&system_title) || Instant::now() > deadline {
            break history;
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    assert!(
        history.contains(&system_title),
        "dunst never received the system notification: {history}"
    );
    assert!(
        !history.contains(&hud_title),
        "the Hud style reached the system daemon: {history}"
    );
}

#[test]
#[ignore = "needs dbus-notify: a dunst-owned bus and a bus with no servicedir"]
fn system_notifications_reach_a_real_daemon_and_fall_back_without_one() {
    if let Ok(case) = std::env::var(CASE_ENV) {
        match case.as_str() {
            "absent" => absent_daemon_case(),
            "unreachable" => unreachable_bus_case(),
            "daemon" => daemon_case(
                &std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("the child gets the daemon bus"),
            ),
            other => panic!("unknown {CASE_ENV}: {other}"),
        }
        return;
    }

    if !test_env::require_profile("notification_dbus", &["dbus-notify"]) {
        return;
    }
    let daemon_bus = std::env::var("TESSERA_NOTIFICATION_DAEMON_BUS")
        .expect("needs dbus-notify: TESSERA_NOTIFICATION_DAEMON_BUS is unset");

    let empty = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .expect("needs dbus-notify: DBUS_SESSION_BUS_ADDRESS is unset");
    run_child("absent", &empty);
    run_child("unreachable", "unix:path=/nonexistent/tessera-no-bus");

    run_child("daemon", &daemon_bus);
}
