// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::Design;
use crate::accent::AccentPaint;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::names::Color::*;
#[test]
fn every_preferences_pair_meets_its_contrast() {
    for &design in Design::ALL {
        let drawn = DrawnValues::for_design(design);
        for dark in [false, true] {
            let values = if dark { drawn.dark } else { drawn.light };
            let rgb = |spec: crate::toolkit::names::ColorSpec| {
                let color = spec.resolve(dark);
                [color.red, color.green, color.blue]
            };
            let card = Card.srgb(dark);
            for high in [false, true] {
                let check = |part: &str, ink: [u8; 3], ground: [u8; 3], wanted| {
                    let measured = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                    assert!(
                        measured >= wanted,
                        "{design:?} {part} {ink:?} on {ground:?} dark={dark} high={high} measured {measured}, wanted {wanted}"
                    );
                };
                for (part, role, grounds, wanted) in [
                    (
                        "page text",
                        Text,
                        &[
                            WindowBackground,
                            Card,
                            Field,
                            Sidebar,
                            Surface,
                            Inset,
                            Hover,
                        ][..],
                        4.5,
                    ),
                    (
                        "page secondary",
                        SecondaryText,
                        &[WindowBackground, Card, Sidebar, Field, Inset, Hover],
                        if high { 7. } else { 4.5 },
                    ),
                    ("control disabled", DisabledText, &[Card, Surface], 4.5),
                    (
                        "decorative outline",
                        Outline,
                        &[WindowBackground, Card, Field, Surface],
                        3.,
                    ),
                    (
                        "row separator",
                        Separator,
                        &[Card, Sidebar, WindowBackground],
                        3.,
                    ),
                    (
                        "toast message",
                        OnOverlay,
                        &[Overlay, ToastFill, ToastErrorFill, ToastOsdFill],
                        4.5,
                    ),
                    ("failure label", Danger, &[WindowBackground, Card], 4.5),
                    (
                        "chosen area or tile mark",
                        Focus,
                        &[Card, Field, WindowBackground],
                        3.,
                    ),
                    ("state sign", Success, &[Card, WindowBackground], 3.),
                ] {
                    for &surface in grounds {
                        let ground = surface.srgb(dark);
                        let original = match role {
                            Focus | Success => ground,
                            _ => role.srgb(dark),
                        };
                        let ink = readable(role, original, &[ground], high);
                        if !high && matches!(role, Outline | Separator | DisabledText) {
                            assert_eq!(ink, original, "{design:?} {part} on {surface:?}");
                        } else {
                            check(part, ink, ground, wanted);
                        }
                    }
                }
                for (name, ground) in [
                    ("page", values.page.map_or(WindowBackground.srgb(dark), rgb)),
                    ("field", rgb(values.field)),
                    ("inset", rgb(values.inset_fill)),
                    ("button", rgb(values.button_face.fill)),
                    ("checkbox", rgb(values.checkbox_face.fill)),
                ] {
                    for (role, wanted) in [
                        (Outline, 3.),
                        (Separator, 3.),
                        (DisabledText, 4.5),
                        (Focus, 3.),
                        (SecondaryText, if high { 7. } else { 4.5 }),
                    ] {
                        let original = role.srgb(dark);
                        let ink = theme_ink(role, original, &[ground], high);
                        if !high && matches!(role, Outline | Separator | DisabledText) {
                            assert_eq!(ink, original, "{design:?} {name} {role:?}");
                        } else {
                            check(&format!("{name} {role:?}"), ink, ground, wanted);
                        }
                    }
                }
                for accent in [
                    Accent.srgb(dark),
                    [53, 132, 228],
                    [230, 97, 0],
                    [0, 95, 184],
                    [96, 205, 255],
                    [250; 3],
                    [4; 3],
                    [128; 3],
                    [255, 0, 0],
                    [0, 255, 0],
                    [0, 0, 255],
                    [255, 255, 0],
                ] {
                    let track = drawn.levels().0.srgb(dark);
                    let level = AccentPaint::new(accent, dark, track);
                    for chosen in [false, true] {
                        let (fill, ink) = level.permission(chosen, Text.srgb(dark));
                        check("AI Agents level label", ink, fill, 4.5);
                        if chosen {
                            assert_eq!((fill, ink), level.action(true));
                            check("chosen level", level.level_outline(&[card]), card, 3.);
                        }
                    }
                    let [window, sidebar] = [WindowBackground, Sidebar].map(|c| c.srgb(dark));
                    let page = AccentPaint::in_preferences(accent, dark, window, card, sidebar);
                    for ground in [window, card] {
                        check("chosen level edge", page.level_edge(None), ground, 3.);
                    }
                    let system = page.action(true);
                    assert_eq!(page.level_edge(Some(system)), system.0);
                    let asked = page.level_edge_in_palette(Some((accent, Text.srgb(dark))));
                    let clear = [window, card].iter().all(|ground| {
                        contrast_ratio(accent.map(f64::from), ground.map(f64::from)) >= 3.
                    });
                    assert_eq!(asked == accent, clear, "{accent:?}, dark={dark}");
                    for ground in [window, card] {
                        check("chosen level edge, more contrast", asked, ground, 3.);
                    }
                    let paint = AccentPaint::new(accent, dark, card);
                    let (fill, ink) = paint.tag();
                    check("tag label", ink, fill, 4.5);
                    check("switch symbol", paint.symbol(), paint.control_mark(), 3.);
                    for surface in [Card, Field, Sidebar, WindowBackground] {
                        let ground = surface.srgb(dark);
                        let paint = AccentPaint::new(accent, dark, ground);
                        check("focus mark", paint.mark(), ground, 3.);
                        check("link", paint.text(), ground, 4.5);
                    }
                }
            }
        }
    }
}

#[test]
fn preferences_ink_uses_each_painters_backgrounds() {
    let ink = [118; 3];
    let background = |role| match role {
        Card | WindowBackground => [255; 3],
        Sidebar => [200; 3],
        _ => panic!("unexpected background {role:?}"),
    };
    let windows = PreferencesPalette::Windows.ink(SecondaryText, ink, false, background);
    let iced = PreferencesPalette::Iced.ink(SecondaryText, ink, false, background);

    assert_eq!(iced, ink);
    assert_ne!(windows, ink);
    assert!(contrast_ratio(windows.map(f64::from), background(Sidebar).map(f64::from)) >= 4.5);
}

#[test]
fn preferences_secondary_ink_meets_the_requested_contrast() {
    for palette in [PreferencesPalette::Windows, PreferencesPalette::Iced] {
        for background in [[255; 3], [0; 3]] {
            let ordinary = palette.ink(SecondaryText, [118; 3], false, |_| background);
            let high = palette.ink(SecondaryText, [118; 3], true, |_| background);
            let ratio =
                |ink: [u8; 3]| contrast_ratio(ink.map(f64::from), background.map(f64::from));

            assert!((4.5..7.0).contains(&ratio(ordinary)));
            assert!(ratio(high) >= 7.0);
        }
    }
}
