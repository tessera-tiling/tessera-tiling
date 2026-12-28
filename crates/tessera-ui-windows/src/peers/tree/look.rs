// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours, glyphs and pictures: how a node is painted from the core's drawn values.

use super::*;
use crate::platform::theme;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::drawn::WinTagSkin;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui_tables::windows::ContrastTheme;

/// The Segoe Fluent Icons glyph of a button's symbol; a symbol with no glyph of its own has none.
pub(super) fn glyph(symbol: Option<Symbol>) -> Option<&'static str> {
    Some(match symbol? {
        Symbol::Section(section) => crate::preferences::pages::nav_glyph(section),
        Symbol::Plus => "\u{E710}",
        Symbol::Copy => "\u{E8C8}",
        Symbol::MoveEarlier => "\u{E70E}",
        Symbol::MoveLater => "\u{E70D}",
        Symbol::Clear => "\u{E711}",
        Symbol::Edit => "\u{E70F}",
        Symbol::Remove => "\u{E74D}",
        Symbol::Disclosure => "\u{E76C}",
        Symbol::Level(Level::Info) => "\u{E946}",
        Symbol::Level(Level::Success) => "\u{E73E}",
        Symbol::Level(Level::Warning) => "\u{E7BA}",
        Symbol::Level(Level::Failure) => "\u{EA39}",
        Symbol::Application(kind) => match kind {
            AppGlyph::Browser => "\u{E774}",
            AppGlyph::Terminal => "\u{E756}",
            AppGlyph::Editor => "\u{E70F}",
            AppGlyph::Calculator => "\u{E8EF}",
            AppGlyph::Folder => "\u{E8B7}",
            AppGlyph::Music => "\u{E8D6}",
            AppGlyph::Window => "\u{E8A7}",
        },
        _ => return None,
    })
}

/// The chevron of a fold header: down while its body stays shut, up once open.
pub(super) const fn fold_chevron(open: bool) -> &'static str {
    if open { "\u{E70E}" } else { "\u{E70D}" }
}

/// The size of that chevron: the expander glyph of the WinUI table, thinner than the title.
pub(super) fn fold_chevron_size() -> f64 {
    f64::from(Win32Translation::CHEVRON_GLYPH)
}

/// Whether the window paints dark: the scheme the user chose for the window, or the system's
/// when the choice follows the system.
pub(super) fn is_dark() -> bool {
    match theme::current() {
        SchemeChoice::Dark => true,
        SchemeChoice::Light => false,
        SchemeChoice::System => {
            WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark
        }
    }
}

pub(super) fn automation_heading(level: HeadingLevel) -> AutomationHeadingLevel {
    match crate::profile::uia_heading_level(level) {
        1 => AutomationHeadingLevel::Level1,
        2 => AutomationHeadingLevel::Level2,
        _ => AutomationHeadingLevel::Level3,
    }
}

/// The fill of a row that is picked or records: the tint its layout names, translucent over
/// whatever surface the page draws (WinUI's own layer, which no role of the table names).
pub(super) fn picked_fill(node: &TreeNode) -> Option<Color> {
    let tint = child_hints(
        node,
        false,
        &WinUiTranslation::default(),
        &DrawnValues::for_design(Design::Windows),
    )
    .selected_fill?;
    if node.state != NodeState::Checked(true) {
        return None;
    }
    // In a contrast theme the highlight stays a tint here: it marks the row, and the text on it
    // is still the text of the window.
    let bgr = theme::contrast().map_or_else(
        || Win32Translation::role(tint.color, is_dark()),
        |contrast| contrast.fill(ColorSpec::role(tint.color)),
    );
    let alpha = (u32::from(tint.percent.min(100)) * 255 + 50) / 100;
    Some(Color::argb(
        alpha as u8,
        bgr as u8,
        (bgr >> 8) as u8,
        (bgr >> 16) as u8,
    ))
}

