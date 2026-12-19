// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! A pure XKB group switch and a keymap edit must reach the session as
//! `KeyboardLayoutChanged`.
//!
//! `XkbLockGroup` changes the group without any core `MappingNotify`, so the
//! session has to select the XKB events itself. The
//! keymap edit keeps the group unchanged: it is the regression for the
//! `XkbMapNotify` components the session selects.

use crate::common;

use tessera_backend::BackendEvent;
use x11rb::connection::Connection;
use x11rb::protocol::xkb;
use x11rb::protocol::xproto::ConnectionExt as _;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn locking_another_xkb_group_reports_a_keyboard_layout_change() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let display = common::display();
    let _restore = common::restore_xkb_layout(&display);
    let status = std::process::Command::new("setxkbmap")
        .args(["-display", &display, "-layout", "us,de"])
        .status()
        .expect("run setxkbmap");
    assert!(status.success(), "setxkbmap us,de failed: {status}");

    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    let session = registry.select(None).expect("live Xfwm4 session");
    // What the session selected before this test acted is not under test.
    let _ = session.events().expect("drain startup events");

    let (connection, _) = common::connect();
    common::lock_group(&connection, xkb::Group::M2).expect("lock group 2");

    let mut seen = Vec::new();
    common::wait_until(
        "KeyboardLayoutChanged after XkbLockGroup",
        common::DEADLINE,
        || {
            seen.extend(session.events().expect("drain events"));
            seen.clone()
        },
        |events| events.contains(&BackendEvent::KeyboardLayoutChanged),
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn changing_the_keymap_without_a_group_change_reports_a_keyboard_layout_change() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let display = common::display();

    let registry = tessera_backend_x11::registry();
    assert_eq!(registry.ids(), vec![tessera_backend_x11::XFWM4_SLUG]);
    let session = registry.select(None).expect("live Xfwm4 session");
    // What the session selected before this test acted is not under test.
    let _ = session.events().expect("drain startup events");

    let (connection, _) = common::connect();
    let setup = connection.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let mapping = connection
        .get_keyboard_mapping(min, max - min + 1)
        .expect("send GetKeyboardMapping")
        .reply()
        .expect("GetKeyboardMapping reply");
    let per = usize::from(mapping.keysyms_per_keycode);
    let row = mapping
        .keysyms
        .chunks(per)
        .position(|keysyms| keysyms.iter().all(|&keysym| keysym == 0))
        .expect("the test keymap has a keycode without symbols");
    let keycode = min + row as u8;
    let original = mapping.keysyms[row * per..(row + 1) * per].to_vec();
    let mut edited = original.clone();
    edited[0] = 0x61; // the keysym `a`

    let _restore = common::restore_keycode(display, keycode, mapping.keysyms_per_keycode, original);
    connection
        .change_keyboard_mapping(1, keycode, mapping.keysyms_per_keycode, &edited)
        .expect("send ChangeKeyboardMapping")
        .check()
        .expect("change the keymap");

    let mut seen = Vec::new();
    common::wait_until(
        "KeyboardLayoutChanged after a keymap edit",
        common::DEADLINE,
        || {
            seen.extend(session.events().expect("drain events"));
            seen.clone()
        },
        |events| events.contains(&BackendEvent::KeyboardLayoutChanged),
    );
}
