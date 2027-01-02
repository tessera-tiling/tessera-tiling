// SPDX-License-Identifier: GPL-3.0-or-later
//! The session motion preference exposed by the settings portal.

use crate::settings::{APPEARANCE, Setting, listen};
use dbus::arg::{RefArg, cast};
use std::sync::{Arc, Mutex, Weak};
use tessera_ui::toolkit::appearance::{
    reduced_motion_from_sources, should_read_gnome_motion_fallback,
};

const MOTION: &str = "reduced-motion";
const GNOME: &str = "org.gnome.desktop.interface";
const ANIMATIONS: &str = "enable-animations";

/// Start one observer for the runtime. Every card samples the last known value.
pub fn watch_reduced_motion() -> impl Fn() -> bool {
    observe(|state| {
        let _ = listen(
            |read| state.initialize(read),
            {
                let state = state.clone();
                move |group, key, value| state.apply(group, key, value)
            },
            || state.facts.strong_count() != 0,
        );
    })
}

fn observe(worker: impl FnOnce(Preference) + Send + 'static) -> impl Fn() -> bool {
    let facts = Arc::new(Mutex::new(MotionFacts::default()));
    let state = Preference {
        facts: Arc::downgrade(&facts),
    };
    let _ = std::thread::Builder::new()
        .name("notice-motion".into())
        .spawn(move || worker(state));
    move || {
        let facts = facts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reduced_motion_from_sources(facts.portal, facts.gnome_animations)
    }
}

#[derive(Default)]
struct MotionFacts {
    portal: Option<u32>,
    gnome_animations: Option<bool>,
}

#[derive(Clone)]
struct Preference {
    facts: Weak<Mutex<MotionFacts>>,
}

impl Preference {
    fn initialize(&self, mut read: impl FnMut(&str, &str) -> Option<Setting>) {
        let portal =
            read(APPEARANCE, MOTION).and_then(|value| cast::<u32>(value.0.as_ref()).copied());
        if let Some(value) = portal {
            self.apply(APPEARANCE, MOTION, &value);
        }
        if should_read_gnome_motion_fallback(portal)
            && let Some(value) = read(GNOME, ANIMATIONS)
        {
            self.apply(GNOME, ANIMATIONS, value.0.as_ref());
        }
    }

    fn apply(&self, namespace: &str, key: &str, value: &(dyn RefArg + 'static)) {
        let Some(facts) = self.facts.upgrade() else {
            return;
        };
        let mut facts = facts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (namespace, key) {
            (APPEARANCE, MOTION) => {
                if let Some(&value) = cast::<u32>(value) {
                    facts.portal = Some(value);
                }
            }
            (GNOME, ANIMATIONS) => {
                if let Some(&value) = cast::<bool>(value) {
                    facts.gnome_animations = Some(value);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::Variant;
    use std::{sync::mpsc, time::Duration};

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
    fn a_delayed_portal_value_overrides_the_conflicting_gnome_fallback() {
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
        state.apply(APPEARANCE, MOTION, &2_u32);
        state.apply(GNOME, ANIMATIONS, &false);
        assert!(!show());
        state.apply(APPEARANCE, MOTION, &1_u32);
        assert!(show());
    }

    #[test]
    fn shows_return_the_default_until_the_delayed_portal_answer_arrives() {
        let (release, wait) = mpsc::channel();
        let (started, pending) = mpsc::channel();
        let (initialized, finished) = mpsc::channel();
        let show = observe(move |state| {
            state.initialize(|_, _| {
                started.send(()).unwrap();
                let _ = wait.recv_timeout(Duration::from_secs(5));
                Some(Variant(Box::new(1_u32)))
            });
            initialized.send(()).unwrap();
        });
        pending.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!show());
        assert!(!show());
        release.send(()).unwrap();
        finished.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(show());
    }
}
