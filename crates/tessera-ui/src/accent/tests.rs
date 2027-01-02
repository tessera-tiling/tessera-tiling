// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests of the accent: the rules that need its private items.

use super::*;
use crate::toolkit::names::DefaultThemePalette;

#[test]
fn accent_ink_is_pure_white_or_black_at_the_contrast_crossover() {
    assert_eq!(on_accent([117; 3]), [255; 3]);
    assert_eq!(on_accent([118; 3]), [0; 3]);
}

#[rstest::rstest]
#[case::switch(NodeKind::Switch, Look::Plain, false, Some(AccentPart::Switch))]
#[case::choice(NodeKind::Choice, Look::Plain, false, Some(AccentPart::Choice))]
#[case::radio(NodeKind::Radio, Look::Plain, false, Some(AccentPart::Radio))]
#[case::number(NodeKind::Number, Look::Plain, false, Some(AccentPart::Number))]
#[case::primary_button(NodeKind::Button, Look::Plain, true, Some(AccentPart::PrimaryButton))]
#[case::plain_button(NodeKind::Button, Look::Plain, false, None)]
#[case::nav_item(
    NodeKind::NavItem,
    Look::Plain,
    false,
    Some(AccentPart::SelectedNavItem)
)]
#[case::link(NodeKind::Link, Look::Plain, false, Some(AccentPart::Link))]
#[case::entry(NodeKind::Entry, Look::Plain, false, Some(AccentPart::TextFocus))]
#[case::text_field(NodeKind::TextField, Look::Plain, false, Some(AccentPart::TextFocus))]
#[case::recorder(
    NodeKind::ShortcutRecorder,
    Look::Plain,
    false,
    Some(AccentPart::ShortcutRecorder)
)]
#[case::brand_chip(
    NodeKind::Chip,
    Look::Tag(TagTone::Brand),
    false,
    Some(AccentPart::AccentChip)
)]
#[case::muted_chip(NodeKind::Chip, Look::Tag(TagTone::Muted), false, None)]
#[case::card(NodeKind::Card, Look::Plain, false, None)]
fn a_node_shows_the_accent_part_of_its_kind_and_look(
    #[case] kind: NodeKind,
    #[case] look: Look,
    #[case] prominent: bool,
    #[case] part: Option<AccentPart>,
) {
    assert_eq!(AccentPart::of(kind, look, prominent), part);
}

struct EveryPartLeftToTheSystem;

impl Profile for EveryPartLeftToTheSystem {
    type Role = NodeKind;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }

    fn accent_uptake(part: AccentPart) -> AccentUptake {
        if part == AccentPart::Link {
            AccentUptake::Tinted
        } else {
            AccentUptake::SystemAccent
        }
    }
}

#[test]
fn the_system_accent_answers_count_every_part_left_to_the_system() {
    assert_eq!(system_accent_answers::<EveryPartLeftToTheSystem>(), 9);
}

#[test]
fn the_accent_in_force_is_the_user_accent_else_the_reported_one() {
    assert_eq!(accent_in_force(false), None, "nothing known yet");
    report_system_accent([0xff, 0x95, 0x00]);
    assert_eq!(
        accent_in_force(true),
        Some(painted_accent([0xff, 0x95, 0x00], true))
    );
    set_user_accent(Some([0x33, 0x66, 0x99]));
    assert_eq!(
        accent_in_force(false),
        Some(painted_accent([0x33, 0x66, 0x99], false))
    );
    set_user_accent(None);
}

/// Every colour role is painted from the accent, laid over the accent, or left to the
/// theme, as its class says.
#[test]
fn every_colour_role_is_painted_as_its_class_says() {
    let palette = AccentPalette::new(&DefaultThemePalette, [0x33, 0x66, 0x99]);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            let expected = match role_class(role) {
                RoleClass::Accent => palette.accent_for(scheme),
                RoleClass::OnAccent => on_accent(palette.accent_for(scheme)),
                RoleClass::Theme => palette.surface(role, scheme),
            };
            let painted = palette.color(role, scheme);
            assert_eq!(
                [painted.red, painted.green, painted.blue],
                expected,
                "{role:?} in {scheme:?}"
            );
        }
    }
}

