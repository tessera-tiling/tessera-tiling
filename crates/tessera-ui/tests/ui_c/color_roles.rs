// SPDX-License-Identifier: GPL-3.0-or-later
//! Every semantic colour role has an entry in the core table the providers fall back to for
//! what cannot name a theme colour; each provider crate proves its own native table the same
//! way (`every_color_role_has_a_native_entry_in_each_provider_table`).

use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

#[test]
fn every_color_role_has_a_native_entry_in_each_provider_table() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            let resolved = DefaultThemePalette.color(role, scheme);
            assert_eq!(resolved.alpha_percent, 100, "{role:?} in {scheme:?}");
            assert_eq!(
                [resolved.red, resolved.green, resolved.blue],
                role.srgb(scheme.is_dark()),
                "{role:?} in {scheme:?}"
            );
        }
    }
}

#[test]
fn page_and_text_roles_differ_between_schemes() {
    for role in [Color::WindowBackground, Color::Text] {
        assert_ne!(role.srgb(false), role.srgb(true), "{role:?}");
    }
}

#[rstest::rstest]
#[case::default_light(ColorScheme::Light, None)]
#[case::default_dark(ColorScheme::Dark, None)]
#[case::breeze_light(ColorScheme::Light, Some(([218, 68, 83], [239, 240, 241])))]
#[case::breeze_dark(ColorScheme::Dark, Some(([218, 68, 83], [32, 35, 38])))]
fn failure_tag_ink_contrasts_with_its_solid_fill(
    #[case] scheme: ColorScheme,
    #[case] theme: Option<([u8; 3], [u8; 3])>,
) {
    use tessera_ui::hud::HudColor;
    use tessera_ui::toolkit::component::TagTone;
    use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

    struct Palette(Option<([u8; 3], [u8; 3])>);
    impl ThemePalette for Palette {
        fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
            let rgb = self.0.and_then(|(danger, card)| match role {
                Color::Danger => Some(danger),
                Color::Card => Some(card),
                _ => None,
            });
            match rgb {
                Some([red, green, blue]) => HudColor {
                    red,
                    green,
                    blue,
                    alpha_percent: 100,
                },
                None => DefaultThemePalette.color(role, scheme),
            }
        }
    }

    let palette = Palette(theme);
    let ink = TagTone::failure_ink(&palette, scheme);
    let fill = TagTone::FAILURE_FILL.resolve_with(&palette, scheme);
    assert_eq!(fill.alpha_percent, 100);
    let danger = palette.color(Color::Danger, scheme);
    assert_eq!(
        [fill.red, fill.green, fill.blue],
        [danger.red, danger.green, danger.blue]
    );
    let ratio = contrast_ratio(
        [ink.red, ink.green, ink.blue].map(f64::from),
        [fill.red, fill.green, fill.blue].map(f64::from),
    );
    assert!(
        ratio >= AA_NORMAL_TEXT_RATIO,
        "{scheme:?} {theme:?}: {ratio:.2}:1"
    );
}

/// The warning colour paints marks (the glyph of a banner or a status card), so it holds the 3:1
/// of a graphical object on every surface of its scheme and on the band of a warning, which mixes
/// a share of the same colour into the card.
#[test]
fn the_warning_mark_holds_three_to_one_on_every_surface_and_band() {
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::ColorSpec;
    use tessera_ui::wcag::contrast_ratio;

    let channels = |[r, g, b]: [u8; 3]| [r, g, b].map(f64::from);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let dark = scheme.is_dark();
        let mark = channels(Color::Warning.srgb(dark));
        for surface in [
            Color::WindowBackground,
            Color::Card,
            Color::Field,
            Color::Surface,
            Color::Inset,
            Color::Hover,
            Color::Sidebar,
        ] {
            let ratio = contrast_ratio(mark, channels(surface.srgb(dark)));
            assert!(ratio >= 3.0, "{surface:?} in {scheme:?}: {ratio:.2}:1");
        }
        for &design in Design::ALL {
            let share = DrawnValues::for_design(design).notice_fill_percent;
            let band = ColorSpec::role(Color::Card)
                .mixed(Color::Warning, share)
                .resolve(dark);
            let ratio = contrast_ratio(mark, channels([band.red, band.green, band.blue]));
            assert!(
                ratio >= 3.0,
                "band of {design:?} in {scheme:?}: {ratio:.2}:1"
            );
        }
    }
}

