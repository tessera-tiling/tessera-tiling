// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{
    component::{NodeKind, TreeNode},
    factory::{Position, ResolvedNode},
    id::{NodeId, Surface},
    layout::Rect,
};
use tessera_ui_test_support::{assert_eq, assert_ne};

fn node(symbol: Symbol, surface: Surface) -> ResolvedNode {
    let tree = TreeNode::new(NodeId::root(surface), NodeKind::Diagram).with_symbol(symbol);
    ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        DrawnValues::DEFAULT.into(),
    )
}

fn context(dark: bool, high: bool, side: f64, scale: f64) -> SymbolPictureContext {
    SymbolPictureContext {
        artwork: ArtworkContext {
            design: crate::Design::Gnome,
            dark,
            high_contrast: high,
            rtl: false,
            foreground: if dark {
                PreviewColor(255, 255, 255)
            } else {
                PreviewColor(0, 0, 0)
            },
            size: (side, side),
            playback: Playback::Still,
        },
        background: if dark {
            PreviewColor(0, 0, 0)
        } else {
            PreviewColor(255, 255, 255)
        },
        scale,
    }
}

fn symbols() -> Vec<Symbol> {
    use crate::{preferences::navigation::SectionId, toolkit::app_glyph::AppGlyph};
    let mut all = vec![
        Symbol::Copy,
        Symbol::StatusUnknown,
        Symbol::StatusGranted,
        Symbol::StatusDenied,
        Symbol::StatusRevoked,
        Symbol::Warning,
        Symbol::Permission,
        Symbol::Disclosure,
        Symbol::Remove,
        Symbol::Monitor,
        Symbol::Plus,
        Symbol::Edit,
        Symbol::Target,
        Symbol::Grip,
        Symbol::MoveEarlier,
        Symbol::MoveLater,
        Symbol::Search,
        Symbol::Clear,
        Symbol::BrandMark,
        Symbol::OwnApplication,
    ];
    all.extend([Level::Info, Level::Success, Level::Warning, Level::Failure].map(Symbol::Level));
    all.extend(
        [
            SectionId::Application,
            SectionId::Session,
            SectionId::Layouts,
            SectionId::Rules,
            SectionId::Spacing,
            SectionId::Shortcuts,
            SectionId::Mouse,
            SectionId::About,
        ]
        .map(Symbol::Section),
    );
    all.extend(
        [
            AppGlyph::Browser,
            AppGlyph::Terminal,
            AppGlyph::Editor,
            AppGlyph::Calculator,
            AppGlyph::Folder,
            AppGlyph::Music,
            AppGlyph::Window,
        ]
        .map(Symbol::Application),
    );
    all
}