/// The underline a focused text box draws: the system accent, kept at 3:1 on the surface of the
/// scheme in force (the stock one measured 2.74:1 under a dark dialog).
pub(super) fn focus_underline() -> ResourceOverrides {
    let accent = accent();
    ResourceOverrides::new().set(
        "TextControlBorderBrushFocused",
        Color::rgb(accent.0, accent.1, accent.2),
    )
}

/// Opaque state brushes keep the label readable over either card.
pub(super) fn primary_resources() -> ResourceOverrides {
    let fill = primary_pair(true).0;
    ResourceOverrides::new()
        .set("AccentButtonBackgroundPointerOver", fill)
        .set("AccentButtonBackgroundPressed", fill)
        .set("AccentButtonBackgroundDisabled", primary_pair(false).0)
}

pub(super) fn rgb(bgr: u32) -> Color {
    Color::rgb(bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8)
}

/// The colour of a text, a glyph or a line of `role` in the theme in force.
pub(super) fn role(role: Role) -> Color {
    ink(ColorSpec::role(role), is_dark())
}

/// The colour of a text, a glyph or a line of `spec`: that of the contrast theme when one is
/// on, else of the light or the dark table.
pub(crate) fn ink(spec: ColorSpec, dark: bool) -> Color {
    ink_with(spec, dark, theme::contrast().as_ref())
}

/// [`ink`] with the contrast theme as an argument: a test drives a plain machine and one with a
/// contrast theme without the setting of the machine taking part.
pub(crate) fn ink_with(spec: ColorSpec, dark: bool, contrast: Option<&ContrastTheme>) -> Color {
    let bytes = |value: u32| {
        let [r, g, b, _] = value.to_le_bytes();
        [r, g, b]
    };
    let value = contrast.map_or_else(
        || Win32Translation::color(spec, dark),
        |theme| theme.ink(spec.role),
    );
    native_color(tessera_ui::wcag::PreferencesPalette::Windows.ink(
        spec.role,
        bytes(value),
        contrast.is_some(),
        |role| {
            bytes(contrast.map_or_else(
                || Win32Translation::role(role, dark),
                |theme| theme.fill(ColorSpec::role(role)),
            ))
        },
    ))
}

/// The colour of a surface painted with `spec`, as [`ink`] picks it.
pub(super) fn fill(spec: ColorSpec, dark: bool) -> Color {
    rgb(fill_bgr(spec, dark))
}

fn fill_bgr(spec: ColorSpec, dark: bool) -> u32 {
    theme::contrast().map_or_else(
        || Win32Translation::color(spec, dark),
        |contrast| contrast.fill(spec),
    )
}

/// The accent the window paints with: the highlight of a contrast theme, which also stands in for
/// an accent the user chose here, else the accent in force.
pub(crate) fn accent() -> tessera_ui::preview::PreviewColor {
    theme::contrast().map_or_else(tessera_ui_platform_windows::system_accent, |contrast| {
        preview(contrast.highlight)
    })
}

/// The ink of a text or a glyph in the accent. A highlight is a ground, so in a contrast theme
/// the ink is that of the window.
pub(super) fn accent_ink() -> Color {
    theme::contrast().map_or_else(
        || native_color(accent_paint(is_dark(), Role::WindowBackground).text()),
        |contrast| rgb(contrast.window_text),
    )
}

fn native_color([r, g, b]: [u8; 3]) -> Color {
    Color::rgb(r, g, b)
}

fn accent_paint(dark: bool, role: Role) -> tessera_ui::accent::AccentPaint {
    let ground = |role| {
        let [r, g, b, _] = Win32Translation::role(role, dark).to_le_bytes();
        [r, g, b]
    };
    tessera_ui::accent::AccentPaint::in_preferences(
        accent_bytes(dark),
        dark,
        ground(Role::WindowBackground),
        ground(Role::Card),
        ground(Role::Sidebar),
    )
    .with_ground(ground(role))
}