/// A palette of high contrast, or a person who asks for more contrast, holds 7:1 for secondary
/// text on the window and on the ground tinted with the accent; otherwise a normal palette keeps
/// the share of the role.
#[rstest::rstest]
#[case::light_scheme_of_the_kde_visit([0, 0, 0], [255, 255, 255], [197, 231, 248], false, true)]
#[case::dark_scheme_of_the_kde_visit([255, 255, 255], [0, 0, 0], [18, 52, 70], false, true)]
#[case::yellow_on_black([255, 255, 0], [0, 0, 0], [18, 52, 70], false, true)]
#[case::breeze_light([35, 38, 41], [239, 240, 241], [186, 221, 238], false, false)]
#[case::breeze_light_with_more_contrast_asked([35, 38, 41], [239, 240, 241], [186, 221, 238], true, true)]
#[case::breeze_dark([252, 252, 252], [32, 35, 38], [41, 77, 96], false, false)]
#[case::breeze_dark_with_more_contrast_asked([252, 252, 252], [32, 35, 38], [41, 77, 96], true, true)]
fn secondary_text_reaches_seven_to_one_only_in_a_palette_of_high_contrast(
    #[case] ink: [u8; 3],
    #[case] window: [u8; 3],
    #[case] tinted: [u8; 3],
    #[case] asked: bool,
    #[case] high_contrast: bool,
) {
    let role = f64::from(Color::SecondaryText.emphasis_percent().expect("a share")) / 100.0;
    let floor = tessera_ui::wcag::secondary_text_floor(ink, window, &[tinted], asked);
    if !high_contrast {
        assert_eq!(floor, 0.0, "the share of the role stays");
        return;
    }
    // Drawn as an alpha of 8 bits and pixels of 8 bits, both taken towards less contrast.
    let share = (role.max(floor) * 255.0).floor() / 255.0;
    for ground in [window, tinted] {
        let seen: [f64; 3] = std::array::from_fn(|channel| {
            let ground = f64::from(ground[channel]);
            ground + ((f64::from(ink[channel]) - ground) * share).trunc()
        });
        let ratio = tessera_ui::wcag::contrast_ratio(seen, ground.map(f64::from));
        assert!(ratio >= 7.0, "{ratio:.2}:1 on {ground:?} at {share}");
    }
}

/// An outline reaches 3:1 when more contrast is asked for or the desktop's frames say so, and
/// keeps its own share otherwise.
#[rstest::rstest]
#[case::asked(true, 0.0)]
#[case::frames_of_a_high_contrast_palette(false, 0.1)]
#[case::ordinary(false, 0.0)]
fn an_outline_reaches_three_to_one_only_with_more_contrast(
    #[case] asked: bool,
    #[case] frame: f64,
    #[values(([35, 38, 41], [239, 240, 241]), ([252, 252, 252], [32, 35, 38]))] colors: (
        [u8; 3],
        [u8; 3],
    ),
) {
    let (ink, ground) = colors;
    let share = tessera_ui::wcag::outline_floor(ink, ground, &[], asked, frame);
    if !asked && frame == 0.0 {
        assert_eq!(share, 0.0);
        return;
    }
    assert!(share >= frame);
    let seen = tessera_ui::wcag::composite(ink, ground, share);
    let ratio = tessera_ui::wcag::contrast_ratio(seen.map(f64::from), ground.map(f64::from));
    assert!(ratio >= 3.0, "{ratio:.2}:1 at {share}");
}

