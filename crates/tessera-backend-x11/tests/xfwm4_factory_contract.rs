// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The production `Xfwm4BackendFactory`: which sessions it serves, and that
//! what it declares is what the session it opens exposes.

use tessera_backend::{BackendRegistry, BackendSlug, SessionFacts};
use tessera_backend_x11::XFWM4_SLUG;
use tessera_backend_x11::Xfwm4BackendFactory;

static FACTORY: Xfwm4BackendFactory = Xfwm4BackendFactory;

fn served_ids(facts: &SessionFacts<'_>) -> Vec<BackendSlug> {
    BackendRegistry::new()
        .register(&FACTORY)
        .for_session(facts)
        .ids()
}

fn facts<'a>(
    desktop: Option<&'a str>,
    session_type: Option<&'a str>,
    display: Option<&'a str>,
) -> SessionFacts<'a> {
    SessionFacts::default()
        .with_desktop(desktop)
        .with_session_type(session_type)
        .with_display(display)
}

#[test]
fn xfwm4_serves_an_xfce_or_unset_desktop_on_x11_only() {
    let served = vec![XFWM4_SLUG];
    let cases: [(SessionFacts<'_>, bool, &str); 10] = [
        (
            facts(Some("XFCE"), Some("x11"), Some(":0")),
            true,
            "xfce on x11",
        ),
        (
            facts(Some("xfce"), Some("x11"), None),
            true,
            "case-insensitive desktop",
        ),
        (
            facts(Some("ubuntu:XFCE"), Some("x11"), Some(":0")),
            true,
            "xfce in a list",
        ),
        (facts(None, Some("x11"), None), true, "unset desktop on x11"),
        (
            facts(None, None, Some(":0")),
            true,
            "no session type, but a display",
        ),
        (
            facts(None, Some("tty"), Some(":0")),
            true,
            "tty with a display",
        ),
        (facts(None, None, None), false, "no display facts"),
        (
            facts(Some("XFCE"), Some("wayland"), Some(":0")),
            false,
            "xfce on wayland",
        ),
        (
            facts(Some("GNOME"), Some("x11"), Some(":0")),
            false,
            "gnome on x11",
        ),
        (
            facts(Some("KDE"), Some("x11"), Some(":0")),
            false,
            "kde on x11",
        ),
    ];
    for (facts, serves, why) in cases {
        let ids = served_ids(&facts);
        assert_eq!(ids == served, serves, "{why}: {ids:?}");
        assert!(serves || ids.is_empty(), "{why}: {ids:?}");
    }
}
