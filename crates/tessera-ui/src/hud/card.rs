// SPDX-License-Identifier: GPL-3.0-or-later
use super::badge::BADGE;
use crate::toolkit::component::Level;
use crate::toolkit::layout::Weight;
use crate::toolkit::names::{Color, ColorScheme, ColorSpec, Spacing};

/// One sRGB colour; `alpha_percent` runs from 0 (clear) to 100 (opaque).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HudColor {
    /// Red channel, 0–255.
    pub red: u8,
    /// Green channel, 0–255.
    pub green: u8,
    /// Blue channel, 0–255.
    pub blue: u8,
    /// Opacity in percent, 0–100.
    pub alpha_percent: u8,
}

impl HudColor {
    /// The colour of unit channels (`0.0..=1.0` each, opacity included), as the HUD draws it.
    ///
    /// Every channel is clamped into range, scaled to its own unit (255 for a colour channel,
    /// 100 for the opacity) and rounded half away from zero. A channel a system reports outside
    /// the range lands on the nearest end; one it does not report (NaN) lands on 0.
    pub fn from_unit(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: (red.clamp(0.0, 1.0) * 255.0).round() as u8,
            green: (green.clamp(0.0, 1.0) * 255.0).round() as u8,
            blue: (blue.clamp(0.0, 1.0) * 255.0).round() as u8,
            alpha_percent: (alpha.clamp(0.0, 1.0) * 100.0).round() as u8,
        }
    }

    /// The same colour at full opacity, for a display that cannot blend.
    pub const fn opaque(self) -> Self {
        Self {
            alpha_percent: 100,
            ..self
        }
    }
}

/// The toolkit-neutral look of the HUD card. Providers translate it; none
/// invents its own values. The card is as wide as its content; its height
/// follows the text and the thumbnail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudCard {
    /// Corner radius in logical pixels.
    pub radius: u32,
    /// Padding above the content in logical pixels.
    pub padding_top: u32,
    /// Padding right of the content in logical pixels.
    pub padding_right: u32,
    /// Padding below the content in logical pixels.
    pub padding_bottom: u32,
    /// Padding left of the content in logical pixels.
    pub padding_left: u32,
    /// Gap between the thumbnail and the text in logical pixels.
    pub spacing: u32,
    /// Gap between the stacked lines of the text and the buttons under them, in logical pixels:
    /// the [`LINES_GAP`] the card's tree names, as `DesignValues::spacing` resolves it (pinned by
    /// `the_line_gap_is_the_gap_the_tree_names`; a literal here because `DesignValues::spacing`
    /// reaches `DrawnValues::DEFAULT`, and this constant is part of it).
    pub line_gap: u32,
    /// Card fill.
    pub background: ColorSpec,
    /// Width of the card's own outline in logical pixels; 0 draws none. It is drawn in
    /// [`HudCard::text`], inside the card: it changes no size.
    pub border_width: u32,
    /// Title (layout name) colour.
    pub text: ColorSpec,
    /// Title font size in logical pixels.
    pub title_font_size: u32,
    /// Title font weight.
    pub title_font_weight: Weight,
    /// Colour of the second line (place, window count).
    pub detail: ColorSpec,
    /// Second line font size in logical pixels.
    pub detail_font_size: u32,
    /// Second line font weight.
    pub detail_font_weight: Weight,
    /// Outer shadow vertical offset in logical pixels.
    pub shadow_offset_y: u32,
    /// Outer shadow blur radius in logical pixels.
    pub shadow_blur: u32,
    /// Outer shadow colour.
    pub shadow: HudColor,
    /// How far the badge's tile stands out of the top edge; see [`HudCard::badge`].
    pub badge_outside: u32,
    /// Side of the sign before the title of a warning or a failure, in logical pixels.
    pub sign: u32,
    /// Gap from the sign to the first word of the title, in logical pixels.
    pub sign_gap: u32,
    /// Colour of the sign of a warning.
    pub warning: ColorSpec,
    /// Colour of the sign of a failure.
    pub failure: ColorSpec,
    /// Width of the layout thumbnail in logical pixels; see
    /// [`HudCard::thumbnail_height`].
    pub thumbnail_width: u32,
    /// Corner radius of the thumbnail in logical pixels.
    pub thumbnail_radius: u32,
    /// Fill of the thumbnail behind its tiles.
    pub thumbnail_background: ColorSpec,
    /// Outline of every tile.
    pub tile_border: ColorSpec,
    /// Outline width of every tile in logical pixels.
    pub tile_border_width: f32,
    /// Fill of a tile that is not the main window.
    pub tile_fill: ColorSpec,
    /// Fill of the main window's tile.
    pub main_tile: ColorSpec,
    /// Corner radius of a tile in logical pixels.
    pub tile_radius: u32,
    /// Dash and gap lengths, in logical pixels, of a floating window's tile outline.
    pub floating_tile_dash: (f32, f32),
    /// Where the card's centre sits, in percent of the output's height from
    /// its top; across, the card is centred.
    pub vertical_center_percent: u32,
    /// Duration of the fade the card appears with, in milliseconds.
    pub fade_in_ms: u32,
    /// Scale the card grows from while it fades in, in percent.
    pub fade_in_scale_percent: u32,
    /// Easing control points `(x1, y1, x2, y2)` in per-mille (`[x1, y1, x2, y2]`).
    /// Read it through [`HudCard::fade_in_points`] or [`HudCard::fade_in_ease`].
    pub fade_in_curve: [u16; 4],
}

