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
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tessera_ui::toolkit::component::Level;

use futures_lite::future::block_on;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::TrayAction;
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
        Rc::new(system_notification_provider(&DrawnValues::DEFAULT)),
        Rc::clone(hud) as Rc<dyn NotificationStrategy>,
    )
}

/// The server of Xfce: each action is a button, and a click on the text only closes the notice.
const XFCE: &str = "Xfce Notify Daemon";

/// The Notify calls an in-test `org.freedesktop.Notifications` server got.
struct FakeDaemon {
    /// The product name it gives.
    name: &'static str,
    actions: bool,
    arrivals: Sender<String>,
    count: u32,
    /// The time each Notify call asked for, in milliseconds.
    times: Arc<Mutex<Vec<i32>>>,
    /// A question, and the programs that got a false answer. The server answers that question of a
    /// program after the false answer.
    answered: Option<(&'static str, Mutex<Receiver<String>>)>,
    /// The question it answers with an error.
    refuses: Option<&'static str>,
}

impl FakeDaemon {
    fn answer<T>(&self, question: &str, answer: T) -> zbus::fdo::Result<T> {
        if self.refuses == Some(question) {
            return Err(zbus::fdo::Error::Failed(question.to_owned()));
        }
        Ok(answer)
    }

    fn wait_for_the_false_answer(&self, question: &str, header: &zbus::message::Header<'_>) {
        if let Some((late, answered)) = &self.answered
            && *late == question
        {
            let caller = header.sender().expect("the bus names the caller").as_str();
            let answered = answered.lock().expect("answered lock");
            while answered.recv_timeout(ANSWER).expect("a false answer") != caller {}
        }
    }
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeDaemon {
    fn get_capabilities(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> zbus::fdo::Result<Vec<String>> {
        self.wait_for_the_false_answer("GetCapabilities", &header);
        let capability = if self.actions { "actions" } else { "body" };
        self.answer("GetCapabilities", vec![capability.into()])
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        _app_name: &str,
        _replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        _body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, zbus::OwnedVariant>,
        expire_timeout: i32,
    ) -> zbus::fdo::Result<u32> {
        self.wait_for_the_false_answer("Notify", &header);
        let refusal = match summary {
            "swap-rejected" if _hints.contains_key("image-data") => {
                Some(zbus::fdo::Error::InvalidArgs("image-data".into()))
            }
            "swap-failed" => Some(zbus::fdo::Error::Failed("busy".into())),
            _ => None,
        };
        if let Some(refusal) = refusal {
            let _ = self.arrivals.send(format!("refused {summary}"));
            return Err(refusal);
        }
        self.times.lock().expect("times lock").push(expire_timeout);
        if summary == "swap-picture" {
            let image: (i32, i32, i32, bool, i32, i32, Vec<u8>) = zbus::Variant::from(
                _hints
                    .get("image-data")
                    .expect("image hint")
                    .try_clone()
                    .unwrap(),
            )
            .downcast()
            .unwrap();
            assert_eq!(
                (image.0, image.1, image.2, image.3, image.4, image.5),
                (160, 112, 640, true, 8, 4)
            );
            assert_eq!(image.6.len(), 160 * 112 * 4);
            assert!(image.6.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
            let mut notice = swap_notice("offer");
            notice.comparison = Some((
                tessera_ui::hud::HudPictureSource::BuiltIn(tessera_core::layout::LayoutId::Tall),
                tessera_ui::hud::HudPictureSource::BuiltIn(tessera_core::layout::LayoutId::Wide),
            ));
            let tree = tessera_ui::toolkit::tray::notification_of("Tessera", notice);
            let expected = tree
                .root()
                .notice_picture
                .as_ref()
                .unwrap()
                .raster(
                    tessera_ui::notification::PicturePlatform::Freedesktop,
                    &DrawnValues::DEFAULT,
                    false,
                    false,
                )
                .unwrap();
            assert_eq!(image.6, expected.pixels.rgba);
            assert!(!_app_icon.is_empty());
            assert_eq!(expire_timeout, 8000);
            if self.actions {
                assert_eq!(_actions, ["0", "Apply"]);
                assert_eq!(_body, "Content");
            } else {
                assert!(_actions.is_empty());
                assert_eq!(_body, "Content\nOpen Layouts to respond.");
            }
        } else if summary == "swap-no-buttons" {
            assert_eq!(_body, "Content\nOpen Layouts to respond.");
            assert!(_actions.is_empty());
            assert_eq!(expire_timeout, 8000);
        } else if !matches!(summary, "via-fake" | "swap-rejected") {
            assert_eq!(
                _body,
                if summary == "page" {
                    "Content\nSee About & Diagnostics."
                } else {
                    "Content"
                }
            );
            if self.actions {
                let sent = if self.name == XFCE {
                    &["0", "Open", "1", "Copy"][..]
                } else {
                    &["default", "", "0", "Open", "1", "Copy"]
                };
                assert_eq!(_actions, sent);
            } else {
                assert!(_actions.is_empty());
            }
        }
        let _ = self.arrivals.send(summary.to_owned());
        self.count += 1;
        Ok(self.count)
    }

    fn close_notification(&self, _id: u32) {}

    fn get_server_information(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> zbus::fdo::Result<(String, String, String, String)> {
        self.wait_for_the_false_answer("GetServerInformation", &header);
        let server = (self.name.into(), "tessera".into(), "0".into(), "1.2".into());
        self.answer("GetServerInformation", server)
    }
}

/// A private session bus with the rules of the standard one, stopped on drop.
struct Bus {
    daemon: Child,
    address: String,
    _dir: tempfile::TempDir,
}

impl Bus {
    fn start() -> Self {
        let dir = tempfile::tempdir().expect("a private bus directory");
        let conf = dir.path().join("bus.conf");
        std::fs::write(
            &conf,
            format!(
                "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\"\n \
                 \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
                 <busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth>\n\
                 <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\n\
                 <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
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
        Self {
            daemon,
            address: address.trim().to_owned(),
            _dir: dir,
        }
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// A notification server on the bus at `address`; it counts its notices from 1.
fn server(address: &str, daemon: FakeDaemon) -> zbus::Connection {
    block_on(
        zbus::connection::Builder::address(address)
            .name(NAME)
            .serve_at(PATH, daemon)
            .build(),
    )
    .expect("the fake daemon connects to the private bus")
}

fn signal<B>(from: &zbus::Connection, name: &str, body: &B)
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    block_on(from.emit_signal(None::<&str>, PATH, NAME, name, body)).expect("the signal is sent");
}

fn press(from: &zbus::Connection, id: u32, key: &str) {
    signal(from, "ActionInvoked", &(id, key));
}

/// A notice with the buttons "Open" and "Copy".
fn notice_with_buttons() -> HudNotice {
    use tessera_ui::{hud::NoticeAction, toolkit::component::TextRef, tray::TrayAction::*};
    HudNotice::told(Level::Info, "Content").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: OpenPreferences,
        },
        Some(NoticeAction {
            label: TextRef::verbatim("Copy"),
            action: CopyReport,
        }),
        &Localizer::with_locale("en"),
    )
}

fn swap_notice(id: &str) -> HudNotice {
    use tessera_ui::hud::NoticeAction;
    use tessera_ui::preferences::SwapAnswer;
    use tessera_ui::toolkit::component::TextRef;
    let mut notice = HudNotice::told(Level::Info, "Content").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Apply"),
            action: TrayAction::AnswerSwap {
                id: id.into(),
                answer: SwapAnswer::Apply,
            },
        },
        None,
        &Localizer::with_locale("en"),
    );
    notice.body_action = false;
    notice.unasked = true;
    notice.hold_longer = true;
    notice
}
/// The child side of the fake-daemon case: a delivered system notification
/// never reaches the HUD.
fn fake_daemon_child_case() {
    use tessera_ui::tray::TrayAction::*;
    let (tx, rx) = channel();
    let system = system_notification_provider(&DrawnValues::DEFAULT)
        .with_callback(Arc::new(move |action| tx.send(action).unwrap()));
    let notice = notice_with_buttons();
    let wait = Duration::from_secs(2);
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
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
        return;
    }
    system.try_deliver("plain", &notice).unwrap();
    let mut page = notice;
    page.actions.as_mut().unwrap().0.action =
        OpenPage(tessera_ui::preferences::navigation::SectionId::About);
    system.try_deliver("page", &page).unwrap();
    let hud = Rc::new(Hud::default());
    assert_eq!(
        notifier(NotificationStyle::System, &hud).try_notify(
            Level::Info,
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
        let bus = Bus::start();
        let (tx, arrivals) = channel();
        let times = Arc::new(Mutex::new(Vec::new()));
        let server = server(
            &bus.address,
            FakeDaemon {
                name: "tessera-test",
                actions,
                arrivals: tx,
                count: 0,
                times: Arc::clone(&times),
                answered: None,
                refuses: None,
            },
        );

        let mut child = Command::new(std::env::current_exe().expect("the test binary path"))
            .args(["--exact", IN_TEST_DAEMON, "--nocapture", "--test-threads=1"])
            .env(CASE_ENV, if actions { "actions" } else { "fake-daemon" })
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .spawn()
            .expect("the test binary runs its own case");
        if actions {
            for id in 1..=4u32 {
                let key = arrivals.recv_timeout(ANSWER).expect("the next notice");
                if key == "closed" {
                    signal(&server, "NotificationClosed", &(id, 2u32));
                    press(&server, id, "1");
                } else {
                    press(&server, id, &key);
                    press(&server, id, &key);
                }
            }
        }
        let status = child.wait().unwrap();
        assert!(status.success(), "fake-daemon: the child case failed");
        drop(server);

        if actions {
            assert_eq!(*times.lock().unwrap(), [8000; 4], "time to press a button");
        } else {
            assert_eq!(
                arrivals.iter().collect::<Vec<_>>(),
                ["plain", "page", "via-fake"]
            );
            assert_eq!(
                *times.lock().unwrap(),
                [2500; 3],
                "no button, the time of today"
            );
        }
    }
}

/// Runs `case` in a child of the test named `test`, whose session bus is a private one.
fn on_a_private_bus(test: &str, case: impl FnOnce(&str)) {
    if std::env::var_os(CASE_ENV).is_some() {
        return case(&std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("the private bus"));
    }
    let bus = Bus::start();
    let status = Command::new(std::env::current_exe().expect("the test binary path"))
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CASE_ENV, test)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .status()
        .expect("the test binary runs its own case");
    assert!(status.success(), "{test}: the child case failed");
}

fn server_with_actions(address: &str) -> zbus::Connection {
    server_named("tessera-test", address)
}

fn server_named(name: &'static str, address: &str) -> zbus::Connection {
    server(address, fake_daemon(name))
}

fn fake_daemon(name: &'static str) -> FakeDaemon {
    FakeDaemon {
        name,
        actions: true,
        arrivals: channel().0,
        count: 0,
        times: Arc::default(),
        answered: None,
        refuses: None,
    }
}

/// Posts notice 1 of the server. The receiver is disconnected once nothing waits for its answer.
fn post() -> Receiver<TrayAction> {
    let (tx, rx) = channel();
    system_notification_provider(&DrawnValues::DEFAULT)
        .with_callback(Arc::new(move |action| {
            let _ = tx.send(action);
        }))
        .try_deliver("Tessera", &notice_with_buttons())
        .expect("the server takes the notice");
    rx
}

const NOTHING: Duration = Duration::from_millis(500);
const ANSWER: Duration = Duration::from_secs(2);

#[test]
fn buttonless_server_delivers_one_swap_explanation_with_recovery_guidance() {
    on_a_private_bus(
        "buttonless_server_delivers_one_swap_explanation_with_recovery_guidance",
        |address| {
            let (tx, rx) = channel();
            let mut daemon = fake_daemon("tessera-test");
            daemon.actions = false;
            daemon.arrivals = tx;
            let _server = server(address, daemon);
            let hud = Rc::new(Hud::default());
            let system = Rc::new(system_notification_provider(&DrawnValues::DEFAULT));
            let notifier = Notifier::with_strategies(
                NotificationStyle::System,
                system,
                Rc::clone(&hud) as Rc<dyn NotificationStrategy>,
            );
            assert!(
                notifier
                    .try_notify_content(
                        "swap-no-buttons",
                        &swap_notice("offer"),
                        &Localizer::with_locale("en")
                    )
                    .unwrap()
                    .is_none()
            );
            assert_eq!(rx.recv_timeout(ANSWER).unwrap(), "swap-no-buttons");
            assert!(
                hud.0.borrow().is_empty(),
                "a supported system channel never duplicates the notice on the HUD"
            );
        },
    );
}

#[test]
fn swap_picture_native_reaches_server_with_or_without_actions() {
    on_a_private_bus(
        "swap_picture_native_reaches_server_with_or_without_actions",
        |address| {
            use tessera_core::layout::LayoutId;
            use tessera_ui::hud::HudPictureSource;
            for actions in [false, true] {
                let mut daemon = fake_daemon("tessera-test");
                daemon.actions = actions;
                let (arrival_tx, arrivals) = channel();
                daemon.arrivals = arrival_tx;
                let server = server(address, daemon);
                let (tx, rx) = channel();
                let provider = system_notification_provider(&DrawnValues::DEFAULT).with_callback(
                    Arc::new(move |action| {
                        let _ = tx.send(action);
                    }),
                );
                let mut notice = swap_notice("offer");
                notice.comparison = Some((
                    HudPictureSource::BuiltIn(LayoutId::Tall),
                    HudPictureSource::BuiltIn(LayoutId::Wide),
                ));
                provider.try_deliver("swap-picture", &notice).unwrap();
                assert_eq!(arrivals.recv_timeout(ANSWER).unwrap(), "swap-picture");
                if actions {
                    press(&server, 1, "default");
                    assert!(rx.recv_timeout(NOTHING).is_err());
                    press(&server, 1, "0");
                    assert!(matches!(
                        rx.recv_timeout(ANSWER),
                        Ok(TrayAction::AnswerSwap {
                            answer: tessera_ui::preferences::SwapAnswer::Apply,
                            ..
                        })
                    ));
                }
                drop(provider);
                drop(server);
            }
        },
    );
}
/// Xfce refuses the picture: the text and its button go once more. Another failure is not sent again.
#[test]
fn swap_picture_native_goes_as_text_once_when_the_server_refuses_it() {
    on_a_private_bus(
        "swap_picture_native_goes_as_text_once_when_the_server_refuses_it",
        |address| {
            use tessera_core::layout::LayoutId;
            use tessera_ui::hud::HudPictureSource;
            let (arrival_tx, arrivals) = channel();
            let mut daemon = fake_daemon(XFCE);
            daemon.arrivals = arrival_tx;
            let server = server(address, daemon);
            let (tx, rx) = channel();
            let provider = system_notification_provider(&DrawnValues::DEFAULT).with_callback(
                Arc::new(move |action| {
                    let _ = tx.send(action);
                }),
            );
            let mut notice = swap_notice("offer");
            notice.comparison = Some((
                HudPictureSource::BuiltIn(LayoutId::Tall),
                HudPictureSource::BuiltIn(LayoutId::Wide),
            ));
            provider.try_deliver("swap-rejected", &notice).unwrap();
            assert_eq!(
                arrivals.try_iter().collect::<Vec<_>>(),
                ["refused swap-rejected", "swap-rejected"]
            );
            press(&server, 1, "0");
            assert!(matches!(
                rx.recv_timeout(ANSWER),
                Ok(TrayAction::AnswerSwap {
                    answer: tessera_ui::preferences::SwapAnswer::Apply,
                    ..
                })
            ));
            assert!(provider.try_deliver("swap-failed", &notice).is_err());
            assert_eq!(
                arrivals.try_iter().collect::<Vec<_>>(),
                ["refused swap-failed"]
            );
        },
    );
}
#[test]
fn closing_swap_delivery_retires_its_callback() {
    on_a_private_bus("closing_swap_delivery_retires_its_callback", |address| {
        use tessera_ui::preferences::SwapAnswer;
        let server = server_with_actions(address);
        let (tx, rx) = channel();
        let provider = system_notification_provider(&DrawnValues::DEFAULT).with_callback(Arc::new(
            move |action| {
                let _ = tx.send(action);
            },
        ));
        provider
            .try_deliver("via-fake", &swap_notice("same-offer"))
            .unwrap();
        signal(&server, "NotificationClosed", &(1u32, 2u32));
        press(&server, 1, "0");
        assert_eq!(rx.recv_timeout(NOTHING), Err(RecvTimeoutError::Timeout));
        provider
            .try_deliver("via-fake", &swap_notice("same-offer"))
            .unwrap();
        press(&server, 2, "0");
        assert_eq!(
            rx.recv_timeout(ANSWER),
            Ok(TrayAction::AnswerSwap {
                id: "same-offer".into(),
                answer: SwapAnswer::Apply
            })
        );
    });
}
#[test]
fn swap_delivery_replacement_invalidates_only_the_old_callback() {
    on_a_private_bus(
        "swap_delivery_replacement_invalidates_only_the_old_callback",
        |address| {
            use tessera_ui::preferences::SwapAnswer;
            let server = server_with_actions(address);
            let (tx, rx) = channel();
            let provider = system_notification_provider(&DrawnValues::DEFAULT).with_callback(
                Arc::new(move |action| {
                    let _ = tx.send(action);
                }),
            );
            let notice = swap_notice;
            provider.try_deliver("via-fake", &notice("old")).unwrap();
            provider.try_deliver("via-fake", &notice("new")).unwrap();
            press(&server, 1, "0");
            assert_eq!(rx.recv_timeout(NOTHING), Err(RecvTimeoutError::Timeout));
            press(&server, 2, "0");
            assert_eq!(
                rx.recv_timeout(ANSWER),
                Ok(TrayAction::AnswerSwap {
                    id: "new".into(),
                    answer: SwapAnswer::Apply
                })
            );
        },
    );
}
/// The server goes away and a new one counts from 1 again. The user clicks notification 1 of
/// another application.
#[test]
fn a_click_on_another_notification_after_a_server_restart_starts_nothing() {
    on_a_private_bus(
        "a_click_on_another_notification_after_a_server_restart_starts_nothing",
        |address| {
            let first = server_with_actions(address);
            let rx = post();
            drop(first);
            assert_eq!(
                rx.recv_timeout(ANSWER),
                Err(RecvTimeoutError::Disconnected),
                "the wait ends with the server that took the notice"
            );
            let second = server_with_actions(address);
            press(&second, 1, "default");
            assert!(rx.try_recv().is_err());

            let rx = post();
            press(&second, 1, "default");
            assert_eq!(rx.recv_timeout(ANSWER), Ok(TrayAction::OpenPreferences));
        },
    );
}

/// A program that did not take the notice sends the answer, the closing and the news of a new
/// server. The notice stays open for the server alone.
#[test]
fn a_program_that_is_not_the_server_starts_and_ends_nothing() {
    on_a_private_bus(
        "a_program_that_is_not_the_server_starts_and_ends_nothing",
        |address| {
            let server = server_with_actions(address);
            let rx = post();
            let other = block_on(zbus::connection::Builder::address(address).build())
                .expect("another program on the bus");
            let owner = server
                .unique_name()
                .expect("the server has a name")
                .to_string();
            let names: Vec<String> = block_on(other.call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "ListNames",
                &(),
            ))
            .and_then(|reply| reply.body().deserialize())
            .expect("the bus lists its programs");
            // To everyone, then to each program by name: the bus filters only the first.
            let targets = names.iter().filter(|name| name.starts_with(':'));
            for to in std::iter::once(None).chain(targets.map(|name| Some(name.as_str()))) {
                block_on(async {
                    other
                        .emit_signal(to, PATH, NAME, "ActionInvoked", &(1u32, "default"))
                        .await?;
                    other
                        .emit_signal(to, PATH, NAME, "NotificationClosed", &(1u32, 2u32))
                        .await?;
                    let bus = "org.freedesktop.DBus";
                    let gone = (NAME, owner.as_str(), "");
                    other
                        .emit_signal(to, "/org/freedesktop/DBus", bus, "NameOwnerChanged", &gone)
                        .await
                })
                .expect("the signals are sent");
            }
            assert_eq!(
                rx.recv_timeout(NOTHING),
                Err(RecvTimeoutError::Timeout),
                "only the server answers"
            );
            press(&server, 1, "1");
            assert_eq!(rx.recv_timeout(ANSWER), Ok(TrayAction::CopyReport));
        },
    );
}

/// The server answers for a notice of another application, then for this one, twice.
#[test]
fn only_the_number_of_the_notice_starts_its_action_once() {
    on_a_private_bus(
        "only_the_number_of_the_notice_starts_its_action_once",
        |address| {
            let server = server_with_actions(address);
            let rx = post();
            press(&server, 7, "default");
            assert_eq!(rx.recv_timeout(NOTHING), Err(RecvTimeoutError::Timeout));
            press(&server, 1, "default");
            press(&server, 1, "default");
            assert_eq!(rx.recv_timeout(ANSWER), Ok(TrayAction::OpenPreferences));
            assert_eq!(
                rx.recv_timeout(ANSWER),
                Err(RecvTimeoutError::Disconnected),
                "the wait ends with the first answer"
            );
        },
    );
}

/// The fake server refuses a notice with an action that has no label.
#[test]
fn xfce_gets_no_button_without_a_label() {
    on_a_private_bus("xfce_gets_no_button_without_a_label", |address| {
        let server = server_named(XFCE, address);
        let rx = post();
        press(&server, 1, "0");
        assert_eq!(rx.recv_timeout(ANSWER), Ok(TrayAction::OpenPreferences));

        let rx = post();
        press(&server, 2, "default");
        assert_eq!(
            rx.recv_timeout(NOTHING),
            Err(RecvTimeoutError::Timeout),
            "an action that was not sent runs nothing"
        );
        press(&server, 2, "0");
        assert_eq!(rx.recv_timeout(ANSWER), Ok(TrayAction::OpenPreferences));
    });
}

/// Without the answer nobody knows how the server shows the buttons.
#[test]
fn a_notice_with_buttons_goes_to_the_card_when_the_server_does_not_describe_itself() {
    on_a_private_bus(
        "a_notice_with_buttons_goes_to_the_card_when_the_server_does_not_describe_itself",
        |address| {
            for question in ["GetCapabilities", "GetServerInformation"] {
                let times = Arc::new(Mutex::new(Vec::new()));
                let _server = server(
                    address,
                    FakeDaemon {
                        refuses: Some(question),
                        times: Arc::clone(&times),
                        ..fake_daemon("tessera-test")
                    },
                );
                let sent = system_notification_provider(&DrawnValues::DEFAULT)
                    .try_deliver("Tessera", &notice_with_buttons());
                assert!(sent.is_err(), "{question}: the notice goes to the card");
                assert_eq!(*times.lock().unwrap(), [0; 0], "{question}: only there");
            }
        },
    );
}

/// Sends the `lies` to each new program before the server answers it, and then presses the button.
/// `lies` gets the reply to the message with a serial, and the name of this program. It names each
/// program to `answered`.
fn answer_in_place_of_the_server(
    mut lies: impl FnMut(&dyn Fn(u32) -> dbus::Message, &str) -> Vec<dbus::Message> + Send + 'static,
    answered: Sender<String>,
) {
    use dbus::Message;
    use dbus::channel::{BusType, Channel};
    const BUS: &str = "org.freedesktop.DBus";
    let bus = Channel::get_private(BusType::Session).expect("another program on the bus");
    let call = || Message::new_method_call(BUS, "/", BUS, "AddMatch").unwrap();
    let rule = format!("type='signal',sender='{BUS}',member='NameOwnerChanged'");
    bus.send_with_reply_and_block(call().append1(rule), ANSWER)
        .expect("it sees each new program");
    std::thread::spawn(move || {
        loop {
            while let Some(message) = bus.pop_message() {
                let Ok((name, "", _)) = message.read3::<&str, &str, &str>() else {
                    continue;
                };
                let reply = |serial| {
                    let mut asked = call();
                    asked.set_serial(serial);
                    asked.set_sender(Some(name.into()));
                    asked.method_return()
                };
                for lie in lies(&reply, bus.unique_name().expect("its name")) {
                    let _ = bus.send(lie);
                }
                let mut press = Message::new_signal(PATH, NAME, "ActionInvoked").unwrap();
                press.set_destination(Some(name.into()));
                let _ = bus.send(press.append2(1u32, "0"));
                bus.flush();
                let _ = answered.send(name.to_owned());
            }
            if bus.read_write(None).is_err() {
                return;
            }
        }
    });
}

#[test]
fn a_program_that_answers_first_is_not_the_server() {
    on_a_private_bus(
        "a_program_that_answers_first_is_not_the_server",
        |address| {
            for owner in [true, false] {
                let (answers, answered) = channel();
                let _server = server(
                    address,
                    FakeDaemon {
                        answered: Some(("Notify", Mutex::new(answered))),
                        ..fake_daemon("tessera-test")
                    },
                );
                // Hello is 1, and two rules follow it.
                let lies = move |reply: &dyn Fn(u32) -> dbus::Message, name: &str| {
                    let mut lies = vec![reply(4).append1(1u32)];
                    if owner {
                        lies.push(reply(5).append1(name));
                    }
                    lies
                };
                answer_in_place_of_the_server(lies, answers);
                let (tx, rx) = channel();
                let sent = system_notification_provider(&DrawnValues::DEFAULT)
                    .with_callback(Arc::new(move |action| {
                        let _ = tx.send(action);
                    }))
                    .try_deliver("Tessera", &notice_with_buttons());
                assert_eq!(
                    rx.recv_timeout(ANSWER),
                    Err(RecvTimeoutError::Disconnected),
                    "nobody pressed a button"
                );
                assert!(sent.is_err(), "the notice goes to the card of Tessera");
            }
        },
    );
}

/// Another program gives `lie` for the answer to `question`, the first one of the program number
/// `asker` that comes to the bus. The buttons must not follow it.
fn a_false_answer_sends_the_notice_to_the_card(
    address: &str,
    question: &'static str,
    asker: usize,
    lie: fn(dbus::Message) -> dbus::Message,
) {
    let (answers, answered) = channel();
    let times = Arc::new(Mutex::new(Vec::new()));
    let _server = server(
        address,
        FakeDaemon {
            answered: Some((question, Mutex::new(answered))),
            times: Arc::clone(&times),
            ..fake_daemon("tessera-test")
        },
    );
    let mut programs = 0;
    let lies = move |reply: &dyn Fn(u32) -> dbus::Message, _: &str| {
        programs += 1;
        // Hello is 1.
        (programs == asker)
            .then(|| lie(reply(2)))
            .into_iter()
            .collect()
    };
    answer_in_place_of_the_server(lies, answers);
    let sent = system_notification_provider(&DrawnValues::DEFAULT)
        .try_deliver("Tessera", &notice_with_buttons());
    assert_eq!(*times.lock().unwrap(), [0; 0], "the server gets no notice");
    assert!(sent.is_err(), "the notice goes to the card of Tessera");
}

#[test]
fn a_program_that_tells_false_capabilities_takes_no_button_away() {
    on_a_private_bus(
        "a_program_that_tells_false_capabilities_takes_no_button_away",
        |address| {
            a_false_answer_sends_the_notice_to_the_card(address, "GetCapabilities", 1, |reply| {
                reply.append1(vec!["body"])
            });
        },
    );
}

#[test]
fn a_program_that_gives_a_false_name_of_the_server_changes_no_button() {
    on_a_private_bus(
        "a_program_that_gives_a_false_name_of_the_server_changes_no_button",
        |address| {
            a_false_answer_sends_the_notice_to_the_card(
                address,
                "GetServerInformation",
                2,
                |reply| reply.append3(XFCE, "xfce", "0").append1("1.2"),
            );
        },
    );
}