#[test]
fn approved_symbols_render_at_provider_sizes_and_scales() {
    for symbol in symbols() {
        for side in [12., 16., 19., 22., 24., 32.] {
            for scale in [1., 2.] {
                for dark in [false, true] {
                    for high in [false, true] {
                        let image = node(symbol, Surface::Preferences)
                            .symbol_picture(context(dark, high, side, scale))
                            .unwrap_or_else(|| panic!("missing {symbol:?}"))
                            .raster()
                            .unwrap();
                        assert_eq!(
                            (image.width, image.height),
                            ((side * scale) as usize, (side * scale) as usize)
                        );
                        assert!(
                            image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                            "empty {symbol:?} {side} {scale} {dark} {high}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn status_hues_do_not_follow_the_text_ink_and_other_symbols_do() {
    let mut other = context(false, false, 16., 1.);
    let first = other;
    other.artwork.foreground = PreviewColor(180, 20, 200);
    for symbol in [
        Symbol::StatusUnknown,
        Symbol::StatusGranted,
        Symbol::StatusDenied,
        Symbol::StatusRevoked,
        Symbol::Warning,
        Symbol::Level(Level::Failure),
    ] {
        assert_eq!(
            node(symbol, Surface::Preferences)
                .symbol_picture(first)
                .unwrap()
                .raster(),
            node(symbol, Surface::Preferences)
                .symbol_picture(other)
                .unwrap()
                .raster(),
            "{symbol:?}"
        );
    }
    for symbol in [
        Symbol::Copy,
        Symbol::Plus,
        Symbol::Search,
        Symbol::Section(crate::SectionId::About),
    ] {
        assert_ne!(
            node(symbol, Surface::Preferences)
                .symbol_picture(first)
                .unwrap()
                .raster(),
            node(symbol, Surface::Preferences)
                .symbol_picture(other)
                .unwrap()
                .raster(),
            "{symbol:?}"
        );
    }
    assert_ne!(
        node(Symbol::StatusUnknown, Surface::Preferences)
            .symbol_picture(first)
            .unwrap()
            .raster(),
        node(
            Symbol::Section(crate::SectionId::About),
            Surface::Preferences
        )
        .symbol_picture(first)
        .unwrap()
        .raster()
    );
}

#[test]
fn every_monochrome_symbol_uses_the_supplied_foreground() {
    for symbol in symbols() {
        if matches!(
            symbol,
            Symbol::StatusUnknown
                | Symbol::StatusGranted
                | Symbol::StatusDenied
                | Symbol::StatusRevoked
                | Symbol::Warning
                | Symbol::Level(_)
                | Symbol::BrandMark
                | Symbol::OwnApplication
        ) {
            continue;
        }
        for dark in [false, true] {
            for high in [false, true] {
                let first = context(dark, high, 16., 1.);
                let mut second = first;
                second.artwork.foreground = PreviewColor(128, 40, 180);
                let n = node(symbol, Surface::Preferences);
                assert_ne!(
                    n.symbol_picture(first).unwrap().raster(),
                    n.symbol_picture(second).unwrap().raster(),
                    "{symbol:?} dark={dark} high={high}"
                );
            }
        }
    }
}

#[test]
fn direction_and_narrow_grip_are_selected_in_the_neutral_picture() {
    let mut rtl = context(false, false, 16., 1.);
    let ltr = rtl;
    rtl.artwork.rtl = true;
    assert_ne!(
        node(Symbol::Disclosure, Surface::Preferences)
            .symbol_picture(ltr)
            .unwrap()
            .raster(),
        node(Symbol::Disclosure, Surface::Preferences)
            .symbol_picture(rtl)
            .unwrap()
            .raster()
    );
    assert_eq!(
        node(Symbol::Copy, Surface::Preferences)
            .symbol_picture(ltr)
            .unwrap()
            .raster(),
        node(Symbol::Copy, Surface::Preferences)
            .symbol_picture(rtl)
            .unwrap()
            .raster()
    );
    let mut narrow = ltr;
    narrow.artwork.design = crate::Design::Gnome;
    narrow.artwork.size = (12., 16.);
    let mut wide = ltr;
    wide.artwork.design = crate::Design::Kde;
    wide.artwork.size = (12., 16.);
    assert_ne!(
        node(Symbol::Grip, Surface::Preferences)
            .symbol_picture(narrow)
            .unwrap()
            .raster(),
        node(Symbol::Grip, Surface::Preferences)
            .symbol_picture(wide)
            .unwrap()
            .raster()
    );
}

#[test]
fn high_contrast_status_disc_is_readable_on_the_actual_background() {
    let mut input = context(true, true, 16., 1.);
    input.background = PreviewColor(255, 255, 255);
    input.artwork.foreground = PreviewColor(0, 0, 0);
    let image = node(Symbol::Level(Level::Info), Surface::Preferences)
        .symbol_picture(input)
        .unwrap()
        .raster()
        .unwrap();
    let mut colors = std::collections::HashMap::new();
    for p in image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255 && p[2] > p[0].saturating_add(10))
    {
        *colors.entry([p[0], p[1], p[2]]).or_insert(0usize) += 1;
    }
    let (blue, _) = colors.into_iter().max_by_key(|(_, count)| *count).unwrap();
    let ratio = crate::wcag::contrast_ratio(blue.map(f64::from), [255.; 3]);
    assert!(
        ratio >= 3.0,
        "information disc contrast on white is {ratio}"
    );
}

#[test]
fn monochrome_symbol_essential_shapes_contrast_with_their_ground() {
    for symbol in symbols() {
        if matches!(
            symbol,
            Symbol::StatusUnknown
                | Symbol::StatusGranted
                | Symbol::StatusDenied
                | Symbol::StatusRevoked
                | Symbol::Warning
                | Symbol::Level(_)
                | Symbol::BrandMark
                | Symbol::OwnApplication
        ) {
            continue;
        }
        for dark in [false, true] {
            for high in [false, true] {
                for side in [12., 16., 19., 22., 24., 32.] {
                    for scale in [1., 2.] {
                        let c = context(dark, high, side, scale);
                        let image = node(symbol, Surface::Preferences)
                            .symbol_picture(c)
                            .unwrap()
                            .raster()
                            .unwrap();
                        let ground = [c.background.0, c.background.1, c.background.2];
                        let best = image
                            .rgba
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|p| {
                                let pixel = crate::wcag::composite(
                                    [p[0], p[1], p[2]],
                                    ground,
                                    f64::from(p[3]) / 255.,
                                );
                                crate::wcag::contrast_ratio(
                                    pixel.map(f64::from),
                                    ground.map(f64::from),
                                )
                            })
                            .fold(0.0_f64, f64::max);
                        assert!(
                            best >= 3.,
                            "{symbol:?} {dark} {high} {side} {scale}: {best}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn compact_brand_colours_and_white_t_keep_three_to_one_contrast() {
    let colours = [
        [14u8, 147, 161],
        [232, 89, 12],
        [224, 69, 123],
        [31, 157, 85],
    ];
    for dark in [false, true] {
        for high in [false, true] {
            for side in [12., 16., 19., 22., 24., 32.] {
                for scale in [1., 2.] {
                    let c = context(dark, high, side, scale);
                    let image = node(Symbol::BrandMark, Surface::Preferences)
                        .symbol_picture(c)
                        .unwrap()
                        .raster()
                        .unwrap();
                    let ground = [c.background.0, c.background.1, c.background.2].map(f64::from);
                    for colour in colours {
                        let visible = image.rgba.as_chunks::<4>().0.iter().any(|p| {
                            p[3] >= 240
                                && p[..3].iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 3)
                        });
                        assert!(visible, "brand colour {colour:?} absent at {side}x{scale}");
                        let rgb = colour.map(f64::from);
                        assert!(
                            crate::wcag::contrast_ratio(rgb, ground) >= 3.0,
                            "brand against ground {colour:?} {dark}"
                        );
                        assert!(
                            crate::wcag::contrast_ratio(rgb, [255.; 3]) >= 3.0,
                            "white T against brand {colour:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn status_shapes_keep_contrast_and_hue_on_high_contrast_grounds() {
    for (symbol, family) in [
        (Symbol::StatusUnknown, 0),
        (Symbol::StatusGranted, 1),
        (Symbol::Warning, 2),
        (Symbol::Level(Level::Info), 0),
        (Symbol::Level(Level::Success), 1),
        (Symbol::Level(Level::Warning), 2),
        (Symbol::Level(Level::Failure), 3),
        (Symbol::StatusDenied, 3),
        (Symbol::StatusRevoked, 3),
    ] {
        for design in [
            crate::Design::Gnome,
            crate::Design::Kde,
            crate::Design::MacOs,
        ] {
            for surface in [Surface::Preferences, Surface::Hud] {
                for dark in [false, true] {
                    for ground in [
                        PreviewColor(0, 0, 0),
                        PreviewColor(255, 255, 255),
                        PreviewColor(110, 110, 110),
                    ] {
                        for side in [12., 16., 19., 22., 24., 32.] {
                            for scale in [1., 2.] {
                                let mut input = context(dark, true, side, scale);
                                input.artwork.design = design;
                                input.background = ground;
                                let image = node(symbol, surface)
                                    .symbol_picture(input)
                                    .unwrap()
                                    .raster()
                                    .unwrap();
                                let mut colors = std::collections::HashMap::new();
                                for p in
                                    image.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] >= 220)
                                {
                                    let (r, g, b) = (p[0], p[1], p[2]);
                                    let belongs = match family {
                                        0 => b > r && b > g,
                                        1 => g > r && g > b,
                                        2 => r > g && g > b,
                                        _ => r > g && r > b,
                                    };
                                    if belongs {
                                        *colors.entry([r, g, b]).or_insert(0usize) += 1;
                                    }
                                }
                                let (color, _) = colors.into_iter().max_by_key(|(_, count)| *count).unwrap_or_else(|| panic!("no hue: {symbol:?} {design:?} {surface:?} {dark} {ground:?} {side} {scale}"));
                                let ratio = crate::wcag::contrast_ratio(
                                    color.map(f64::from),
                                    [ground.0, ground.1, ground.2].map(f64::from),
                                );
                                assert!(
                                    ratio >= 3.0,
                                    "{symbol:?} {design:?} {surface:?} {dark} {ground:?} {side} {scale}: {color:?} {ratio}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn cache_key_tracks_every_picture_input() {
    let n = node(Symbol::Copy, Surface::Preferences);
    let a = context(false, false, 16., 1.);
    let key = |ctx| n.symbol_picture(ctx).unwrap().key;
    assert_eq!(key(a), key(a));
    let mut variants = Vec::new();
    let mut c = a;
    c.artwork.dark = true;
    variants.push(c);
    let mut c = a;
    c.artwork.high_contrast = true;
    variants.push(c);
    let mut c = a;
    c.artwork.rtl = true;
    variants.push(c);
    let mut c = a;
    c.artwork.foreground = PreviewColor(12, 34, 56);
    variants.push(c);
    let mut c = a;
    c.background = PreviewColor(12, 34, 56);
    variants.push(c);
    let mut c = a;
    c.artwork.design = crate::Design::Kde;
    variants.push(c);
    let mut c = a;
    c.artwork.size = (17., 16.);
    variants.push(c);
    let mut c = a;
    c.scale = 2.;
    variants.push(c);
    for c in variants {
        assert_ne!(key(a), key(c));
    }
    assert_ne!(
        key(a),
        node(Symbol::Plus, Surface::Preferences)
            .symbol_picture(a)
            .unwrap()
            .key
    );
    assert_ne!(
        key(a),
        node(Symbol::Copy, Surface::Hud)
            .symbol_picture(a)
            .unwrap()
            .key
    );
}

#[test]
fn unapproved_symbols_stay_native() {
    for symbol in [
        Symbol::Regex,
        Symbol::BenefitArrange,
        Symbol::BenefitNoRecording,
        Symbol::BenefitLocal,
    ] {
        assert!(
            node(symbol, Surface::Preferences)
                .symbol_picture(context(false, false, 16., 1.))
                .is_none()
        );
    }
}

#[test]
fn an_empty_allocation_does_not_request_a_native_fallback() {
    let mut c = context(false, false, 16., 1.);
    c.artwork.size = (0., 16.);
    let picture = node(Symbol::Copy, Surface::Preferences)
        .symbol_picture(c)
        .expect("approved symbol stays a picture");
    assert!(picture.raster().is_none());
}

#[test]
fn extension_symbol_does_not_claim_a_builtin_asset_with_the_same_slug() {
    use crate::preferences::navigation::{ContributedSection, SECTIONS, SectionId};
    let extension = Symbol::Section(SectionId::Contributed(ContributedSection::of(&SECTIONS[0])));
    assert!(
        node(extension, Surface::Preferences)
            .symbol_picture(context(false, false, 16., 1.))
            .is_none()
    );
}