// `tile_border_width` and `floating_tile_dash` are the only floats and never NaN, so equality stays total.
impl Eq for HudCard {}

impl HudCard {
    /// The card while the system asks for more contrast: nothing shows through it, its second
    /// line is stronger and an outline marks its edge. No size and no place changes.
    #[must_use]
    pub const fn with_more_contrast(mut self) -> Self {
        self.background = self.background.alpha(100);
        self.detail = self.detail.alpha(90);
        self.border_width = 1;
        self
    }

    /// Height of the thumbnail in logical pixels: the 16:10 canvas of the
    /// layout preview, rounded to the nearest pixel.
    pub const fn thumbnail_height(&self) -> u32 {
        (self.thumbnail_width * 10 + 8) / 16
    }

    /// The colour of the sign of `level`, `None` when the level has none. `resolve` gives the value
    /// a role has now. The card is dark in both schemes, and a theme can name a red made for its
    /// light windows: the sign keeps 3:1 on the card, also over a white page.
    pub fn sign_color(
        &self,
        level: Level,
        resolve: &dyn Fn(ColorSpec) -> HudColor,
    ) -> Option<HudColor> {
        let sign = resolve(match level {
            Level::Warning => self.warning,
            Level::Failure => self.failure,
            Level::Info | Level::Success => return None,
        });
        let fill = resolve(self.background);
        let over_white = |part: u8| {
            let alpha = u32::from(fill.alpha_percent);
            ((u32::from(part) * alpha + 255 * (100 - alpha)).div_ceil(100)) as u8
        };
        let ground = [fill.red, fill.green, fill.blue].map(over_white);
        let [red, green, blue] = crate::accent::legible_accent(
            [sign.red, sign.green, sign.blue],
            &[ground],
            ColorScheme::Dark,
        );
        Some(HudColor {
            red,
            green,
            blue,
            ..sign
        })
    }

    /// How far under the top of the first line of the title, `line_height` high, its sign starts:
    /// the sign stands in the middle of that line.
    pub fn sign_top(&self, line_height: f64) -> f64 {
        (line_height - f64::from(self.sign)) / 2.0
    }

    /// The fade-in curve's control points `[x1, y1, x2, y2]` as unit fractions.
    /// Read them through [`HudCard::fade_in_ease`].
    pub fn fade_in_points(&self) -> [f64; 4] {
        self.fade_in_curve.map(|point| f64::from(point) / 1000.0)
    }

    /// The fade-in's eased progress at `progress` (0 to 1, clamped).
    /// Use it when translating the curve to a native animation.
    pub fn fade_in_ease(&self, progress: f64) -> f64 {
        if progress <= 0.0 {
            return 0.0;
        }
        if progress >= 1.0 {
            return 1.0;
        }
        let [x1, y1, x2, y2] = self.fade_in_points();
        let axis = |first: f64, second: f64, t: f64| {
            let inverse = 1.0 - t;
            3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
        };
        // The curve's x grows with t, so bisection finds the t of `progress`.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..32 {
            let middle = (low + high) / 2.0;
            if axis(x1, x2, middle) < progress {
                low = middle;
            } else {
                high = middle;
            }
        }
        axis(y1, y2, (low + high) / 2.0)
    }
}

/// The card's fill where the platform draws it over a blur material (HUD-MAC-MATERIAL): the
/// same `#1c1c1f` as [`HUD_CARD`], at 90%: a white page behind the material must not take the
/// contrast of the text and the signs.
pub const HUD_CARD_MATERIAL_FILL: ColorSpec = ColorSpec::role(Color::Overlay).alpha(90);