/// The stock GNOME blue as the system accent: its ring on the selected sidebar row holds 3:1
/// (it measured 2.42:1 light and 2.23:1 dark before the row was a surface of the check).
#[test]
fn the_focus_ring_holds_three_to_one_on_the_selected_row() {
    let palette = AccentPalette::new(&DefaultThemePalette, [0x35, 0x84, 0xe4]);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let ring = palette.color(Color::Focus, scheme);
        let ratio = contrast_ratio(
            f([ring.red, ring.green, ring.blue]),
            f(palette.selected_row(scheme)),
        );
        assert!(
            ratio >= 3.0,
            "{scheme:?} ring on the selected row {ratio:.2}:1"
        );
    }
}

/// The Greybird warning orange on the badge fills GTK paints with that theme, the 18% tint
/// included: on a row that is not selected, then on the selected one.
#[rstest::rstest]
#[case::light(ColorScheme::Light, [[225, 202, 181], [202, 187, 175]])]
#[case::dark(ColorScheme::Dark, [[96, 75, 55], [89, 75, 62]])]
fn small_text_is_moved_until_it_reads_on_every_fill(
    #[case] scheme: ColorScheme,
    #[case] fills: [[u8; 3]; 2],
) {
    let orange = [245, 121, 0];
    let text = legible_text(orange, &fills, scheme);
    assert_ne!(text, orange);
    for fill in fills {
        let ratio = contrast_ratio(f(text), f(fill));
        assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{ratio:.2}:1 on {fill:?}");
    }
    assert_eq!(
        legible_text(text, &fills, scheme),
        text,
        "legible: unchanged"
    );
}

/// The stock GNOME blue as the system accent paints the legible values the Adwaita
/// capture measures for the Rules button, in each scheme: the provider keeps the system
/// accent made legible (never a hard-coded fill), so a change of this derivation
/// re-opens the native-keeps-own record instead of silently repainting the button.
#[test]
fn the_stock_accent_paints_the_observed_rules_values_in_each_scheme() {
    assert_eq!(
        painted_accent([0x35, 0x84, 0xe4], false),
        [0x2d, 0x70, 0xc2]
    );
    assert_eq!(painted_accent([0x35, 0x84, 0xe4], true), [0x68, 0xa3, 0xeb]);
}

#[test]
fn accent_fill_keeps_text_readable() {
    assert_eq!(
        accent_fill([88, 101, 242]),
        ([84, 96, 230], [250, 250, 254])
    );
    assert_eq!(accent_fill([255; 3]), ([255; 3], [0; 3]));
    for red in (0..=255).step_by(17) {
        for green in (0..=255).step_by(17) {
            for blue in (0..=255).step_by(17) {
                let accent = [red, green, blue];
                let (fill, ink) = accent_fill(accent);
                assert!(
                    contrast_ratio(f(fill), f(ink)) >= AA_NORMAL_TEXT_RATIO,
                    "{accent:?}"
                );
                if ink == [0; 3] {
                    assert_eq!(fill, accent);
                }
            }
        }
    }
}

/// The row of the cycle that is chosen lies under the line that says where the layout is in use.
#[test]
fn text_in_the_accent_reads_on_a_chosen_row_of_the_cycle() {
    for &design in crate::provider::Design::ALL {
        let wash = crate::toolkit::drawn::DrawnValues::for_design(design)
            .layouts
            .selected_fill_percent;
        for accent in [[0xc2, 0x41, 0x0c], [0x35, 0x84, 0xe4], [0xff, 0xcc, 0x00]] {
            for dark in [false, true] {
                let (card, text) = (Color::Card.srgb(dark), Color::Text.srgb(dark));
                let chosen: [u8; 3] = std::array::from_fn(|at| {
                    ((u32::from(card[at]) * (100 - wash) + u32::from(text[at]) * wash + 50) / 100)
                        as u8
                });
                let ink = AccentPaint::new(accent, dark, card).text();
                for ground in [card, chosen] {
                    let ratio = contrast_ratio(f(ink), f(ground));
                    assert!(
                        ratio >= AA_NORMAL_TEXT_RATIO,
                        "{design:?}, {accent:?}, dark {dark}: {ratio:.2}:1"
                    );
                }
            }
        }
    }
}
