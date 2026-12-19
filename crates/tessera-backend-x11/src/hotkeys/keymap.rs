// SPDX-License-Identifier: GPL-3.0-or-later
//! The server keymap and the lock-modifier masks every passive grab repeats.

use super::*;

/// The modifier bits the server gives CapsLock, NumLock and ScrollLock, in
/// that order. Upstream xfwm4-4.20.0 resolves these dynamically in `initModifiers`
/// (`src/keyboard.c:290-370`) using `XGetModifierMapping` and `XGetKeyboardMapping`.
/// A passive grab must be installed for every combination of them
/// (`keyboard::lock_variants_with_caps`), mirroring xfwm4's lock variant expansion
/// (`src/keyboard.c:169-198`), or it misses the key while one is on.
///
/// `mapping` is the full [`keyboard_mapping`] the caller already holds, so no
/// keycode costs a round trip of its own.
pub(crate) fn lock_modifier_masks(
    connection: &RustConnection,
    mapping: &x11rb::protocol::xproto::GetKeyboardMappingReply,
) -> Result<(u16, u16, u16), BackendError> {
    let reply = connection
        .get_modifier_mapping()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?
        .reply()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?;
    Ok(lock_masks(
        &reply.keycodes,
        reply.keycodes_per_modifier(),
        connection.setup().min_keycode,
        mapping.keysyms_per_keycode,
        &mapping.keysyms,
    ))
}

/// [`lock_modifier_masks`] over the replies: `keysyms` holds
/// `keysyms_per_keycode` entries for every keycode from `min_keycode` on.
pub(super) fn lock_masks(
    modifier_keycodes: &[u8],
    per_modifier: u8,
    min_keycode: u8,
    keysyms_per_keycode: u8,
    keysyms: &[u32],
) -> (u16, u16, u16) {
    let stride = usize::from(keysyms_per_keycode);
    let mut masks = (0, 0, 0);
    for (index, row) in modifier_rows(modifier_keycodes, per_modifier).enumerate() {
        for &keycode in row.iter().filter(|&&keycode| keycode != 0) {
            let Some(first) = usize::from(keycode).checked_sub(usize::from(min_keycode)) else {
                continue;
            };
            if let Some(keysyms) = keysyms.get(first * stride..(first + 1) * stride) {
                keyboard::add_lock_keysyms(&mut masks, index, keysyms);
            }
        }
    }
    masks
}

/// The keysyms of every keycode the server has, from `min_keycode` on.
pub(crate) fn keyboard_mapping(
    connection: &RustConnection,
) -> Result<x11rb::protocol::xproto::GetKeyboardMappingReply, BackendError> {
    let setup = connection.setup();
    let count = setup
        .max_keycode
        .saturating_sub(setup.min_keycode)
        .saturating_add(1);
    connection
        .get_keyboard_mapping(setup.min_keycode, count)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))?
        .reply()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
        ))
}

#[cfg(test)]
pub(super) mod lock_mask_tests {
    use super::super::lock_masks;

    const CAPS_LOCK: u32 = 0xffe5;
    const NUM_LOCK: u32 = 0xff7f;
    const SCROLL_LOCK: u32 = 0xff14;

    /// Keycodes 8.. with two keysyms each: 9 = Caps_Lock, 10 = Num_Lock
    /// (second column), 11 = Scroll_Lock, 12 = Scroll_Lock that no modifier uses.
    fn keysyms() -> Vec<u32> {
        vec![
            0x61,
            0, // 8
            CAPS_LOCK,
            0, // 9
            0x62,
            NUM_LOCK, // 10
            SCROLL_LOCK,
            0, // 11
            SCROLL_LOCK,
            0, // 12
        ]
    }

    #[test]
    fn the_masks_are_the_modifier_bits_of_the_lock_keys() {
        // Two keycodes per modifier; Lock = bit 1, Mod2 = bit 4, Mod5 = bit 7.
        let mut modifiers = vec![0_u8; 16];
        modifiers[2] = 9; // Lock: Caps_Lock
        modifiers[8] = 10; // Mod2: Num_Lock
        modifiers[15] = 11; // Mod5: Scroll_Lock
        assert_eq!(
            lock_masks(&modifiers, 2, 8, 2, &keysyms()),
            (1 << 1, 1 << 4, 1 << 7)
        );
    }

    #[test]
    fn a_keycode_that_no_modifier_names_sets_no_bit() {
        let modifiers = vec![0_u8; 16];
        assert_eq!(lock_masks(&modifiers, 2, 8, 2, &keysyms()), (0, 0, 0));
    }

    #[test]
    fn a_keycode_outside_the_mapping_is_skipped() {
        let mut modifiers = vec![0_u8; 16];
        modifiers[2] = 7; // below min_keycode
        modifiers[8] = 200; // beyond the mapping
        assert_eq!(lock_masks(&modifiers, 2, 8, 2, &keysyms()), (0, 0, 0));
    }
}
