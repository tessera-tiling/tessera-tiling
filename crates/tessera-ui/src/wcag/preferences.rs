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
            let card = drawn.levels().0.srgb(dark);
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
                    let paint = AccentPaint::new(accent, dark, card);
                    for chosen in [false, true] {
                        let (fill, ink) = paint.permission(chosen, Text.srgb(dark));
                        check("AI Agents level label", ink, fill, 4.5);
                        if chosen {
                            assert_eq!((fill, ink), paint.action(true));
                        }
                    }
                    let (fill, ink) = paint.tag();
                    check("tag label", ink, fill, 4.5);
                    check("switch symbol", paint.symbol(), accent, 3.);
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
