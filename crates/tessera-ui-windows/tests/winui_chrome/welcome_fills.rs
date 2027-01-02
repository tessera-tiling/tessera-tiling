// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of a shortcut and its key caps, as WinUI paints them in the first window.

use tessera_ui::Design;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::Welcome;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::platform;

use crate::common::uia::{Printed, px, wait_until};

#[test]
fn welcome_paints_its_cards_and_key_caps_in_the_light_scheme() {
    fills_are_the_core_ones(SchemeChoice::Light);
}

#[test]
fn welcome_paints_its_cards_and_key_caps_in_the_dark_scheme() {
    fills_are_the_core_ones(SchemeChoice::Dark);
}

fn fills_are_the_core_ones(choice: SchemeChoice) {
    let _scheme = platform::notice_test_scheme(choice);
    let (_adapter, _, window) = crate::open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    let dark = choice == SchemeChoice::Dark;
    let drawn = DrawnValues::for_design(Design::Windows);
    let fill = drawn.card.fill;
    let card = if dark { fill.dark } else { fill.light };
    let wanted = [card, ColorSpec::role(drawn.keycap.fill)].map(|spec| {
        let [red, green, blue, _] = Win32Translation::color(spec, dark).to_le_bytes();
        [red, green, blue].map(i32::from)
    });
    let mut seen = None;
    // UI Automation places the keys before the window paints them.
    wait_until(crate::APPEAR, || {
        let keys = crate::rect_of(window, "Cycle layout forward   Alt+Shift+Space")
            .filter(|keys| keys.right > keys.left && keys.bottom > keys.top)?;
        let shot = Printed::of(window);
        // The last cap ends where the keys end, and its padding is wider than 4 pixels. The padding
        // of the card is under the keys.
        let x = keys.right - px(window, 4);
        let fills = [
            shot.at(x, keys.bottom + px(window, 2)),
            shot.at(x, (keys.top + keys.bottom) / 2),
        ];
        seen = Some(fills);
        // Two levels: the light card and its caps are only four apart.
        let mut pairs = fills.as_flattened().iter().zip(wanted.as_flattened());
        pairs.all(|(a, b)| (a - b).abs() <= 2).then_some(())
    })
    .unwrap_or_else(|| panic!("{choice:?}: card and key cap are {seen:?}, not {wanted:?}"));
}