pub(super) fn primary_pair(enabled: bool) -> (Color, Color) {
    primary_pair_in(enabled, is_dark(), theme::contrast().as_ref())
}

/// [`primary_pair`] with the scheme and the contrast theme as arguments ([`ink_with`]).
pub(super) fn primary_pair_in(
    enabled: bool,
    dark: bool,
    contrast: Option<&ContrastTheme>,
) -> (Color, Color) {
    let native = contrast.map(|theme| {
        let fill = rgb(theme.highlight);
        let ink = rgb(theme.highlight_text);
        ([fill.r, fill.g, fill.b], [ink.r, ink.g, ink.b])
    });
    let (fill, ink) = accent_paint(dark, Role::Card).action_with_system(enabled, native);
    (native_color(fill), native_color(ink))
}

fn accent_bytes(dark: bool) -> [u8; 3] {
    tessera_ui_platform_windows::system_raw_accent(dark)
}

const fn preview(bgr: u32) -> tessera_ui::preview::PreviewColor {
    tessera_ui::preview::PreviewColor(bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8)
}

pub(super) fn brand_color(color: tessera_ui::preview::PreviewColor) -> Color {
    Color::rgb(color.0, color.1, color.2)
}

/// The approved compact Tessera mark in the title bar.
pub(crate) fn title_bar_mark_icon() -> Image {
    Image::new()
        .source_data(EncodedImage::new(
            include_bytes!("../../../../tessera-ui/assets/menubar/tessera-menubar-18.png").to_vec(),
        ))
        .width(f64::from(
            tessera_ui::toolkit::design_values::DesignValues::GLYPH_SIDE,
        ))
        .height(f64::from(
            tessera_ui::toolkit::design_values::DesignValues::GLYPH_SIDE,
        ))
        .margin(Thickness::new(
            tessera_ui::toolkit::design_values::DesignValues::WINDOWS_LAYOUT_MARK_INSET,
            0.0,
            0.0,
            0.0,
        ))
        .vertical_alignment(VerticalAlignment::Center)
}

pub(crate) fn weight(weight: Weight) -> FontWeight {
    FontWeight::new(weight.css()).unwrap_or(FontWeight::NORMAL)
}

/// One pressed or free segment of a permission level.
pub(super) fn level_segment(text: String, checked: bool) -> Border {
    let drawn = DrawnValues::for_design(Design::Windows);
    crate::preferences::WinUiThemePalette::level_label(text, checked)
        .padding(Thickness::xy(
            f64::from(drawn.chip.padding_inline),
            f64::from(drawn.chip.padding_block),
        ))
        .corner_radius(f64::from(drawn.control_radius))
}

/// The filled frame of a verdict on a rule.
pub(super) fn verdict_frame(level: Level, dark: bool) -> Border {
    let rules = DrawnValues::for_design(Design::Windows).rules;
    Border::new()
        .background(rgb(verdict_fill(level, dark)))
        .padding(Thickness::xy(
            f64::from(rules.verdict_padding_inline),
            f64::from(rules.verdict_padding_block),
        ))
}

/// The picture a Preview or Diagram node declares, painted by the core's plan as an SVG image;
/// the label of its badge is a text block over it, because an SVG image source draws no text.
pub(super) fn verdict_fill(level: Level, dark: bool) -> u32 {
    let drawn = DrawnValues::for_design(Design::Windows);
    let scheme = if dark { drawn.dark } else { drawn.light };
    fill_bgr(scheme.verdict_fill(level), dark)
}

/// The fill of a notice in a box: a share of the ink of its level over the plain fill of a notice.
/// A contrast theme takes no blend, so there the box has the colour of the window.
pub(super) fn notice_fill(level_ink: Color, dark: bool) -> Color {
    let drawn = DrawnValues::for_design(Design::Windows);
    let plain = drawn.banner.fill;
    let base = fill(if dark { plain.dark } else { plain.light }, dark);
    if theme::contrast().is_some() {
        return base;
    }
    let strength = u32::from(drawn.notice_fill_percent);
    let mix = |under: u8, over: u8| {
        ((u32::from(under) * (100 - strength) + u32::from(over) * strength) / 100) as u8
    };
    Color::rgb(
        mix(base.r, level_ink.r),
        mix(base.g, level_ink.g),
        mix(base.b, level_ink.b),
    )
}

