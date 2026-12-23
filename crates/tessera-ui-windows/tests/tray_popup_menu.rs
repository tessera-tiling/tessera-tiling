// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as a reader meets it: a right click on the notification-area icon (the shell's
//! `WM_CONTEXTMENU` callback) opens the core's menu as a popup on screen at the cursor, with no
//! preferences window running, and Escape closes it. The icon thread and its popup are the real
//! ones; the reader's hand is the shell's callback message, the keyboard and UI Automation.
//! Needs a Windows desktop session. Off Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::uia::{
    desktop_collapse, desktop_expand, desktop_has_menu_item_containing, desktop_invoke,
    desktop_menu_chosen, desktop_menu_state, wait_until,
};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::{TrayError, TrayFailure};
use tessera_ui::{TrayHost, TrayMenuModel, TrayShortcut};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CONTEXTMENU, WM_USER};
use windows::core::{PCWSTR, w};

const APPEAR: Duration = Duration::from_secs(20);

/// `MAKELPARAM(WM_CONTEXTMENU, 1)`: the `NOTIFYICON_VERSION_4` callback of a right click on icon 1.
const TRAY_RIGHT_CLICK: isize = ((1 << 16) | WM_CONTEXTMENU as i32) as isize;
/// The message the reactor's notification-icon window takes as the icon's callback.
const WM_TRAY_EVENT: u32 = WM_USER + 1;

/// The reactor's hidden window behind the notification icon.
fn tray_host() -> Option<windows::Win32::Foundation::HWND> {
    // SAFETY: plain lookup of a top-level window by its title.
    unsafe { FindWindowW(PCWSTR::null(), w!("windows-notifyicon")) }
        .ok()
        .filter(|host| !host.0.is_null())
}

#[test]
fn a_tray_right_click_opens_the_popup_menu_and_escape_closes_it() {
    let _live = crate::common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    // The tray the app publishes, with the shortcut hint of a bound "Arrange windows";
    // the label of its first plain action is what the menu shows.
    let tray_model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
        .with_toggle_shortcut(TrayShortcut::parse("<Super><Alt>t"));
    let tree = tray_menu(&tray_model);
    let items = tray_items(&tree, &localizer);
    let label = items
        .iter()
        .find(|item| item.is_enabled() && !item.is_separator() && !item.is_submenu())
        .map(|item| item.label.clone())
        .expect("the tray menu has a plain action");
    let submenus: Vec<String> = items
        .iter()
        .filter(|item| item.is_submenu())
        .map(|item| item.label.clone())
        .collect();
    let checked: Vec<String> = items
        .iter()
        .flat_map(|item| item.submenu.iter())
        .filter(|entry| entry.checked)
        .map(|entry| entry.label.clone())
        .collect();
    assert!(!submenus.is_empty(), "the tray menu has submenus");
    assert!(!checked.is_empty(), "one layout choice is checked");
    let actions = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&actions);
    let _tray = match adapter.create_tray(
        tray_model.icon(),
        &tree,
        Arc::new(Localizer::with_locale("en")),
        Arc::new(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        }),
        DrawnValues::DEFAULT,
    ) {
        Err(TrayError::ServiceUnavailable(TrayFailure::Host(_))) => {
            eprintln!("SKIP tray_popup_menu: the WinUI shell cannot run in this session");
            return;
        }
        result => result.expect("the tray icon is created"),
    };
    let host = wait_until(APPEAR, tray_host).expect("the tray host window exists");

    assert!(
        !desktop_has_menu_item_containing(&label),
        "no menu is open before the click"
    );
    // The shell's callback of a right click on the icon.
    // SAFETY: `host` is the live tray window; the message carries no pointer.
    unsafe {
        PostMessageW(
            Some(host),
            WM_TRAY_EVENT,
            WPARAM(0),
            LPARAM(TRAY_RIGHT_CLICK),
        )
    }
    .expect("the callback is posted");
    let opened = wait_until(APPEAR, || {
        desktop_has_menu_item_containing(&label).then_some(())
    });
    eprintln!("PROBE label={label:?} tray_right_click_opens_popup={opened:?}");
    assert!(
        opened.is_some(),
        "the tray's right click opens the menu ({label:?})"
    );

    // The open flyout exposes every item through UI Automation: the leaf carries its
    // neutral-tree name and enabled state, each submenu keeps its children, and the
    // checked layout choice reports its toggle state.
    let (name, enabled) =
        desktop_menu_state(&label).expect("the open flyout names its action through UI Automation");
    assert_eq!(name, label, "the flyout keeps the neutral-tree label");
    assert!(enabled, "the plain action is enabled");
    for submenu in &submenus {
        assert!(
            desktop_menu_state(submenu).is_some(),
            "the open flyout names the {submenu:?} submenu"
        );
        assert!(desktop_expand(submenu), "the {submenu:?} submenu expands");
        // The expanded items live in the submenu's own popup: each one is reached by its
        // neutral-tree label, and the chosen layout reports its checked state.
        let entries = items
            .iter()
            .find(|item| item.label == *submenu)
            .map(|item| item.submenu.clone())
            .expect("the submenu is in the tray menu");
        for entry in entries.iter().filter(|entry| !entry.is_separator()) {
            let found = wait_until(APPEAR, || desktop_menu_state(&entry.label))
                .unwrap_or_else(|| panic!("the {submenu:?} submenu shows {:?}", entry.label));
            assert_eq!(
                found.0, entry.label,
                "the entry keeps the neutral-tree label"
            );
            if entry.checked {
                assert_eq!(
                    desktop_menu_chosen(&entry.label),
                    Some(true),
                    "the selected layout {:?} reports its checked state",
                    entry.label
                );
            }
        }
        assert!(
            desktop_collapse(submenu),
            "the {submenu:?} submenu collapses"
        );
    }
    assert!(desktop_invoke(&label), "invoking the leaf runs its action");
    assert_eq!(
        actions.load(Ordering::SeqCst),
        1,
        "one invocation runs one action"
    );
    press_escape();
    assert!(
        wait_until(APPEAR, || (!desktop_has_menu_item_containing(&label))
            .then_some(()))
        .is_some(),
        "Escape closes the menu"
    );
    let host_after = wait_until(APPEAR, tray_host);
    assert!(
        host_after.is_some(),
        "dismissal leaves the tray icon registered"
    );
}

/// Escape pressed and released through the system input queue.
fn press_escape() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_ESCAPE,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    // SAFETY: a two-event input array of the size passed.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    assert_eq!(sent, 2, "Escape is sent");
}
