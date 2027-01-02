// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::component::Level;

#[test]
fn icon_tile_uses_the_control_radius_and_accent_on_card() {
    use crate::toolkit::{design_values::DesignValues, names::Spacing};
    assert_eq!(DesignValues::spacing(Spacing::IconTileGap), 12);
    for design in [
        Design::MacOs,
        Design::Gnome,
        Design::Windows,
        Design::Kde,
        Design::Xfce,
    ] {
        let drawn = DrawnValues::for_design(design);
        let tile = drawn.icon_tile();
        assert_eq!(tile.side, 32);
        assert_eq!(tile.radius, drawn.control_radius);
        assert_eq!(
            tile.fill,
            ColorSpec::role(Color::Accent).mixed(Color::Card, 90)
        );
        assert_eq!(tile.ink, drawn.light.accent_soft_ink);
        assert_eq!(tile.ink, drawn.dark.accent_soft_ink);
        assert!(tile.edge > 0);
    }
}

#[test]
fn the_bar_of_the_selection_takes_the_box_its_values_name() {
    let drawn = DrawnValues::for_design(Design::MacOs);
    let bar = drawn.look_box(Look::SelectionBar).expect("a box");
    assert_eq!(bar.padding_inline, drawn.areas.bar_padding_start);
    assert_eq!(bar.padding_block, drawn.areas.bar_padding_block);
    assert_eq!(bar.gap, Some(drawn.areas.bar_gap));
}

#[test]
fn the_sidebar_separator_keeps_the_prototype_gap() {
    let macos = DrawnValues::for_design(Design::MacOs).sidebar_separator;
    assert_eq!(macos.thickness, 1);
    assert_eq!(macos.gap_above, 10);
    assert_eq!(macos.gap_below, 4);
    let xfce = DrawnValues::for_design(Design::Xfce).sidebar_separator;
    assert_eq!(xfce.thickness, 1);
    assert_eq!(xfce.gap_above, 8);
    assert_eq!(xfce.gap_below, 2);
}

#[test]
fn level_contrast() {
    for &design in Design::ALL {
        for dark in [false, true] {
            let (track, chosen, _) = DrawnValues::for_design(design).levels();
            assert!(
                crate::wcag::contrast_ratio(
                    track.srgb(dark).map(f64::from),
                    chosen.srgb(dark).map(f64::from)
                ) >= 3.
            );
        }
    }
}

/// The prototype lays the levels on the field of the system, never on the card they stand on.
#[test]
fn a_free_level_has_the_field_and_not_the_card_of_every_system() {
    for &design in Design::ALL {
        let drawn = DrawnValues::for_design(design);
        let (track, _, _) = drawn.levels();
        assert_eq!(track, Color::Field, "{design:?}");
        for card in [drawn.card.fill.light, drawn.card.fill.dark] {
            assert_ne!(track, card.role, "{design:?}");
        }
    }
}

#[test]
fn nav_badge_contrast() {
    for &design in Design::ALL {
        let badge = DrawnValues::for_design(design).nav_badge;
        for dark in [false, true] {
            for level in [Level::Info, Level::Success, Level::Warning, Level::Failure] {
                for background in [Color::Card, Color::Selection] {
                    let fill = badge.fill(level);
                    assert_eq!(fill.alpha, 100, "{background:?}");
                    let (ground, ink) = badge.colors(level, dark);
                    assert!(
                        crate::wcag::contrast_ratio(ground.map(f64::from), ink.map(f64::from))
                            >= 4.5
                    );
                }
            }
        }
    }
}
