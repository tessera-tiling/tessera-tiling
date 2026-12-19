// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! `SystemSource` against a fake `org.freedesktop.portal.Settings` on a
//! private session bus: portal dark, light, no preference, unknown value and
//! a hung portal, plus no portal at all, where the GTK theme decides.
//!
//! One test: GIO caches the session bus per process, so the bus address is
//! set once and the fake portal's answer changes between steps. Needs the
//! display and private bus that the live-session harness provides.

use crate::support;
use support::test_env;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::color_scheme::PORTAL_TIMEOUT_MS;
use tessera_ui_adwaita::platform::color_scheme::{
    ColorScheme, ColorSchemeSource, SystemSource, local_from,
};

/// Answer value that makes the fake portal never reply.
const HANG: u32 = u32::MAX;

const SETTINGS_XML: &str = r#"<node>
  <interface name="org.freedesktop.portal.Settings">
    <method name="ReadOne">
      <arg type="s" name="namespace" direction="in"/>
      <arg type="s" name="key" direction="in"/>
      <arg type="v" name="value" direction="out"/>
    </method>
  </interface>
</node>"#;

/// The fake portal: owns the well-known name and answers `ReadOne` from its
/// own thread and main context.
struct FakePortal {
    answer: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    context: glib::MainContext,
    thread: Option<JoinHandle<()>>,
}

impl FakePortal {
    fn start(address: &str, answer: u32) -> Self {
        let answer = Arc::new(AtomicU32::new(answer));
        let stop = Arc::new(AtomicBool::new(false));
        let context = glib::MainContext::new();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = {
            let (address, answer, stop) = (address.to_owned(), answer.clone(), stop.clone());
            let context = context.clone();
            std::thread::spawn(move || {
                context
                    .with_thread_default(|| {
                        let bus = gio::DBusConnection::for_address_sync(
                            &address,
                            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
                            None,
                            gio::Cancellable::NONE,
                        )
                        .expect("the fake portal connects");
                        let node = gio::DBusNodeInfo::for_xml(SETTINGS_XML).expect("valid XML");
                        let interface = node
                            .lookup_interface("org.freedesktop.portal.Settings")
                            .expect("the interface is declared");
                        // Hung calls stay alive: dropping an invocation would reply.
                        let hung = Rc::new(RefCell::new(Vec::new()));
                        let _registration = bus
                            .register_object("/org/freedesktop/portal/desktop", &interface)
                            .method_call(move |_, _, _, _, method, parameters, invocation| {
                                let asked = parameters.get::<(String, String)>();
                                let wanted = Some((
                                    "org.freedesktop.appearance".to_owned(),
                                    "color-scheme".to_owned(),
                                ));
                                if method != "ReadOne" || asked != wanted {
                                    invocation.return_dbus_error(
                                        "org.freedesktop.portal.Error.NotFound",
                                        "unexpected call",
                                    );
                                    return;
                                }
                                match answer.load(Ordering::SeqCst) {
                                    HANG => hung.borrow_mut().push(invocation),
                                    value => invocation.return_value(Some(
                                        &glib::Variant::tuple_from_iter([
                                            glib::Variant::from_variant(&value.to_variant()),
                                        ]),
                                    )),
                                }
                            })
                            .build()
                            .expect("the object registers");
                        bus.call_sync(
                            Some("org.freedesktop.DBus"),
                            "/org/freedesktop/DBus",
                            "org.freedesktop.DBus",
                            "RequestName",
                            Some(&("org.freedesktop.portal.Desktop", 0u32).to_variant()),
                            None,
                            gio::DBusCallFlags::NONE,
                            -1,
                            gio::Cancellable::NONE,
                        )
                        .expect("the portal name is taken");
                        ready_tx.send(()).expect("the test is waiting");
                        while !stop.load(Ordering::SeqCst) {
                            context.iteration(true);
                        }
                    })
                    .expect("the context is acquired");
            })
        };
        ready_rx.recv().expect("the fake portal is up");
        Self {
            answer,
            stop,
            context,
            thread: Some(thread),
        }
    }

    fn answer(&self, value: u32) {
        self.answer.store(value, Ordering::SeqCst);
    }
}

impl Drop for FakePortal {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.context.wakeup();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn set_theme(name: &str) {
    gtk4::Settings::default()
        .expect("GTK settings are available")
        .set_gtk_theme_name(Some(name));
    // GTK restyles on the main loop, which `local_from` never runs.
    support::settle_for(50, Duration::from_millis(10));
}

#[test]
#[ignore = "needs x11-portal: gtk4::init needs a display, the fake portal a private session bus with no real xdg-desktop-portal"]
fn the_portal_decides_and_the_xfce_theme_is_the_fallback_without_it() {
    if !test_env::require_profile("portal_color_scheme", &["x11-portal"]) {
        return;
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .expect("needs x11-portal: no session bus address");
    gtk4::init().expect("a display is available");
    let source = SystemSource(tessera_i18n::FALLBACK_LOCALE);

    // No portal on the bus: the GTK theme decides (XFCE without the portal).
    set_theme("Adwaita-dark");
    assert_eq!(source.portal(), None);
    assert_eq!(local_from(&source), ColorScheme::Dark);

    let portal = FakePortal::start(&address, 1);
    // An explicit portal preference wins over the theme, both ways.
    set_theme("Adwaita");
    assert_eq!(source.portal(), Some(ColorScheme::Dark));
    portal.answer(2);
    set_theme("Adwaita-dark");
    assert_eq!(source.portal(), Some(ColorScheme::Light));

    // No preference (0) or an unknown value: the theme decides again.
    for value in [0, 99] {
        portal.answer(value);
        assert_eq!(source.portal(), None, "answer {value}");
        assert_eq!(local_from(&source), ColorScheme::Dark, "answer {value}");
    }

    // A portal that never answers costs the deadline, no more.
    portal.answer(HANG);
    let started = Instant::now();
    assert_eq!(source.portal(), None);
    let spent = started.elapsed();
    assert!(
        spent >= Duration::from_millis(PORTAL_TIMEOUT_MS as u64 - 50),
        "{spent:?}"
    );
    // Allow two seconds of scheduling delay on a loaded host.
    assert!(
        spent < Duration::from_millis(PORTAL_TIMEOUT_MS as u64) + Duration::from_secs(2),
        "{spent:?}"
    );
    assert_eq!(local_from(&source), ColorScheme::Dark);
}
