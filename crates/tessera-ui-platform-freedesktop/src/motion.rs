// SPDX-License-Identifier: GPL-3.0-or-later
//! The session motion preference exposed by the settings portal.

use dbus::{arg::Variant, blocking::Connection};
use std::time::Duration;

/// Read the current preference, falling back to the older GNOME animation setting.
#[must_use]
pub fn reduced_motion() -> bool {
    let Ok(bus) = Connection::new_session() else {
        return false;
    };
    let portal = bus.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_millis(50),
    );
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    let motion: Result<(Variant<u32>,), _> = portal.method_call(
        SETTINGS,
        "ReadOne",
        ("org.freedesktop.appearance", "reduced-motion"),
    );
    if let Ok((Variant(value),)) = motion {
        return value == 1;
    }
    let animations: Result<(Variant<bool>,), _> = portal.method_call(
        SETTINGS,
        "ReadOne",
        ("org.gnome.desktop.interface", "enable-animations"),
    );
    matches!(animations, Ok((Variant(false),)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn two_shows_share_one_initial_read() {
        let (reads, received) = mpsc::channel();
        let show = observe(move |state| {
            state.apply(APPEARANCE, MOTION, &1_u32);
            reads.send(()).unwrap();
        });
        received.recv_timeout(Duration::from_secs(5)).unwrap();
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
        let show = observe(move |_state| {
            started.send(()).unwrap();
            let _ = wait.recv_timeout(Duration::from_secs(5));
        });
        pending.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!show());
        assert!(!show());
        release.send(()).unwrap();
    }
}
