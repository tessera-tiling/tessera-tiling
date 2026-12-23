// SPDX-License-Identifier: GPL-3.0-or-later
//! `system_notification_provider` over a private in-test `org.freedesktop.Notifications` D-Bus
//! server.
//!
//! Runnable in the plain gate: a private `dbus-daemon` hosts an in-test notification server, so no
//! external daemon (`dunst`) is needed to prove the real `system_notification_provider` delivers to
//! a live daemon.
#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::{NotificationError, NotificationStrategy, Notifier};
use tessera_ui_platform_freedesktop::system_notification_provider;

/// Names the case a child process runs. Unset in the parent.
const CASE_ENV: &str = "TESSERA_NOTIFICATION_DBUS_CASE";
/// The name libtest matches with `--exact`, of the in-test-daemon test below.
const IN_TEST_DAEMON: &str = "system_notifications_reach_an_in_test_daemon";

/// Records every message the HUD would show.
#[derive(Default)]
struct Hud(RefCell<Vec<String>>);

impl NotificationStrategy for Hud {
    fn try_deliver(&self, title: &str, _: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(title.to_owned());
        Ok(())
    }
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

/// The Notify calls an in-test `org.freedesktop.Notifications` server got.
struct FakeDaemon {
    actions: bool,
    summaries: Arc<Mutex<Vec<String>>>,
    delivered: std::sync::mpsc::Sender<String>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeDaemon {
    fn get_capabilities(&self) -> Vec<String> {
        if self.actions {
            vec!["actions".into()]
        } else {
            vec!["body".into()]
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: &str,
        _replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        _body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::OwnedVariant>,
        _expire_timeout: i32,
    ) -> u32 {
        if summary != "via-fake" {
            assert_eq!(_body, "Content");
            if self.actions {
                assert_eq!(_actions, ["default", "", "0", "Open", "1", "Copy"]);
            } else {
                assert!(_actions.is_empty());
            }
        }
        let mut summaries = self.summaries.lock().expect("summaries lock");
        summaries.push(summary.to_owned());
        self.delivered.send(summary.to_owned()).unwrap();
        summaries.len() as u32
    }

    fn close_notification(&self, _id: u32) {}

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "tessera-test".into(),
            "tessera".into(),
            "0".into(),
            "1.2".into(),
        )
    }
}

/// The child side of the fake-daemon case: a delivered system notification
/// never reaches the HUD.
fn fake_daemon_child_case() {
    use tessera_ui::{hud::NoticeAction, toolkit::component::TextRef, tray::TrayAction::*};
    let en = Localizer::with_locale("en");
    let (tx, rx) = std::sync::mpsc::channel();
    let system = system_notification_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .with_callback(Arc::new(move |action| tx.send(action).unwrap()));
    let notice = HudNotice::from("Content".to_owned()).with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: OpenPreferences,
        },
        Some(NoticeAction {
            label: TextRef::verbatim("Copy"),
            action: CopyReport,
        }),
        &en,
    );
    let wait = std::time::Duration::from_secs(2);
    if std::env::var(CASE_ENV).as_deref() == Ok("actions") {
        for (key, expected) in [
            ("0", OpenPreferences),
            ("1", CopyReport),
            ("default", OpenPreferences),
        ] {
            system.try_deliver(key, &notice).unwrap();
            assert_eq!(rx.recv_timeout(wait).unwrap(), expected);
        }
        system.try_deliver("closed", &notice).unwrap();
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(400))
                .is_err()
        );
        return;
    }
    system.try_deliver("plain", &notice).unwrap();
    let hud = Rc::new(Hud::default());
    assert_eq!(
        notifier(NotificationStyle::System, &hud).try_notify(
            "via-fake",
            "a < b",
            &Localizer::with_locale("en")
        ),
        Ok(None),
        "a running daemon takes the notification"
    );
    assert!(hud.0.borrow().is_empty());
}

#[test]
fn system_notifications_reach_an_in_test_daemon() {
    if std::env::var_os(CASE_ENV).is_some() {
        fake_daemon_child_case();
        return;
    }
    for actions in [false, true] {
        let dir = tempfile::tempdir().expect("a private bus directory");
        let conf = dir.path().join("bus.conf");
        std::fs::write(
        &conf,
        format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\"\n \
             \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
             <busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth>\n\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\n\
             <allow receive_sender=\"*\"/><allow own=\"*\"/></policy></busconfig>",
            dir.path().display()
        ),
    )
    .expect("the bus config is written");
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", conf.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon is installed");
        let mut address = String::new();
        BufReader::new(daemon.stdout.as_mut().expect("piped stdout"))
            .read_line(&mut address)
            .expect("the bus prints its address");
        let address = address.trim().to_owned();

        let summaries = Arc::new(Mutex::new(Vec::new()));
        let (delivered, received) = std::sync::mpsc::channel();
        let _server = futures_lite::future::block_on(
            zbus::connection::Builder::address(address.as_str())
                .name("org.freedesktop.Notifications")
                .serve_at(
                    "/org/freedesktop/Notifications",
                    FakeDaemon {
                        actions,
                        delivered,
                        summaries: Arc::clone(&summaries),
                    },
                )
                .build(),
        )
        .expect("the fake daemon connects to the private bus");

        let mut child = Command::new(std::env::current_exe().expect("the test binary path"))
            .args(["--exact", IN_TEST_DAEMON, "--nocapture", "--test-threads=1"])
            .env(CASE_ENV, if actions { "actions" } else { "fake-daemon" })
            .env("DBUS_SESSION_BUS_ADDRESS", &address)
            .spawn()
            .expect("the test binary runs its own case");
        if actions {
            let mut key = received
                .recv_timeout(std::time::Duration::from_secs(3))
                .unwrap();
            for id in 1..=4u32 {
                let signal = |name: &'static str, value: &str| {
                    futures_lite::future::block_on(_server.emit_signal(
                        None::<&str>,
                        "/org/freedesktop/Notifications",
                        "org.freedesktop.Notifications",
                        name,
                        &(id, value),
                    ))
                    .unwrap()
                };
                // The listener subscribes after Notify returns. Retry until the
                // next delivery acknowledges the action or the child exits.
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                loop {
                    if key == "closed" {
                        futures_lite::future::block_on(_server.emit_signal(
                            None::<&str>,
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "NotificationClosed",
                            &(id, 2u32),
                        ))
                        .unwrap();

                        signal("ActionInvoked", "1");
                    } else {
                        signal("ActionInvoked", &key);
                        signal("ActionInvoked", &key);
                    }
                    match received.recv_timeout(std::time::Duration::from_millis(30)) {
                        Ok(next) => {
                            key = next;
                            break;
                        }
                        Err(_) if child.try_wait().unwrap().is_some() => {
                            assert_eq!(id, 4);
                            break;
                        }
                        Err(_) => assert!(std::time::Instant::now() < deadline, "no reply to {id}"),
                    }
                }
            }
        }
        let status = child.wait().unwrap();
        assert!(status.success(), "fake-daemon: the child case failed");

        daemon.kill().expect("the private bus stops");
        daemon.wait().expect("the private bus is reaped");
        if !actions {
            assert_eq!(summaries.lock().unwrap().as_slice(), ["plain", "via-fake"]);
        }
    }
}
