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
