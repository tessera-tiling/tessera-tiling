// SPDX-License-Identifier: GPL-3.0-or-later
//! The session motion preference exposed by the settings portal.

use dbus::{
    arg::{RefArg, Variant, cast},
    blocking::Connection,
    message::MatchRule,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const APPEARANCE: &str = "org.freedesktop.appearance";
const MOTION: &str = "reduced-motion";
const GNOME: &str = "org.gnome.desktop.interface";
const ANIMATIONS: &str = "enable-animations";

/// Start one observer for the runtime. Every card samples the last known value.
pub fn watch_reduced_motion() -> impl Fn() -> bool {
    observe(|state| {
        let _ = listen(state);
    })
}

fn observe(worker: impl FnOnce(Preference) + Send + 'static) -> impl Fn() -> bool {
    let current = Arc::new(AtomicBool::new(false));
    let state = Preference {
        current: Arc::downgrade(&current),
        has_portal_value: Arc::default(),
    };
    let _ = std::thread::Builder::new()
        .name("notice-motion".into())
        .spawn(move || worker(state));
    move || current.load(Ordering::Relaxed)
}

#[derive(Clone)]
struct Preference {
    current: Weak<AtomicBool>,
    // Only the bus thread writes the preference or selects its source.
    has_portal_value: Arc<AtomicBool>,
}

impl Preference {
    fn initialize(&self, mut read: impl FnMut(&str, &str) -> Option<Setting>) {
        if let Some(value) = read(APPEARANCE, MOTION) {
            self.apply(APPEARANCE, MOTION, value.0.as_ref());
        }
        if !self.has_portal_value.load(Ordering::Relaxed)
            && let Some(value) = read(GNOME, ANIMATIONS)
        {
            self.apply(GNOME, ANIMATIONS, value.0.as_ref());
        }
    }

    fn apply(&self, namespace: &str, key: &str, value: &(dyn RefArg + 'static)) {
        let Some(current) = self.current.upgrade() else {
            return;
        };
        let reduced = match (namespace, key) {
            (APPEARANCE, MOTION) => {
                let Some(value) = cast::<u32>(value) else {
                    return;
                };
                self.has_portal_value.store(true, Ordering::Relaxed);
                *value == 1
            }
            (GNOME, ANIMATIONS) if !self.has_portal_value.load(Ordering::Relaxed) => {
                let Some(enabled) = cast::<bool>(value) else {
                    return;
                };
                !*enabled
            }
            _ => return,
        };
        current.store(reduced, Ordering::Relaxed);
    }
}

type Setting = Variant<Box<dyn RefArg>>;

fn listen(state: Preference) -> Result<(), dbus::Error> {
    // The tray and notifier own private transports. Keep one session connection
    // here for both the initial query and all subsequent changes.
    let bus = Connection::new_session()?;
    let rule = MatchRule::new_signal(SETTINGS, "SettingChanged")
        .with_sender(PORTAL)
        .with_path(PATH);
    let changes = state.clone();
    bus.add_match::<(String, String, Setting), _>(rule, move |(group, key, value), _, _| {
        changes.apply(&group, &key, value.0.as_ref());
        true
    })?;

    // Subscribe first so a change during ReadOne is queued for process().
    // The first call can start the portal, and nobody waits for this thread.
    let portal = bus.with_proxy(PORTAL, PATH, Duration::from_secs(25));
    state.initialize(|group, key| {
        let reply: Result<(Setting,), _> = portal.method_call(SETTINGS, "ReadOne", (group, key));
        reply.ok().map(|(value,)| value)
    });
    while state.current.strong_count() != 0 {
        bus.process(Duration::from_secs(1))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn two_shows_share_one_initial_read() {
        let (reads, received) = mpsc::channel();
        let show = observe(move |state| {
            let mut calls = 0;
            state.initialize(|group, key| {
                assert_eq!((group, key), (APPEARANCE, MOTION));
                calls += 1;
                Some(Variant(Box::new(1_u32)))
            });
            reads.send(calls).unwrap();
        });
        assert_eq!(received.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
        assert!(show());
        assert!(show());
        assert_eq!(received.try_iter().count(), 0);
    }

    #[test]
    fn a_setting_change_reaches_the_next_show() {
        let (send, receive) = mpsc::channel();
        let show = observe(move |state| send.send(state).unwrap());
        let state = receive.recv_timeout(Duration::from_secs(5)).unwrap();
        state.apply(GNOME, ANIMATIONS, &false);
        assert!(show());
        state.apply(APPEARANCE, MOTION, &0_u32);
        assert!(!show());
        state.apply(GNOME, ANIMATIONS, &false);
        state.apply(APPEARANCE, "color-scheme", &1_u32);
        assert!(!show());
        state.apply(APPEARANCE, MOTION, &1_u32);
        assert!(show());
    }

    #[test]
    fn shows_return_the_default_while_the_portal_is_still_waiting() {
        let (release, wait) = mpsc::channel();
        let (started, pending) = mpsc::channel();
        let show = observe(move |state| {
            state.initialize(|_, _| {
                started.send(()).unwrap();
                let _ = wait.recv_timeout(Duration::from_secs(5));
                Some(Variant(Box::new(1_u32)))
            });
        });
        pending.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!show());
        assert!(!show());
        release.send(()).unwrap();
    }
}
