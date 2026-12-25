// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn permission_and_secondary_paint() {
    let dark = is_dark();
    let bytes = |color: Color| [color.r, color.g, color.b];
    let read = |name| bytes(role(name));
    let card = read(Role::Card);
    let text = read(Role::Text);
    tessera_ui_test_support::conformance::assert_accent_paint(dark, card, |paint| {
        let (fill, ink) = primary_pair(true);
        tessera_ui_test_support::conformance::assert_permission_paint(
            paint,
            text,
            false,
            read(Role::SecondaryText),
            &[
                read(Role::Card),
                read(Role::WindowBackground),
                read(Role::Sidebar),
            ],
            |chosen| {
                if chosen {
                    (bytes(fill), bytes(ink))
                } else {
                    (card, text)
                }
            },
        );
        bytes(fill)
    });
}
