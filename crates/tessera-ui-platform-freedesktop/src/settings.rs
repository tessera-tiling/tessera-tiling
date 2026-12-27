// SPDX-License-Identifier: GPL-3.0-or-later
//! Appearance facts from the FreeDesktop Settings portal.

use dbus::{
    arg::{RefArg, Variant, cast},
    blocking::Connection,
    message::MatchRule,
};
use std::sync::{
    Once,
    atomic::{AtomicBool, Ordering},
};
use tessera_ui::toolkit::appearance::{
    SETTINGS_PORTAL_POLL_INTERVAL, SETTINGS_PORTAL_READ_TIMEOUT,
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
pub(crate) const APPEARANCE: &str = "org.freedesktop.appearance";
const CONTRAST: &str = "contrast";

pub(crate) type Setting = Variant<Box<dyn RefArg>>;

/// The last contrast preference reported by the portal. Rendering never waits for D-Bus.
pub fn prefers_high_contrast() -> bool {
    static START: Once = Once::new();
    static HIGH: AtomicBool = AtomicBool::new(false);

    START.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("appearance-contrast".into())
            .spawn(|| {
                let apply = |group: &str, key: &str, value: &(dyn RefArg + 'static)| {
                    if (group, key) == (APPEARANCE, CONTRAST)
                        && let Some(&value) = cast::<u32>(value)
                    {
                        HIGH.store(value == 1, Ordering::Relaxed);
                    }
                };
                let _ = listen(
                    |read| {
                        if let Some(value) = read(APPEARANCE, CONTRAST) {
                            apply(APPEARANCE, CONTRAST, value.0.as_ref());
                        }
                    },
                    apply,
                    || true,
                );
            });
    });

    HIGH.load(Ordering::Relaxed)
}

pub(crate) fn listen(
    initialize: impl FnOnce(&dyn Fn(&str, &str) -> Option<Setting>),
    mut changed: impl FnMut(&str, &str, &(dyn RefArg + 'static)) + Send + 'static,
    watching: impl Fn() -> bool,
) -> Result<(), dbus::Error> {
    let bus = Connection::new_session()?;
    let rule = MatchRule::new_signal(SETTINGS, "SettingChanged")
        .with_sender(PORTAL)
        .with_path(PATH);
    bus.add_match::<(String, String, Setting), _>(rule, move |(group, key, value), _, _| {
        changed(&group, &key, value.0.as_ref());
        true
    })?;

    // Subscribe first so a change during ReadOne is queued for process().
    let portal = bus.with_proxy(PORTAL, PATH, SETTINGS_PORTAL_READ_TIMEOUT);
    initialize(&|group, key| {
        let reply: Result<(Setting,), _> = portal.method_call(SETTINGS, "ReadOne", (group, key));
        reply.ok().map(|(value,)| value)
    });
    while watching() {
        bus.process(SETTINGS_PORTAL_POLL_INTERVAL)?;
    }
    Ok(())
}
