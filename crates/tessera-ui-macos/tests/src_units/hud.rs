// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The notice thumbnail and the HUD accent, drawn through the public API: the pixels follow the
//! plan the core gives and the live system accent, never the prototype teal.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;

const DRAWN: DrawnValues = DrawnValues::DEFAULT;

/// The sRGB bytes and the alpha percent the screen shows for a role spec.
fn resolved(spec: tessera_ui::toolkit::names::ColorSpec) -> ([u8; 3], u32) {
    use objc2_app_kit::NSColorSpace;
    let color = tessera_ui_macos::peers::spec_color(spec)
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("an sRGB colour");
    let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
    // SAFETY: four valid out pointers.
    unsafe { color.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
    let byte = |v: f64| (v * 255.0).round() as u8;
    ([byte(r), byte(g), byte(b)], (a * 100.0).round() as u32)
}

/// Matches an image pixel to a core colour spec, including alpha and premultiplication.
fn assert_pixel_matches(pixel: [u8; 4], spec: tessera_ui::toolkit::names::ColorSpec, what: &str) {
    let (rgb, alpha_percent) = resolved(spec);
    let alpha = alpha_percent * 255 / 100;
    assert!(
        u32::from(pixel[3]).abs_diff(alpha) <= 1,
        "{what} alpha matches plan: {pixel:?} vs {spec:?}"
    );
    for (got, channel) in pixel[..3].iter().zip(rgb) {
        let premultiplied = u32::from(channel) * alpha / 255;
        assert!(
            u32::from(*got).abs_diff(premultiplied) <= 4,
            "{what} matches plan colour: {pixel:?} vs {spec:?}"
        );
    }
}
fn assert_pixel_matches_over(
    pixel: [u8; 4],
    spec: tessera_ui::toolkit::names::ColorSpec,
    background: tessera_ui::toolkit::names::ColorSpec,
    what: &str,
) {
    let (rgb, alpha_percent) = resolved(spec);
    let (background_rgb, background_alpha_percent) = resolved(background);
    let alpha = f64::from(alpha_percent) / 100.0;
    let background_alpha = f64::from(background_alpha_percent) / 100.0;
    let expected_alpha = alpha + background_alpha * (1.0 - alpha);
    assert!(
        (f64::from(pixel[3]) - expected_alpha * 255.0).abs() <= 1.0,
        "{what} alpha matches composited plan: {pixel:?} vs {spec:?} over {background:?}"
    );
    for ((got, channel), background_channel) in pixel[..3].iter().zip(rgb).zip(background_rgb) {
        let expected = (f64::from(channel) * alpha
            + f64::from(background_channel) * background_alpha * (1.0 - alpha))
            .round() as u32;
        assert!(
            u32::from(*got).abs_diff(expected) <= 4,
            "{what} matches composited plan colour: {pixel:?} vs {spec:?} over {background:?}"
        );
    }
}

/// The thumbnail draws the core's backdrop and tile specs, plus a transparent rounded corner.
#[test]
fn the_notice_thumbnail_paints_the_plan_the_core_gives_it() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::toolkit::hud::HudParts;

    let en = Localizer::with_locale("en");
    let tree = Hud::tree(&HudNotice::layout_card(LayoutId::Tall, None, None, &en));
    let miniature = HudParts::of(&tree)
        .and_then(|parts| parts.thumbnail)
        .and_then(|node| node.miniature.as_ref())
        .expect("a layout card carries its miniature");
    let card = DRAWN.hud;
    let plan = tessera_ui::preview::tiles::hud_thumbnail_plan(miniature, &DRAWN)
        .expect("a layout card draws its thumbnail");
    let size = plan.size;
    let centres: Vec<(usize, usize)> = plan
        .tiles
        .iter()
        .map(|tile| {
            let rect = tile.shape.rect;
            (
                (rect.x + rect.width / 2.0) as usize,
                (rect.y + rect.height / 2.0) as usize,
            )
        })
        .collect();
    let image = tessera_ui_macos::thumbnail::notice(&plan);
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let width = size.0 as usize;
    let at = |(x, y): (usize, usize)| pixels[y * width + x];
    let main_pixel = at(centres[0]);
    assert_pixel_matches(main_pixel, card.main_tile, "main window");
    let other = at(centres[1]);
    assert_pixel_matches_over(
        other,
        plan.tiles[1].fill,
        plan.backdrop_fill,
        "another window",
    );
    // The backdrop appears between frames and outside its rounded corner.
    let gap = at((width / 2, 1));
    assert_pixel_matches(gap, plan.backdrop_fill, "thumbnail backdrop");
    assert_eq!(at((0, 0))[3], 0, "the tile's corner is rounded");
}

