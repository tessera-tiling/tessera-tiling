// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge of the live HUD card, read back from its window.
use super::fixtures::Probe;
use tessera_core::geometry::Rect;
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_test_support::conformance::DrawnBadge;

/// The place of `item` in its window, on whole pixels.
pub fn place(root: Root, item: &str) -> Rect {
    let [x, y, width, height] = root
        .item_rect(item)
        .unwrap_or_else(|| panic!("{item} is not in the window"));
    for side in [x, y, width, height] {
        assert_eq!(side.fract(), 0.0, "{item} is not on whole pixels");
    }
    Rect::new(x as i32, y as i32, width as u32, height as u32)
        .unwrap_or_else(|| panic!("{item} has no size"))
}

/// The window, the card, the badge and the highest thing in the card. The card must have no motion:
/// its scale would move them.
pub fn drawn(root: Root) -> DrawnBadge {
    let side = |property| root.number("hud", property) as u32;
    let content_top = ["message", "sign", "thumbnail"]
        .into_iter()
        .filter(|item| root.text_of(item, "visible").as_deref() == Some("true"))
        .map(|item| root.item_rect(item).expect("a drawn item has a place")[1])
        .fold(f64::INFINITY, f64::min);
    DrawnBadge {
        window: Rect::new(0, 0, side("width"), side("height")).expect("the window has a size"),
        card: place(root, "card"),
        badge: place(root, "badge"),
        content_top: content_top.floor() as i32,
    }
}