/// The outline paints on the window, the cards, the insets and the selection tints, so the share
/// `outline_floor` returns keeps its 3:1 on every one of them.
#[test]
fn an_outline_holds_three_to_one_on_every_ground_it_paints_on() {
    let ink = [35u8, 38, 41];
    let window = [239u8, 240, 241];
    // A dark card under a light window, a darker inset, and the ground tinted with the accent.
    let grounds: [[u8; 3]; 3] = [[150, 150, 150], [120, 120, 120], [186, 221, 238]];
    let share = tessera_ui::wcag::outline_floor(ink, window, &grounds, true, 0.0);
    assert!(share > 0.0);
    for ground in std::iter::once(window).chain(grounds) {
        let seen = tessera_ui::wcag::composite(ink, ground, share);
        let ratio = tessera_ui::wcag::contrast_ratio(seen.map(f64::from), ground.map(f64::from));
        assert!(ratio >= 3.0, "{ratio:.2}:1 on {ground:?} at {share}");
    }
}

/// The iced palette resolves its outlines and disabled text like the others: with more contrast
/// asked for, a decorative line reaches 3:1 and disabled text 4.5:1 on every ground; an ordinary
/// palette keeps the paint it had.
#[test]
fn the_iced_palette_holds_decorative_lines_and_disabled_text_with_more_contrast() {
    use tessera_ui::wcag::{PreferencesPalette, contrast_ratio};
    let ink = [120u8, 120, 120];
    let page = [239u8, 240, 241];
    let card = [150u8, 150, 150];
    let background = |role: Color| if role == Color::Card { card } else { page };
    for (role, ratio) in [(Color::Outline, 3.0), (Color::DisabledText, 4.5)] {
        let resolved = PreferencesPalette::Iced.ink(role, ink, true, background);
        for ground in [page, card] {
            assert!(
                contrast_ratio(resolved.map(f64::from), ground.map(f64::from)) >= ratio,
                "{role:?} {resolved:?} on {ground:?}"
            );
        }
    }
    assert_eq!(
        PreferencesPalette::Iced.ink(Color::Outline, ink, false, background),
        ink,
        "an ordinary palette keeps the paint of a decorative line"
    );
}

/// Text in a state colour takes only as much of the text colour as 4.5:1 needs, judged as drawn.
#[rstest::rstest]
#[case::neutral_on_breeze_light([246, 116, 0], [35, 38, 41], [239, 240, 241], true)]
#[case::positive_on_its_pill([39, 174, 96], [35, 38, 41], [189, 224, 205], true)]
#[case::negative_on_breeze_dark([218, 68, 83], [252, 252, 252], [32, 35, 38], true)]
#[case::neutral_on_breeze_dark([246, 116, 0], [252, 252, 252], [32, 35, 38], false)]
fn state_text_reaches_four_and_a_half_to_one(
    #[case] state: [u8; 3],
    #[case] ink: [u8; 3],
    #[case] ground: [u8; 3],
    #[case] mixed: bool,
) {
    let share = tessera_ui::wcag::state_text_share(state, ink, &[ground]);
    let ratio = |share: f64| {
        // Drawn as an alpha of 8 bits and pixels of 8 bits, both taken towards the state colour.
        let alpha = (share * 255.0).floor() / 255.0;
        let seen: [f64; 3] = std::array::from_fn(|channel| {
            let from = f64::from(state[channel]);
            from + ((f64::from(ink[channel]) - from) * alpha).trunc()
        });
        tessera_ui::wcag::contrast_ratio(seen, ground.map(f64::from))
    };
    assert!(ratio(share) >= 4.5, "{:.2}:1 at {share}", ratio(share));
    if mixed {
        let less = ratio(share - 0.01);
        assert!(less < 4.5, "{less:.2}:1 reads already below {share}");
    } else {
        assert_eq!(share, 0.0, "a state colour that reads stays as it is");
    }
}
