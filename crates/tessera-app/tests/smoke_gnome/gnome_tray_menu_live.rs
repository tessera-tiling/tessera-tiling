// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu as the panel of GNOME Shell draws it: opened with the pointer, walked with the keys
//! and read through the accessible objects of the Shell.

use std::sync::{Arc, Mutex};

use tessera_app::platform::gnome::GnomeShellIndicator;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;
use tessera_backend_test_support::live_session::needs_disposable_desktop;
use tessera_ui::Design;

use crate::common::test_env;
use crate::gnome_live::{connect, socket};
use crate::gnome_swap_offer_live::{ensure_clean_shell, shell, shell_value};

#[path = "../smoke_shared/tray_menu.rs"]
mod menu;
use menu::{Entry, Key, Panel};

/// The middle of the icon, as the only one of a list; an empty list while the panel has none.
const ICONS: &str = r"(() => {
    const button = Main.panel.statusArea['tessera-indicator'];
    if (!button?.mapped || !button.width) return [];
    const [x, y] = button.get_transformed_position();
    return [[x + button.width / 2, y + button.height / 2].map(Math.round)];
})()";

const MENUS: &str = r"(() => {
    const { CHECKED, SENSITIVE } = imports.gi.Atk.StateType;
    const open = [];
    const read = menu => {
        if (!menu?.isOpen) return;
        const items = menu._getMenuItems();
        open.push(items.filter(item => item.label?.text).map(item => {
            const node = item.get_accessible(), states = node.ref_state_set();
            const name = node.get_name() || item.label_actor.get_accessible().get_name();
            return [name, states.contains_state(CHECKED), states.contains_state(SENSITIVE)];
        }));
        for (const item of items) read(item.menu);
    };
    read(Main.panel.statusArea['tessera-indicator']?.menu);
    return open;
})()";

const FOCUS: &str = "global.stage.get_key_focus()?.label?.text ?? null";

/// What the Shell answers to `code`. The answer comes as numbers, because `gdbus` prints a text in
/// the character set of the session.
fn ask<T: serde::de::DeserializeOwned>(code: &str) -> T {
    let said = shell_value(&format!(
        "new TextEncoder().encode(JSON.stringify({code})).join()"
    ));
    let bytes: Vec<u8> = said
        .split(',')
        .map(|byte| byte.parse().expect("a byte of the answer"))
        .collect();
    serde_json::from_slice(&bytes).expect("the answer of the Shell")
}

struct ShellPanel {
    pointer: Pointer,
    /// The entry that had the keyboard before the last key.
    before: Option<String>,
}

impl Panel for ShellPanel {
    fn icons(&mut self) -> Option<Vec<(i32, i32)>> {
        Some(ask(ICONS))
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        self.pointer.press_at(x, y);
        self.pointer.release_at(x, y);
    }

    fn menus(&mut self) -> Vec<Vec<Entry>> {
        ask(MENUS)
    }

    fn press(&mut self, key: Key) {
        self.before = ask(FOCUS);
        let symbol = match key {
            Key::Down => "Down",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Escape => "Escape",
        };
        shell(&format!(
            "(() => {{ const {{ Clutter, GLib }} = imports.gi; const backend = global.stage.context?.get_backend() ?? Clutter.get_default_backend(); const keys = global.__tesseraKeys ??= backend.get_default_seat().create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE); for (const state of [Clutter.KeyState.PRESSED, Clutter.KeyState.RELEASED]) keys.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_{symbol}, state); return true; }})()"
        ));
    }

    fn focus(&mut self) -> Option<String> {
        ask::<Option<String>>(FOCUS).filter(|now| self.before.as_ref() != Some(now))
    }
}

#[test]
#[ignore = "requires the disposable GNOME session"]
fn the_open_tray_menu_is_the_menu_of_the_core() {
    const TEST: &str = "the_open_tray_menu_is_the_menu_of_the_core";
    if !test_env::require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    needs_disposable_desktop(TEST);
    ensure_clean_shell();
    let dir = tempfile::tempdir().expect("a directory for the pointer");
    let mut panel = ShellPanel {
        pointer: Pointer::start(dir.path()),
        before: None,
    };
    test_env::admit_live_peer();
    let (client, _) = connect(&socket());
    let indicator = GnomeShellIndicator::new(Arc::new(Mutex::new(client)));
    let provider = tessera_ui_platform_freedesktop::gnome_indicator_tray(Arc::new(indicator));
    menu::the_open_menu_is_the_menu_of_the_core(&mut panel, &*provider, Design::Gnome);
}
