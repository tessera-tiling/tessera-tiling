// SPDX-License-Identifier: GPL-3.0-or-later
//! Colours, glyphs and pictures: how a node is painted from the core's drawn values.

use super::*;
use crate::platform::theme;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui::toolkit::component::TagTone;
use tessera_ui::toolkit::drawn::WinTagSkin;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui_tables::windows::ContrastTheme;
use windows_reactor::CaptionButtonColors;

/// Whether the window paints dark: the scheme the user chose for the window, or the system's
/// when the choice follows the system.
pub(crate) fn is_dark() -> bool {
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

/// The fill of a row that is picked or records, and the colours of a contrast theme for what
/// stands on it. The fill is the tint its layout names, translucent over whatever surface the page
/// draws (WinUI's own layer, which no role of the table names); a contrast theme takes no tint.
pub(super) fn picked_fill(node: &TreeNode) -> Option<(Color, Option<ContrastTheme>)> {
    let drawn = DrawnValues::for_design(Design::Windows);
    let tint = child_hints(node, false, &WinUiTranslation::default(), &drawn).selected_fill?;
    if node.state != NodeState::Checked(true) {
        return None;
    }
    if let Some((theme, pair)) = theme::contrast().zip(drawn.windows_contrast_row(tint)) {
        let row = theme.on_row(pair);
        return Some((rgb(row.window), Some(row)));
    }
    let bgr = theme::contrast().map_or_else(
        || Win32Translation::role(tint.color, is_dark()),
        |contrast| contrast.fill(ColorSpec::role(tint.color)),
    );
    let alpha = (u32::from(tint.percent.min(100)) * 255 + 50) / 100;
    let fill = Color::argb(alpha as u8, bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8);
    Some((fill, None))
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

impl Painter<'_, '_> {
    /// What `draw` gives for the row `node`, in the colours its fill asks for, and that fill.
    pub(super) fn on_fill(
        &self,
        node: &TreeNode,
        draw: impl FnOnce() -> View,
    ) -> (Option<Color>, View) {
        let (fill, theme) = picked_fill(node).unzip();
        let outer = self.row_theme.replace(theme.flatten());
        let view = draw();
        self.row_theme.set(outer);
        (fill, view)
    }

    /// [`role`] for a text that stands on the row being drawn.
    pub(super) fn ink(&self, role: Role) -> Color {
        let contrast = self.row_theme.get().or_else(theme::contrast);
        if role == Role::Accent && contrast.is_none() {
            return accent_text();
        }
        ink_with(ColorSpec::role(role), is_dark(), contrast.as_ref())
    }

    /// The symbol of a node that stands on the row being drawn; a button and a tile have a ground
    /// of their own.
    pub(super) fn row_symbol(&self, node: &TreeNode) -> Option<Image> {
        let contrast = self.row_theme.get().or_else(theme::contrast);
        symbol_image(self.resolved.get(&node.id)?, self.localizer, contrast)
    }
}

/// `row` on its `fill`. The element is the same with and without one: another kind would make the
/// controls in the row again, and the one with the focus would lose it.
pub(super) fn filled(row: Border, fill: Option<Color>) -> Border {
    match fill {
        Some(fill) => row.background(fill),
        None => row,
    }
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

/// The line of a card, as translucent as the core gives it.
pub(crate) fn card_stroke() -> Color {
    let (alpha, bgr) = Win32Translation::card_stroke(is_dark(), theme::contrast());
    Color {
        a: alpha,
        ..rgb(bgr)
    }
}

/// The ink of a text in the accent colour on a card.
pub(super) fn accent_text() -> Color {
    if theme::contrast().is_some() {
        return role(Role::Accent);
    }
    let dark = is_dark();
    native_color(DrawnValues::windows_accent_text(
        dark,
        accent_paint(dark, Role::Card),
        tessera_ui_platform_windows::accent_shade,
    ))
}

/// The caption buttons in the scheme of the window ([`PreferencesWindowPolicy::CAPTION_BUTTONS`]).
pub(crate) fn caption_buttons() -> CaptionButtonColors {
    let roles = PreferencesWindowPolicy::CAPTION_BUTTONS;
    CaptionButtonColors {
        ink: role(roles.ink),
        inactive_ink: role(roles.inactive_ink),
        active_fill: fill(ColorSpec::role(roles.active_fill), is_dark()),
    }
}

/// The accent the window paints with: the highlight of a contrast theme, which also stands in for
/// an accent the user chose here, else the accent in force.
pub(crate) fn accent() -> tessera_ui::preview::PreviewColor {
    theme::contrast().map_or_else(
        || tessera_ui_platform_windows::system_accent(is_dark()),
        |contrast| preview(contrast.highlight),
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
    let (fill, ink) =
        accent_paint(dark, Role::Card).action_with_system(enabled, contrast_pair(contrast));
    (native_color(fill), native_color(ink))
}

/// The highlight of a contrast theme and the text on it.
fn contrast_pair(contrast: Option<&ContrastTheme>) -> Option<([u8; 3], [u8; 3])> {
    contrast.map(|theme| {
        let fill = rgb(theme.highlight);
        let ink = rgb(theme.highlight_text);
        ([fill.r, fill.g, fill.b], [ink.r, ink.g, ink.b])
    })
}

/// The outline of a chosen permission level, with the arguments of [`primary_pair_in`].
pub(super) fn level_edge_in(dark: bool, contrast: Option<&ContrastTheme>) -> Color {
    native_color(accent_paint(dark, Role::Card).level_edge(contrast_pair(contrast)))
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

/// The approved compact Tessera mark in the title bar, at the scale of the window.
pub(crate) fn title_bar_mark_icon(localizer: &Localizer) -> Option<Image> {
    let mark = TreeNode::new(
        NodeId::root(tessera_ui::toolkit::id::Surface::Preferences).child("title-mark"),
        NodeKind::Diagram,
    )
    .with_symbol(Symbol::BrandMark)
    .with_decorative(true);
    let resolved = resolved_nodes(&mark, localizer, false);
    let image = symbol_image(resolved.get(&mark.id)?, localizer)?;
    Some(
        image
            .margin(Thickness::new(
                DesignValues::WINDOWS_LAYOUT_MARK_INSET,
                0.0,
                0.0,
                0.0,
            ))
            .vertical_alignment(VerticalAlignment::Center),
    )
}

pub(crate) fn weight(weight: Weight) -> FontWeight {
    FontWeight::new(weight.css()).unwrap_or(FontWeight::NORMAL)
}

/// The text scale the reader chose in the system, never below 1.
pub(crate) fn text_scale() -> f64 {
    windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.TextScaleFactor())
        .unwrap_or(1.0)
}

/// The room the native glyph of a radio button takes before its content.
pub(super) const RADIO_LEAD: u32 =
    Win32Translation::RADIO_GLYPH + Win32Translation::RADIO_CONTENT_GAP;

/// One pressed or free segment of a permission level. The face fills a segment `width` wide,
/// past the glyph of the radio button.
pub(super) fn level_segment(text: String, checked: bool, width: u32) -> Border {
    let drawn = DrawnValues::for_design(Design::Windows);
    let outline = DesignValues::LEVEL_OUTLINE_PX;
    // A free segment has the border too, in the colour of its track: choosing it moves nothing.
    let edge = if checked {
        level_edge_in(is_dark(), theme::contrast().as_ref())
    } else {
        role(drawn.levels().0)
    };
    crate::preferences::WinUiThemePalette::level_label(text, checked)
        .border_thickness(Thickness::uniform(outline))
        .border_brush(edge)
        .padding(Thickness::xy(
            f64::from(drawn.chip.padding_inline) - outline,
            f64::from(drawn.chip.padding_block) - outline,
        ))
        .min_width(f64::from(width.saturating_sub(RADIO_LEAD)))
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
        WinTagSkin::Failure => {
            let palette = super::symbol::Palette(contrast);
            let scheme = if dark {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
            let ground = TagTone::FAILURE_FILL.resolve_with(&palette, scheme);
            let text = TagTone::failure_ink(&palette, scheme);
            let alpha = (u32::from(ground.alpha_percent) * 255 + 50) / 100;
            let ground = Color::argb(alpha as u8, ground.red, ground.green, ground.blue);
            (
                ground,
                Color::rgb(text.red, text.green, text.blue),
                Some(ground),
            )
        }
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
    if theme::contrast().map_or_else(is_dark, |contrast| contrast.is_dark()) {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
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
        if expose_ids { "" } else { name },
        localizer,
        compact,
        drawn,
        tessera_ui::preview::artwork::PictureContext {
            dark: scheme == ColorScheme::Dark,
            high_contrast: theme::contrast().is_some(),
            size: (width, height),
            playback: tessera_ui::preview::artwork::Playback::Still,
        },
        super::picture::reduced_motion(),
    )
}

pub(crate) fn picture_with(
    node: &TreeNode,
    name: &str,
    localizer: &Localizer,
    compact: bool,
    drawn: DrawnValues,
    context: tessera_ui::preview::artwork::PictureContext,
    reduced: bool,
) -> Option<View> {
    let (width, height) = context.size;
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

    let picture = View::component::<super::picture::Picture>(super::picture::PictureInput {
        node: node.clone(),
        resolved: Rc::new(resolved),
        context,
        name: name.to_owned(),
        reduced,
    });
    if node.miniature.is_some() {
        Some(
            windows_reactor::Viewbox::new()
                .stretch(Stretch::Uniform)
                .max_width(width)
                .content(picture)
                .into(),
        )
    } else {
        Some(picture)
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