/// The look of a button on the HUD card, for a toolkit that has no native button for the dark card.
/// The card is dark in both schemes, so a button in the colours of the light scheme is wrong on it.
/// Its outline is the one of the card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HudButton {
    /// Height in logical pixels.
    pub height: u32,
    /// Padding at each side of the label in logical pixels.
    pub padding: u32,
    /// Corner radius in logical pixels.
    pub radius: u32,
    /// Fill at rest, over the card.
    pub fill: ColorSpec,
    /// Fill under the pointer, over the card.
    pub hover: ColorSpec,
    /// Colour of the label.
    pub text: ColorSpec,
    /// Font size of the label in logical pixels.
    pub font_size: u32,
    /// Font weight of the label.
    pub font_weight: Weight,
}

impl HudButton {
    /// How wide the button is: as wide as its label, `label` wide, and never wider than the
    /// `room` of a line.
    #[must_use]
    pub fn width(&self, label: u32, room: u32) -> u32 {
        (label + 2 * self.padding).min(room)
    }
}

/// The button on [`HUD_CARD`].
pub const HUD_BUTTON: HudButton = HudButton {
    height: 32,
    padding: 13,
    radius: 8,
    fill: ColorSpec::role(Color::OnOverlay).alpha(8),
    hover: ColorSpec::role(Color::OnOverlay).alpha(15),
    text: ColorSpec::role(Color::OnOverlay),
    font_size: 14,
    font_weight: Weight::Medium,
};

/// The gap the card's tree puts between its stacked lines and its buttons, as the name every
/// reader resolves; [`HudCard::line_gap`] holds the pixels.
pub const LINES_GAP: Spacing = Spacing::Tight;

