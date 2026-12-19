// SPDX-License-Identifier: GPL-3.0-or-later
//! The key grammar the Shortcuts recorder peer uses ([`keys`]): a key press becomes a combination
//! in GTK syntax (`<Alt><Shift>space`), the one `PreferencesChange::SetShortcut` carries, and
//! the combination reads on the caps the Mac way (`⌥ ⇧ Space`). The grammar is OS-neutral
//! logic, tested on every host.

mod keys;

pub use keys::{KEYS, chord_key};

/// A key equivalent of the main menu (`AppMenuModel::MENU`: Quit, Close, Hide, Minimize,
/// Preferences, Copy, ...): the menu of every app answers it, and a global hotkey on it
/// would take it from all of them. The system list the session reads
/// (`CopySymbolicHotKeys`) does not hold these.
pub fn app_menu_chord(accelerator: &str) -> bool {
    use tessera_ui::preferences::chord::{ChordKey, parse_accelerator};
    use tessera_ui::tray::app_menu::{AppMenuEntry, AppMenuModel};
    let Some((mods, chord)) = parse_accelerator(accelerator) else {
        return false;
    };
    mods.super_key
        && !mods.control
        && AppMenuModel::MENU
            .iter()
            .flat_map(|submenu| submenu.entries)
            .any(|entry| {
                let AppMenuEntry::Item(spec) = entry else {
                    return false;
                };
                let key: &str = spec.key;
                let named = if key == "," { "comma" } else { key };
                !key.is_empty()
                    && (spec.shift, spec.option) == (mods.shift, mods.alt)
                    && ChordKey::from_name(named) == Some(chord)
            })
}
