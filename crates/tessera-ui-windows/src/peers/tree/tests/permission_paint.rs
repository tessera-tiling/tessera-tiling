// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The permission pair and the secondary ink give the same result with and without a Windows
/// contrast theme: every input is an argument ([`super::look::ink_with`],
/// [`super::look::primary_pair_in`]), so no setting of the machine takes part.
#[test]
fn permission_and_secondary_paint() {
    let bytes = |color: Color| [color.r, color.g, color.b];
    let bgr = |value: u32| {
        let [r, g, b, _] = value.to_le_bytes();
        [r, g, b]
    };
    // A made-up contrast theme: the colours the user chose, taken as they are.
    let theme = ContrastTheme {
        window: 0x0020_2020,
        window_text: 0x00f0_f0f0,
        highlight: 0x00cc_5500,
        highlight_text: 0x00ff_ffee,
        gray_text: 0x0099_9999,
    };
    for dark in [false, true] {
        for contrast in [None, Some(&theme)] {
            let high = contrast.is_some();
            let surface = |role| {
                bgr(contrast.map_or_else(
                    || Win32Translation::role(role, dark),
                    |theme| theme.fill(ColorSpec::role(role)),
                ))
            };
            let track = surface(DrawnValues::for_design(Design::Windows).levels().0);
            let grounds = [
                surface(Role::Card),
                surface(Role::WindowBackground),
                surface(Role::Sidebar),
            ];
            let text = bytes(ink_with(ColorSpec::role(Role::Text), dark, contrast));
            let secondary = bytes(ink_with(
                ColorSpec::role(Role::SecondaryText),
                dark,
                contrast,
            ));
            let (fill, ink) = primary_pair_in(true, dark, contrast);
            let edge = bytes(level_edge_in(dark, contrast));
            match contrast {
                Some(theme) => {
                    assert_eq!(edge, bgr(theme.highlight));
                    // A contrast theme keeps the system highlight and its text.
                    assert_eq!(
                        (bytes(fill), bytes(ink)),
                        (bgr(theme.highlight), bgr(theme.highlight_text))
                    );
                }
                None => {
                    for ground in [card, surface(Role::WindowBackground)] {
                        let ratio = tessera_ui::wcag::contrast_ratio(
                            edge.map(f64::from),
                            ground.map(f64::from),
                        );
                        assert!(ratio >= 3.0, "outline {edge:?} on {ground:?}: {ratio}");
                    }
                    tessera_ui_test_support::conformance::assert_accent_paint(
                        dark,
                        track,
                        |paint| {
                            let (fill, ink) = primary_pair_in(true, dark, contrast);
                            tessera_ui_test_support::conformance::assert_permission_paint(
                                paint,
                                text,
                                high,
                                secondary,
                                &grounds,
                                |chosen| {
                                    if chosen {
                                        (bytes(fill), bytes(ink))
                                    } else {
                                        (track, text)
                                    }
                                },
                            );
                            bytes(fill)
                        },
                    );
                }
            }
            if let Some(ratio) = tessera_ui::wcag::minimum_contrast(
                tessera_ui::toolkit::names::Color::SecondaryText,
                high,
            ) {
                for ground in grounds {
                    assert!(
                        tessera_ui::wcag::contrast_ratio(
                            secondary.map(f64::from),
                            ground.map(f64::from)
                        ) >= ratio,
                        "secondary text on {ground:?}, contrast theme={high}"
                    );
                }
            }
        }
    }
}
