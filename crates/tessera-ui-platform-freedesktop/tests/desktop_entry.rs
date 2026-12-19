// SPDX-License-Identifier: GPL-3.0-or-later
//! The `[Desktop Entry]` parser: which key disables an autostart entry, and what it rejects.
#![cfg(target_os = "linux")]

use tessera_ui_platform_freedesktop::{DesktopEntry, DesktopEntryError};

#[test]
fn hidden_is_the_only_key_that_disables_an_autostart_entry() {
    let hidden = DesktopEntry::parse("[Desktop Entry]\nType=Application\nHidden=true\n")
        .expect("the entry must parse");

    assert!(hidden.is_hidden());
    assert!(
        !hidden.autostart_enabled(),
        "Hidden=true is the key xfce4-session honours to skip an entry"
    );

    let gnome_disabled =
        DesktopEntry::parse("[Desktop Entry]\nType=Application\nX-GNOME-Autostart-enabled=false\n")
            .expect("the entry must parse");

    assert!(
        gnome_disabled.autostart_enabled(),
        "xfce4-session 4.20 does not read the GNOME autostart key"
    );
}

#[test]
fn desktop_entry_parser_rejects_malformed_input() {
    assert_eq!(
        DesktopEntry::parse("Type=Application\n"),
        Err(DesktopEntryError::MissingGroup)
    );
    assert_eq!(
        DesktopEntry::parse("[Desktop Entry]\nbroken line\n"),
        Err(DesktopEntryError::MalformedLine(2))
    );

    let entry = DesktopEntry::parse("[Desktop Entry]\nType=Application\nName[pt_BR]=Tessera\n")
        .expect("localized keys are kept as written");

    assert_eq!(entry.get("Name[pt_BR]"), Some("Tessera"));
    assert_eq!(
        entry.require("Exec"),
        Err(DesktopEntryError::MissingKey("Exec".to_owned()))
    );
}
