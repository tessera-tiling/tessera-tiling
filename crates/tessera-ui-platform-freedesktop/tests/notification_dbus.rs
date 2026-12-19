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
    summaries: Arc<Mutex<Vec<String>>>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeDaemon {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".to_owned()]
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
        let mut summaries = self.summaries.lock().expect("summaries lock");
        summaries.push(summary.to_owned());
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
    if std::env::var(CASE_ENV).as_deref() == Ok("fake-daemon") {
        fake_daemon_child_case();
        return;
    }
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
    let _server = futures_lite::future::block_on(
        zbus::connection::Builder::address(address.as_str())
            .name("org.freedesktop.Notifications")
            .serve_at(
                "/org/freedesktop/Notifications",
                FakeDaemon {
                    summaries: Arc::clone(&summaries),
                },
            )
            .build(),
    )
    .expect("the fake daemon connects to the private bus");

    let status = Command::new(std::env::current_exe().expect("the test binary path"))
        .args(["--exact", IN_TEST_DAEMON, "--nocapture", "--test-threads=1"])
        .env(CASE_ENV, "fake-daemon")
        .env("DBUS_SESSION_BUS_ADDRESS", &address)
        .status()
        .expect("the test binary runs its own case");
    assert!(status.success(), "fake-daemon: the child case failed");

    daemon.kill().expect("the private bus stops");
    daemon.wait().expect("the private bus is reaped");
    assert_eq!(summaries.lock().unwrap().as_slice(), ["via-fake"]);
}