/// The card, the same in the light and the dark theme.
pub const HUD_CARD: HudCard = HudCard {
    radius: 18,
    padding_top: BADGE.side / 2 + BADGE.space,
    padding_right: 20,
    padding_bottom: 12 + BADGE.space / 2,
    padding_left: 14,
    spacing: 14,
    line_gap: 6,

    background: ColorSpec::role(Color::Overlay).alpha(90),
    border_width: 0,
    text: ColorSpec::role(Color::OnOverlay),
    title_font_size: 17,
    title_font_weight: Weight::Heading,

    detail: ColorSpec::role(Color::OnOverlay).alpha(70),
    detail_font_size: 13,
    detail_font_weight: Weight::Regular, // no weight on `.hud small`: the regular face
    shadow_offset_y: 14,
    shadow_blur: 40,
    // `#0007`
    shadow: HudColor {
        red: 0,
        green: 0,
        blue: 0,
        alpha_percent: 47,
    },
    badge_outside: BADGE.side / 2,
    sign: 19,
    sign_gap: 7,
    warning: ColorSpec::role(Color::Warning),
    failure: ColorSpec::role(Color::Danger),
    thumbnail_width: 86,
    thumbnail_radius: 6,
    thumbnail_background: ColorSpec::role(Color::OnOverlay).alpha(8),
    // The tiles read the theme accent, never the prototype teal.
    tile_border: ColorSpec::role(Color::Accent),
    tile_border_width: 1.5,
    tile_fill: ColorSpec::role(Color::Accent).alpha(20),
    main_tile: ColorSpec::role(Color::OverlayAccent),
    tile_radius: 4,
    floating_tile_dash: (3.0, 2.0),
    vertical_center_percent: 44,
    fade_in_ms: 160,
    fade_in_scale_percent: 96,
    fade_in_curve: [0, 0, 580, 1000],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Bound the contrast over each cell of the RGB cube, not only at its black and white ends.
    #[test]
    fn what_the_card_draws_reads_over_any_background() {
        let over = |top: HudColor, under: [f64; 3]| {
            let alpha = f64::from(top.alpha_percent) / 100.0;
            let top = [top.red, top.green, top.blue].map(|part| f64::from(part) / 255.0);
            std::array::from_fn(|i| top[i] * alpha + under[i] * (1.0 - alpha))
        };
        let light = |color: [f64; 3]| {
            let [red, green, blue] = color.map(|part| {
                if part <= 0.040_45 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
        };
        let steps = 16;
        let channel = |cell: u32| f64::from(cell) / f64::from(steps);
        for fill in [HUD_CARD.background, HUD_CARD_MATERIAL_FILL] {
            let fill = fill.resolve(true);
            for red in 0..steps {
                for green in 0..steps {
                    for blue in 0..steps {
                        // Compositing and luminance are monotone in each channel. The smallest
                        // possible ink luminance divided by the largest ground luminance bounds
                        // the contrast even between the sampled channel values.
                        let cell = [red, green, blue];
                        let dark = over(fill, cell.map(channel));
                        let lightest = over(fill, cell.map(|part| channel(part + 1)));
                        for (name, ink, least) in [
                            ("title", HUD_CARD.text.resolve(true), 4.5),
                            ("detail", HUD_CARD.detail.resolve(true), 4.5),
                            ("warning", HUD_CARD.warning.resolve(true), 3.0),
                            ("failure", HUD_CARD.failure.resolve(true), 3.0),
                        ] {
                            let ratio = light(over(ink, dark)) / light(lightest);
                            assert!(
                                ratio >= least,
                                "{name} over RGB cell {cell:?}: {ratio:.2}:1"
                            );
                        }
                        for fill in [HUD_BUTTON.fill, HUD_BUTTON.hover] {
                            let fill = fill.resolve(true);
                            let ratio =
                                light(over(HUD_BUTTON.text.resolve(true), over(fill, dark)))
                                    / light(over(fill, lightest));
                            assert!(ratio >= 4.5, "button over RGB cell {cell:?}: {ratio:.2}:1");
                        }
                    }
                }
            }
        }
    }

    /// The red of Adwaita and of Greybird for light windows is too dark for the card.
    #[test]
    fn a_sign_in_the_red_of_a_light_theme_becomes_readable_on_the_card() {
        let theme_red = HudColor {
            red: 204,
            green: 0,
            blue: 0,
            alpha_percent: 100,
        };
        let light_theme = |spec: ColorSpec| {
            if spec == HUD_CARD.failure {
                theme_red
            } else {
                spec.resolve(true)
            }
        };
        let sign = HUD_CARD.sign_color(Level::Failure, &light_theme).unwrap();
        let ratio = |ink: HudColor| {
            crate::wcag::contrast_ratio(
                [ink.red, ink.green, ink.blue].map(f64::from),
                [51.0, 51.0, 54.0],
            )
        };
        assert!(ratio(theme_red) < 3.0 && ratio(sign) >= 3.0, "{sign:?}");
        assert!(sign.red > sign.green && sign.red > sign.blue, "still red");
        for level in [Level::Warning, Level::Failure] {
            let own = HUD_CARD.sign_color(level, &|spec| spec.resolve(true));
            let role = if level == Level::Warning {
                HUD_CARD.warning
            } else {
                HUD_CARD.failure
            };
            assert_eq!(own, Some(role.resolve(true)), "a readable colour stays");
        }
        assert_eq!(HUD_CARD.sign_color(Level::Info, &light_theme), None);
    }

    #[test]
    fn a_button_is_as_wide_as_its_label_and_stays_in_its_line() {
        assert_eq!(HUD_BUTTON.width(40, 300), 66);
        assert_eq!(HUD_BUTTON.width(290, 300), 300);
    }

    #[test]
    fn the_sign_stands_in_the_middle_of_its_line() {
        assert_eq!(HUD_CARD.sign_top(f64::from(HUD_CARD.sign)), 0.0);
        assert_eq!(HUD_CARD.sign_top(f64::from(HUD_CARD.sign) + 3.0), 1.5);
        assert_eq!(HUD_CARD.sign_top(f64::from(HUD_CARD.sign) - 1.0), -0.5);
    }

    #[test]
    fn the_fade_in_points_are_a_valid_bezier_for_every_toolkit() {
        // Easing APIs require x control points in [0, 1].
        let [x1, _, x2, _] = HUD_CARD.fade_in_points();
        assert!(
            (0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2),
            "{x1}, {x2}"
        );
    }

    #[test]
    fn the_fade_runs_from_zero_to_one_and_leads_a_linear_ramp() {
        assert_eq!(HUD_CARD.fade_in_ease(0.0), 0.0);
        assert_eq!(HUD_CARD.fade_in_ease(1.0), 1.0);
        for (progress, eased) in [(0.25, 0.378_138), (0.5, 0.684_643), (0.75, 0.906_535)] {
            let got = HUD_CARD.fade_in_ease(progress);
            assert!((got - eased).abs() < 1e-5, "{progress}: {got}");
        }
    }

    #[test]
    fn the_fade_clamps_progress_outside_the_unit_interval() {
        assert_eq!(HUD_CARD.fade_in_ease(-1.0), 0.0);
        assert_eq!(HUD_CARD.fade_in_ease(2.0), 1.0);
    }

    #[test]
    fn the_identity_curve_is_linear() {
        let linear = HudCard {
            fade_in_curve: [0, 0, 1000, 1000],
            ..HUD_CARD
        };
        assert!((linear.fade_in_ease(0.3) - 0.3).abs() < 1e-9);
    }
}