/// What paints a pill: its drawn values, the width of its border and its fill, outline and
/// ink. The pill that names what a rule does (`.fx`) takes the accent's soft tint and no
/// border; the outlined pills (`.tag`, `.here`) take a border and no fill.
pub(super) fn tag_paint(look: Look, dark: bool) -> TagPaint {
    let drawn = DrawnValues::for_design(Design::Windows);
    let contrast = theme::contrast();
    let plan = drawn.windows_tag_paint(look, contrast.is_some());
    let (outline, ink, fill) = match plan.skin {
        WinTagSkin::Roles(outline, ink) => (role(outline), role(ink), None),
        WinTagSkin::AccentOutline => {
            let ink = native_color(accent_paint(dark, Role::Card).text());
            (ink, ink, None)
        }
        WinTagSkin::AccentTint => {
            let paint = accent_paint(dark, Role::Card);
            let (ground, ink) = paint.tag();
            (
                native_color(paint.text()),
                native_color(ink),
                Some(native_color(ground)),
            )
        }
        WinTagSkin::Badge(level) => {
            let (ground, ink) = drawn.nav_badge.colors(level, dark);
            let ink = native_color(ink);
            (ink, ink, Some(native_color(ground)))
        }
        WinTagSkin::ContrastWindow => {
            let contrast = contrast.expect("contrast plan uses system colors");
            let ink = rgb(contrast.window_text);
            (ink, ink, Some(rgb(contrast.window)))
        }
    };
    TagPaint {
        values: plan.values,
        border_width: plan.border_width,
        fill,
        outline,
        ink,
    }
}

/// What paints a tag pill (see [`tag_paint`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TagPaint {
    pub(super) values: TagValues,
    pub(super) border_width: u32,
    pub(super) fill: Option<Color>,
    pub(super) outline: Color,
    pub(super) ink: Color,
}

/// The scheme a picture is drawn in: that of the ground under it.
pub(super) fn picture_scheme() -> ColorScheme {
    match theme::contrast() {
        Some(contrast) if contrast.is_dark() => ColorScheme::Dark,
        Some(_) => ColorScheme::Light,
        None => WindowsEnvironmentAppearance::default().color_scheme(),
    }
}

pub(super) fn preview_width(
    node: &TreeNode,
    frame: &tessera_ui::toolkit::component::PreviewFrame,
) -> f64 {
    let card = DesignValues::metric(Measure::AreaCardMinWidth).map(f64::from);
    frame
        .cap_width
        .or_else(|| node.miniature.as_ref().and(card))
        .unwrap_or_else(|| f64::from(Win32Translation.metric(Measure::PageColumnMaxWidth)))
}

pub(super) fn picture(
    node: &TreeNode,
    name: &str,
    expose_ids: bool,
    localizer: &Localizer,
    compact: bool,
) -> Option<View> {
    let scheme = picture_scheme();
    let raw = theme::contrast().map_or_else(
        || {
            let [r, g, b] = accent_bytes(scheme == ColorScheme::Dark);
            tessera_ui::preview::PreviewColor(r, g, b)
        },
        |contrast| preview(contrast.highlight),
    );
    let drawn = DrawnValues::DEFAULT.with_accent(raw);
    let (width, height) = if let Some(frame) = &node.preview {
        let width = preview_width(node, frame);
        (width, width * frame.aspect)
    } else {
        let geometry = node.diagram.as_ref()?;
        let width = f64::from(DiagramGeometry::ROW_COLUMN_WIDTH);
        (
            width,
            width * f64::from(geometry.height) / f64::from(geometry.width),
        )
    };
    picture_with(
        node,
        name,
        expose_ids,
        localizer,
        compact,
        drawn,
        scheme == ColorScheme::Dark,
        (width, height),
        theme::contrast().is_some(),
        super::picture::reduced_motion(),
    )
}

