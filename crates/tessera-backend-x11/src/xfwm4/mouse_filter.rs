// SPDX-License-Identifier: GPL-3.0-or-later
//! X11 pointer decoding: the button mask and the drop position. The hover and warp timing and
//! the focus decision are `tessera_backend::events::drag`.

use tessera_backend::{BackendEvent, DropTarget, WindowId};
use x11rb::protocol::xproto::QueryPointerReply;

/// Core X11 protocol pointer buttons 1-5 occupy modifier mask bits 8-12.
const BUTTON_MASK: u16 = 0x1f00;

/// The bit of core button `detail` in a pointer mask: buttons 1–5 are bits
/// 8–12 ([`BUTTON_MASK`]); any other detail sets none.
pub fn button_mask_for_detail(detail: u8) -> u16 {
    1u16.checked_shl(u32::from(detail) + 7).unwrap_or(0) & BUTTON_MASK
}

/// Core X11 reports buttons 1–5 in bits 8–12 (including wheel buttons).
pub const fn buttons_pressed(mask: u16) -> bool {
    mask & BUTTON_MASK != 0
}

/// The drop of a dragged window, positioned at the pointer's root-window
/// coordinates: X11 can always read the global pointer.
///
/// Takes the whole `QueryPointer` reply, not its two `i16` coordinates, so the
/// caller cannot swap `x` and `y` without the compiler noticing; the order is
/// fixed here, once, and the test below pins it with `x != y`.
pub fn dropped_at(window: WindowId, pointer: &QueryPointerReply) -> BackendEvent {
    BackendEvent::WindowDropped {
        window,
        target: DropTarget::Position {
            x: i32::from(pointer.root_x),
            y: i32::from(pointer.root_y),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pointer at the given root coordinates; the window-relative position
    /// differs on purpose, so reading the wrong field cannot go unnoticed.
    fn pointer_at(root_x: i16, root_y: i16) -> QueryPointerReply {
        QueryPointerReply {
            same_screen: true,
            sequence: 0,
            length: 0,
            root: 1,
            child: 0,
            root_x,
            root_y,
            win_x: 11,
            win_y: 22,
            mask: 0_u16.into(),
        }
    }

    #[test]
    fn an_x11_drop_is_positioned_at_the_pointer_in_root_coordinates() {
        let window = WindowId::new(7);
        // `x != y` in every case, so a swapped pair does not pass.
        // A monitor left of the primary one has negative root coordinates.
        assert_eq!(
            dropped_at(window, &pointer_at(1500, 400)),
            BackendEvent::WindowDropped {
                window,
                target: DropTarget::Position { x: 1500, y: 400 },
            }
        );
        assert_eq!(
            dropped_at(window, &pointer_at(-300, -20)),
            BackendEvent::WindowDropped {
                window,
                target: DropTarget::Position { x: -300, y: -20 },
            }
        );
    }

    #[test]
    fn core_buttons_one_to_five_are_the_pressed_evidence_and_nothing_else_is() {
        for button in 1..=5u8 {
            assert!(buttons_pressed(button_mask_for_detail(button)));
        }
        assert_eq!(button_mask_for_detail(6), 0);
        assert_eq!(button_mask_for_detail(0), 0);
        assert!(!buttons_pressed(0));
        assert!(!buttons_pressed(0x00ff), "modifier bits are not buttons");
    }
}
