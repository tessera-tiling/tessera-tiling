// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK key events in the neutral grammar: the translator, held modifiers, keys and the keycaps a row shows.

use super::*;

pub(super) struct GtkKeyEvent {
    pub(super) keyval: Key,
    pub(super) keycode: u32,
    pub(super) state: gtk4::gdk::ModifierType,
}

pub(super) struct GtkKeyTranslator;

impl KeyCaptureTranslator<GtkKeyEvent> for GtkKeyTranslator {
    fn translate(&self, event: &GtkKeyEvent) -> Option<RawKeyStroke> {
        if is_modifier(event.keyval) {
            return None;
        }
        let mask = held_modifiers(event.state);
        Some(RawKeyStroke {
            key: neutral_key(event.keyval, event.keycode),
            mods: mods_of(mask),
            pressed: true,
        })
    }
}

/// The press of `keyval` in the neutral grammar: the one key-to-chord map of the toolkit, the
/// recorder and the window's search shortcut both read their presses through it. `None` for a
/// modifier alone.
pub(crate) fn press_of(
    keyval: Key,
    keycode: u32,
    state: gtk4::gdk::ModifierType,
) -> Option<RawKeyStroke> {
    GtkKeyTranslator.translate(&GtkKeyEvent {
        keyval,
        keycode,
        state,
    })
}

/// The modifiers that can be part of a shortcut.
pub(super) fn held_modifiers(state: gtk4::gdk::ModifierType) -> gtk4::gdk::ModifierType {
    state
        & (gtk4::gdk::ModifierType::ALT_MASK
            | gtk4::gdk::ModifierType::CONTROL_MASK
            | gtk4::gdk::ModifierType::SHIFT_MASK
            | gtk4::gdk::ModifierType::SUPER_MASK)
}

/// The modifiers held while the key went down, as the core names them.
pub(crate) fn mods_of(mask: gtk4::gdk::ModifierType) -> ChordMods {
    ChordMods {
        control: mask.contains(gtk4::gdk::ModifierType::CONTROL_MASK),
        alt: mask.contains(gtk4::gdk::ModifierType::ALT_MASK),
        shift: mask.contains(gtk4::gdk::ModifierType::SHIFT_MASK),
        super_key: mask.contains(gtk4::gdk::ModifierType::SUPER_MASK),
    }
}

pub(super) fn is_modifier(keyval: Key) -> bool {
    matches!(
        keyval.name().as_deref(),
        Some(
            "Alt_L"
                | "Alt_R"
                | "Control_L"
                | "Control_R"
                | "Shift_L"
                | "Shift_R"
                | "Super_L"
                | "Super_R"
                | "Meta_L"
                | "Meta_R",
        )
    )
}

/// The neutral key the native press names, as the core's grammar spells it.
pub(super) fn neutral_key(keyval: Key, keycode: u32) -> ChordKey {
    // GTK reports the shifted symbol (Shift+1 as `exclam`); the chord names the unshifted key
    // in group 0 of the layout.
    // Without a key of the layout, a capital (a lock key) still names its letter.
    let key = base_key(keycode).unwrap_or_else(|| keyval.to_lower());
    let Some(name) = key.name() else {
        return ChordKey::Other;
    };
    match name.as_str() {
        // The names of the keypad and of the shifted Tab the core's table spells its way.
        "KP_Tab" | "ISO_Left_Tab" => ChordKey::Named(NamedKey::Tab),
        "KP_Enter" => ChordKey::Named(NamedKey::Return),
        _ => ChordKey::from_name(&name).unwrap_or(ChordKey::Other),
    }
}

/// The key of `keycode` in the first group at level 0.
pub(super) fn base_key(keycode: u32) -> Option<Key> {
    let display = gtk4::gdk::Display::default()?;
    display
        .map_keycode(keycode)?
        .iter()
        .find(|(keymap_key, _)| keymap_key.group() == 0 && keymap_key.level() == 0)
        .map(|(_, key)| *key)
}

/// Whether `button` already displays `keys` as `.keycap` labels joined by plain `+` labels.
pub(super) fn same_keycaps(button: &gtk4::Button, keys: &[String]) -> bool {
    let Some(row) = button.child().and_downcast::<gtk4::Box>() else {
        return false;
    };
    let mut child = row.first_child();
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            let Some(plus) = child.as_ref().and_then(|w| w.downcast_ref::<gtk4::Label>()) else {
                return false;
            };
            if plus.has_css_class("keycap")
                || plus.text().as_str() != tessera_ui::preferences::KEY_JOIN
            {
                return false;
            }
            child = plus.next_sibling();
        }
        let Some(label) = child.as_ref().and_then(|w| w.downcast_ref::<gtk4::Label>()) else {
            return false;
        };
        if !label.has_css_class("keycap") || label.text().as_str() != key.as_str() {
            return false;
        }
        child = label.next_sibling();
    }
    child.is_none()
}

/// Builds a compact horizontal row of `.keycap` pills for `keys`, a `+` between each two
/// (`<kbd>Alt</kbd> + <kbd>Shift</kbd>`).
pub(super) fn keycap_row(keys: &[String]) -> gtk4::Box {
    let row = gtk4::Box::new(
        gtk4::Orientation::Horizontal,
        px(GnomeHig.spacing(Spacing::Tight)),
    );
    row.set_hexpand(false);
    row.set_valign(gtk4::Align::Center);
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            let plus = gtk4::Label::new(Some(tessera_ui::preferences::KEY_JOIN));
            plus.set_valign(gtk4::Align::Center);
            row.append(&plus);
        }
        let cap = gtk4::Label::new(Some(key));
        cap.add_css_class("keycap");
        cap.set_valign(gtk4::Align::Center);
        row.append(&cap);
    }
    row
}

/// The toplevel surface the widget is shown on, once it is realized.
pub(super) fn toplevel_of(widget: &impl IsA<gtk4::Widget>) -> Option<gtk4::gdk::Toplevel> {
    widget.native()?.surface()?.downcast().ok()
}
