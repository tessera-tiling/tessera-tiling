// SPDX-License-Identifier: GPL-3.0-or-later
//! Key names and modifiers in the numbers `RegisterHotKey` takes.

use tessera_core::actions::keys::neutral_key;

// `RegisterHotKey` modifier flags (winuser.h `MOD_*`).
pub(crate) const MOD_ALT: u32 = 0x0001;
pub(crate) const MOD_CONTROL: u32 = 0x0002;
pub(crate) const MOD_SHIFT: u32 = 0x0004;
pub(crate) const MOD_WIN: u32 = 0x0008;

// Virtual-key codes (winuser.h `VK_*`). Digits and letters are their own code.
const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_RETURN: u32 = 0x0D;
pub(crate) const VK_ESCAPE: u32 = 0x1B; // pinned to the SDK value in `system/pick_hooks.rs`
const VK_SPACE: u32 = 0x20;
const VK_PRIOR: u32 = 0x21; // Page Up
const VK_NEXT: u32 = 0x22; // Page Down
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_INSERT: u32 = 0x2D;
const VK_DELETE: u32 = 0x2E;
const VK_0: u32 = 0x30;
const VK_9: u32 = 0x39;
const VK_A: u32 = 0x41;
const VK_Z: u32 = 0x5A;
const VK_F1: u32 = 0x70;
const VK_OEM_1: u32 = 0xBA;
const VK_OEM_PLUS: u32 = 0xBB;
const VK_OEM_COMMA: u32 = 0xBC;
const VK_OEM_MINUS: u32 = 0xBD;
const VK_OEM_PERIOD: u32 = 0xBE;
const VK_OEM_2: u32 = 0xBF;
const VK_OEM_3: u32 = 0xC0;
const VK_OEM_4: u32 = 0xDB;
const VK_OEM_5: u32 = 0xDC;
const VK_OEM_6: u32 = 0xDD;
const VK_OEM_7: u32 = 0xDE;

/// The Win32 virtual-key code for a configured key name, or `None` when the name has no code
/// (`RegisterHotKey` takes virtual keys, not characters: `j` is 0x4A, not its ASCII code 0x6A).
///
/// VK_OEM_PLUS/MINUS/COMMA/PERIOD are layout independent, but VK_OEM_1/2/3/4/5/6/7 (`;` `/`
/// `` ` `` `[` `\` `]` `'`) are US-layout positions: Microsoft documents them as "can vary by
/// keyboard". X11 instead resolves the character through the live keymap. Shifted characters
/// (`!`, `{`, `_`...) have no code of their own and stay unresolved.
// shortcut: the US-layout codes, upgrade to `VkKeyScanExW` at registration to follow the layout.
pub(crate) fn virtual_key(name: &str) -> Option<u32> {
    let lower = neutral_key(name);
    let mut chars = lower.chars();
    match (chars.next(), chars.next()) {
        (Some(c @ 'a'..='z'), None) => return Some(c.to_ascii_uppercase() as u32),
        (Some(c @ '0'..='9'), None) => return Some(c as u32),
        _ => {}
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(VK_F1 + n - 1);
    }
    match lower.as_str() {
        "backspace" => Some(VK_BACK),
        "tab" => Some(VK_TAB),
        "return" => Some(VK_RETURN),
        "escape" => Some(VK_ESCAPE),
        "space" => Some(VK_SPACE),
        "left" => Some(VK_LEFT),
        "up" => Some(VK_UP),
        "right" => Some(VK_RIGHT),
        "down" => Some(VK_DOWN),
        "delete" => Some(VK_DELETE),
        "insert" => Some(VK_INSERT),
        "home" => Some(VK_HOME),
        "end" => Some(VK_END),
        "page_up" => Some(VK_PRIOR),
        "page_down" => Some(VK_NEXT),
        "minus" => Some(VK_OEM_MINUS),
        "equal" => Some(VK_OEM_PLUS),
        "bracketleft" => Some(VK_OEM_4),
        "bracketright" => Some(VK_OEM_6),
        "comma" => Some(VK_OEM_COMMA),
        "period" => Some(VK_OEM_PERIOD),
        "semicolon" => Some(VK_OEM_1),
        "slash" => Some(VK_OEM_2),
        "grave" => Some(VK_OEM_3),
        "backslash" => Some(VK_OEM_5),
        "apostrophe" => Some(VK_OEM_7),
        _ => None,
    }
}

/// Virtual keys that type a character on the US layout: space, digits, letters, OEM punctuation.
pub(crate) fn types_text(vk: u32) -> bool {
    matches!(
        vk,
        VK_SPACE | VK_0..=VK_9 | VK_A..=VK_Z | VK_OEM_1..=VK_OEM_3 | VK_OEM_4..=VK_OEM_7
    )
}

#[cfg(test)]
mod tests {
    use super::types_text;

    #[test]
    fn text_keys_are_told_from_function_and_navigation_keys() {
        for vk in [0x20, 0x30, 0x4A, 0x5A, 0xBA, 0xBD, 0xDC, 0xDE] {
            assert!(types_text(vk), "{vk:#x}");
        }
        for vk in [0x08, 0x0D, 0x1B, 0x25, 0x70, 0x87] {
            assert!(!types_text(vk), "{vk:#x}");
        }
    }
}
