// SPDX-License-Identifier: GPL-3.0-or-later
//! Holds the real tray popup open, with its layout submenu expanded, for a screen capture under
//! the live system accent (the tray tile of task 3.5c). The capture script sets the accent, runs
//! this test with `TESSERA_TRAY_OPEN` (a file the test creates once the menu shows) and
//! `TESSERA_TRAY_DONE` (a file the script creates once it has the picture), and scans the picture.
//! Without both variables the test is UNRUN. Needs a Windows desktop session; off Windows this
//! file is empty.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::uia::{desktop_has_menu_item_containing, tray_icon_center, wait_until};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items, tray_menu};
use tessera_ui::{TrayHost, TrayMenuModel};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_DOWN,
    VK_ESCAPE, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

const APPEAR: Duration = Duration::from_secs(20);
const HOLD: Duration = Duration::from_secs(120);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_popup_stays_open_with_its_layout_tiles_for_a_capture() {
    let (Some(open), Some(done)) = (
        std::env::var_os("TESSERA_TRAY_OPEN"),
        std::env::var_os("TESSERA_TRAY_DONE"),
    ) else {
        // A skip, not an exit: the smoke binary runs every live test of the profile after it.
        tessera_ui_test_support::test_support::test_env::skip(
            "the_tray_popup_stays_open_with_its_layout_tiles_for_a_capture",
            "set TESSERA_TRAY_OPEN and TESSERA_TRAY_DONE to hold the popup open",
        );
        return;
    };
    let _live = crate::common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let layouts = vec![LayoutId::Grid, LayoutId::Row, LayoutId::Column];
    let tray_model = TrayMenuModel::new(true, LayoutId::Grid, layouts);
    let tree = tray_menu(&tray_model);
    let items = tray_items(&tree, &localizer);
    let label = items
        .iter()
        .find(|item| item.is_enabled() && !item.is_separator() && !item.is_submenu())
        .map(|item| item.label.clone())
        .expect("the tray menu has a plain action");
    let submenu = items
        .iter()
        .find(|item| item.is_submenu() && item.submenu.iter().any(|entry| entry.checked))
        .map(|item| item.label.clone())
        .expect("the tray menu has a layout submenu with a checked choice");
    let _tray = adapter
        .create_tray(
            tray_model.icon(),
            &tree,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
            DrawnValues::DEFAULT,
        )
        .expect("the tray icon is created");
    let tooltip = tooltip_text(&tree, &Localizer::with_locale("en"));
    let (x, y) = wait_until(APPEAR, || tray_icon_center(&tooltip))
        .expect("the shell shows the tray icon (a notification-area button named by the tooltip)");
    // The icon belongs to the WinUI shell: a real right click on it, through the input queue.
    // SAFETY: plain cursor move to a point on the desktop.
    unsafe { SetCursorPos(x, y) }.expect("the pointer moves onto the icon");
    mouse_right_click();
    assert!(
        wait_until(APPEAR, || desktop_has_menu_item_containing(&label)
            .then_some(()))
        .is_some(),
        "the tray's right click opens the menu ({label:?})"
    );
    // The keyboard opens the layout submenu: its choices carry the layout tiles the accent colours.
    let position = items
        .iter()
        .filter(|item| !item.is_separator())
        .position(|item| item.label == submenu)
        .expect("the submenu is in the menu");
    for _ in 0..=position {
        press(VK_DOWN);
    }
    press(VK_RIGHT);
    std::thread::sleep(Duration::from_millis(800));
    std::fs::write(&open, b"open").expect("the open marker is written");
    wait_until(HOLD, || std::path::Path::new(&done).exists().then_some(()))
        .expect("the capture script signals it has the picture");
    press(VK_ESCAPE);
}

/// A right click at the pointer, through the system input queue.
fn mouse_right_click() {
    let button = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [button(MOUSEEVENTF_RIGHTDOWN), button(MOUSEEVENTF_RIGHTUP)];
    // SAFETY: a two-event input array of the size passed.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    assert_eq!(sent, 2, "the click is sent");
}

/// A key pressed and released through the system input queue.
fn press(vk: VIRTUAL_KEY) {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    // SAFETY: a two-event input array of the size passed.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    assert_eq!(sent, 2, "the key is sent");
}