pub(crate) fn picture_with(
    node: &TreeNode,
    name: &str,
    expose_ids: bool,
    localizer: &Localizer,
    compact: bool,
    drawn: DrawnValues,
    dark: bool,
    (width, height): (f64, f64),
    high_contrast: bool,
    reduced: bool,
) -> Option<View> {
    let mut resolved = tessera_ui::toolkit::factory::ResolvedNode::of(
        node,
        None,
        0,
        tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
            x: 0,
            y: 0,
            width: width.round() as u32,
            height: height.round() as u32,
        }),
        localizer,
        Rc::new(drawn),
    );
    resolved.compact = compact;
    let context = tessera_ui::preview::artwork::PictureContext {
        dark,
        high_contrast,
        size: (width, height),
        playback: if reduced {
            tessera_ui::preview::artwork::Playback::Still
        } else {
            tessera_ui::preview::artwork::Playback::At(0)
        },
    };
    let animated = resolved.picture_artwork(context)?;
    let initial = initial_artwork(&resolved, context)?;
    Some(View::component::<super::picture::Picture>(
        super::picture::PictureInput {
            node: node.clone(),
            resolved: Rc::new(resolved),
            context,
            name: if !name.is_empty() && !expose_ids {
                name.to_owned()
            } else {
                String::new()
            },
            initial,
            duration_ms: if reduced { 0 } else { animated.duration_ms },
            frame_ms: animated.frame_ms,
        },
    ))
}
fn initial_artwork(
    resolved: &tessera_ui::toolkit::factory::ResolvedNode,
    context: tessera_ui::preview::artwork::PictureContext,
) -> Option<tessera_ui::preview::artwork::Frame> {
    resolved.picture_artwork(tessera_ui::preview::artwork::PictureContext {
        playback: tessera_ui::preview::artwork::Playback::Still,
        ..context
    })
}

#[cfg(test)]
mod initial_picture_tests {
    use super::*;
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;

    #[test]
    fn animated_picture_first_source_is_the_still() {
        let node = tessera_ui::preferences::pages::previews::sample_preview(
            &NodeId::root(Surface::Preferences),
            "animated",
            tessera_core::layout::LayoutId::Tall,
            &DrawnValues::DEFAULT,
            None,
            5,
            Some(tessera_core::layout::LayoutOptions::default()),
        );
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let context = PictureContext {
            dark: false,
            high_contrast: false,
            size: (160.0, 100.0),
            playback: Playback::At(0),
        };
        let initial = initial_artwork(&resolved, context).unwrap();
        let still = resolved
            .picture_artwork(PictureContext {
                playback: Playback::Still,
                ..context
            })
            .unwrap();
        assert_eq!(
            crate::preferences::svg::artwork_png(&initial, 160.0, 100.0),
            crate::preferences::svg::artwork_png(&still, 160.0, 100.0),
            "the first published source must show the still picture"
        );
    }
}

/// `image` with the label of its badge over it: `SvgImageSource` draws no text.
pub(crate) fn badged(image: Image, badge: Option<BadgeLabel>) -> View {
    let Some(label) = badge else {
        return image.into();
    };
    let ink = label.ink;
    Grid::new()
        .keyed_children([
            KeyedView::new("picture", image),
            KeyedView::new(
                "badge",
                Border::new()
                    .margin(Thickness::new(label.x, label.y, 0.0, 0.0))
                    .width(label.width)
                    .height(label.height)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Top)
                    .content(
                        TextBlock::new()
                            .text(label.text)
                            .font_size(label.size)
                            .font_weight(if label.bold {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .foreground(Color::rgb(ink.red, ink.green, ink.blue))
                            .text_alignment(TextAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center),
                    ),
            ),
        ])
        .into()
}