/// The maximized layout hides three windows, so its badge geometry and fill come from the plan.
#[test]
fn the_notice_thumbnail_draws_the_plus_n_pill_where_the_core_puts_it() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::toolkit::hud::HudParts;
    let en = Localizer::with_locale("en");
    let tree = Hud::tree(&HudNotice::layout_card(
        LayoutId::Maximized,
        None,
        None,
        &en,
    ));
    let miniature = HudParts::of(&tree)
        .and_then(|parts| parts.thumbnail)
        .and_then(|node| node.miniature.as_ref())
        .expect("a layout card carries its miniature");
    let plan = tessera_ui::preview::tiles::hud_thumbnail_plan(miniature, &DRAWN)
        .expect("a layout card draws its thumbnail");
    let badge = plan
        .badge
        .as_ref()
        .expect("three windows hide behind the first");
    assert_eq!(badge.label, "+3");
    let (pill, _) = tessera_ui_macos::thumbnail::badge_rect(badge);
    let r = pill.rect;
    assert_eq!(
        (r.x + r.width, r.y + r.height, r.height, pill.radius),
        (badge.corner.0, badge.corner.1, badge.height, badge.radius)
    );
    assert!(
        r.width > 10.0 + 2.0 * 5.0 - 1.0,
        "the pill holds its text and padding"
    );
    let image = tessera_ui_macos::thumbnail::notice(&plan);
    let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
    let width = plan.size.0 as usize;
    let at = |x: f64, y: f64| pixels[y as usize * width + x as usize];
    let fill = at(r.x + r.width / 2.0, r.y + 1.5);
    assert_pixel_matches(fill, badge.fill, "badge fill");
}
/// The HUD accent parts follow the live system accent in the shade the core paints it with in each
/// appearance, never the prototype teal.
#[test]
fn hud_follows_control_accent() {
    use block2::StackBlock;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceName, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSColorSpace,
    };
    use std::cell::Cell;
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::toolkit::hud::HudParts;
    use tessera_ui::toolkit::names::{Color, ColorSpec};

    /// The sRGB bytes and the opacity of `spec`, resolved while `name` draws, as the thumbnail does.
    fn drawn_in(name: &NSAppearanceName, spec: ColorSpec) -> ([u8; 3], f64) {
        let appearance = NSAppearance::appearanceNamed(name).expect("a system appearance");
        let parts = Cell::new(([0; 3], 0.0));
        let byte = |c: f64| (c * 255.0).round() as u8;
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            let srgb = tessera_ui_macos::peers::spec_color(spec)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB color");
            parts.set((
                [
                    byte(srgb.redComponent()),
                    byte(srgb.greenComponent()),
                    byte(srgb.blueComponent()),
                ],
                srgb.alphaComponent(),
            ));
        }));
        parts.get()
    }

    let en = Localizer::with_locale("en");
    let tree = Hud::tree(&HudNotice::layout_card(LayoutId::Tall, None, None, &en));
    let miniature = HudParts::of(&tree)
        .and_then(|parts| parts.thumbnail)
        .and_then(|node| node.miniature.as_ref())
        .expect("a layout card carries its miniature");
    let plan = tessera_ui::preview::tiles::hud_thumbnail_plan(miniature, &DRAWN)
        .expect("a layout card draws its thumbnail");
    assert!(!plan.tiles.is_empty(), "the HUD draws tiles");
    for tile in &plan.tiles {
        assert_eq!(
            tile.fill.role,
            Color::Accent,
            "a tile fill reads the accent role"
        );
        assert_eq!(
            tile.stroke.role,
            Color::Accent,
            "a tile outline reads the accent role"
        );
    }
    // SAFETY: system appearance names.
    let (dark, light) = unsafe { (NSAppearanceNameDarkAqua, NSAppearanceNameAqua) };
    // The prototype teal hexes, never the HUD accent.
    const TEAL: [[u8; 3]; 5] = [
        [0x0f, 0x76, 0x6e],
        [0x5f, 0xd6, 0xc8],
        [0xd5, 0xf0, 0xec],
        [0x16, 0x40, 0x3c],
        [0x06, 0x30, 0x2c],
    ];
    let system = tessera_ui_macos::peers::system_accent_rgb().expect("the accent has an sRGB form");
    for (name, is_dark) in [(light, false), (dark, true)] {
        let accent = tessera_ui::accent::painted_accent(system, is_dark);
        assert!(
            !TEAL.contains(&accent),
            "the system accent is non-teal: {accent:?}"
        );
        assert_eq!(
            drawn_in(name, ColorSpec::role(Color::Accent)),
            (accent, 1.0),
            "{name:?}: the main tile draws the accent as the core paints it"
        );
        let (tinted, alpha) = drawn_in(name, DRAWN.hud.tile_fill);
        assert_eq!(
            tinted, accent,
            "{name:?}: a tinted tile keeps the accent hue"
        );
        assert!(
            (alpha - 0.20).abs() < 1e-6,
            "{name:?}: a tinted tile keeps the prototype step"
        );
    }
}
