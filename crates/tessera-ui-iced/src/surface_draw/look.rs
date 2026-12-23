// SPDX-License-Identifier: GPL-3.0-or-later
//! The type, the fixed sizes and the theme roles every painted surface shares.

use iced::widget::{button, container};
use iced::{Color as Rgb, Theme};
use tessera_ui::toolkit::drawn::{DrawnValues, IconTileValues, TagValues};
use tessera_ui::toolkit::names::Color;

/// The system sans-serif family every text of the provider uses. iced's bundled face ships
/// without a bold weight, so a bold heading in it falls back to a monospace face.
#[cfg(target_os = "macos")]
const SYSTEM_SANS: &str = "Helvetica";
#[cfg(windows)]
const SYSTEM_SANS: &str = "Segoe UI";
#[cfg(not(any(target_os = "macos", windows)))]
const SYSTEM_SANS: &str = "DejaVu Sans";
pub(crate) const FONT: iced::Font = iced::Font::with_name(SYSTEM_SANS);

/// The painter's body text size; the measurer shapes at the same size.
pub(crate) const BODY: f32 = 16.0;
pub(crate) const HEADING_ONE: f32 = 28.0;
pub(crate) const HEADING_TWO: f32 = tessera_ui::toolkit::design_values::DesignValues::text(
    tessera_ui::toolkit::names::Text::Subhead,
) as f32;
/// The side of a check box, and the gap between it and its caption.
pub(crate) const CHECK_SIDE: u32 = 16;
pub(crate) const CHECK_GAP: u32 = 9;
/// The circle of a radio button and the gap before its label.
pub(crate) const RADIO_SIDE: u32 = 16;
pub(crate) const RADIO_GAP: u32 = 8;

/// The values of a pill the core draws for `look`, if it is one.
pub(crate) const fn pill(
    look: tessera_ui::toolkit::component::Look,
    drawn: &DrawnValues,
) -> Option<TagValues> {
    use tessera_ui::toolkit::component::Look;
    match look {
        Look::Tag(_) => Some(drawn.areas.tag),
        Look::Here => Some(drawn.areas.here),
        Look::NavBadge(_) => Some(drawn.nav_badge.pill),
        _ => None,
    }
}

/// The text size of a pill: its share of the body text.
pub(crate) fn pill_text(values: TagValues) -> f32 {
    BODY * values.text_percent as f32 / 100.0
}

/// iced's own theme for the light or dark mode, its primary the accent in force when the core
/// holds one.
fn native(dark: bool) -> Theme {
    let stock = if dark { Theme::Dark } else { Theme::Light };
    match tessera_ui::accent::accent_in_force(dark) {
        Some([red, green, blue]) => Theme::custom(
            String::from("Tessera"),
            iced::theme::Palette {
                primary: iced::Color::from_rgb8(red, green, blue),
                ..stock.palette()
            },
        ),
        None => stock,
    }
}

/// The role as the active theme resolves it: a role iced's palette names is that system
/// colour; any other role keeps the value `tessera-ui` declares.
pub(crate) fn role(color: Color, dark: bool) -> Rgb {
    let theme = native(dark);
    let palette = theme.extended_palette();
    match color {
        Color::WindowBackground | Color::Field => palette.background.base.color,
        Color::Text => palette.background.base.text,
        Color::Card | Color::Sidebar | Color::Surface => palette.background.weakest.color,
        Color::Outline | Color::Separator => palette.background.strong.color,
        Color::Hover | Color::Inset => palette.background.weak.color,
        Color::Accent | Color::Focus => palette.primary.base.color,
        Color::OnAccent => palette.primary.base.text,
        Color::Selection => palette.primary.weak.color,
        other => {
            let [red, green, blue] = other.srgb(dark);
            Rgb::from_rgb8(red, green, blue)
        }
    }
}

/// The iced theme of the surface: iced's own light or dark theme.
pub(crate) fn theme(dark: bool) -> Theme {
    native(dark)
}

/// A navigation row: its section's icon before the label, `open` when it is the open
    /// section, in the sidebar row's drawn values.
    Tab {
        label: String,
        icon: Option<TabIcon>,
        open: bool,
        row: tessera_ui::toolkit::drawn::SidebarItemValues,
    },
    /// The bar across the top of the window: the window's title, `inset` from the start, over the
    /// sidebar fill, with a separator under it.
    TitleBar {
        title: String,
        inset: u32,
    },
    /// The heading of a group of rows, or a row's title; `at` is where the title stands in the
    /// frame and how wide it may run, when the core's frames place it.
    Group {
        title: String,
        at: Option<(u32, u32, u32)>,
    },
    /// A container (page, list, window): its children draw, it draws nothing.
    Container,
    /// A decorative line across its frame between rows.
    Rule,
    /// A container drawn as a filled, rounded surface in a theme role (card, sidebar): its
    /// children draw over it.
    Surface(Color),
    /// One option of a choice that shows its options as radio buttons.
    Radio {
        label: String,
        selected: bool,
    },
    /// A picture the core plans and this crate paints on a canvas.
    Picture(
        Picture,
        std::sync::Arc<tessera_ui::toolkit::drawn::DrawnValues>,
    ),
    /// A node kind the painter has no widget for: shown, never dropped.
    Placeholder(String),
}

/// One node at its frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: NodeId,
    pub(crate) frame: (u32, u32, u32, u32),
    pub(crate) widget: Widget,
    pub(crate) enabled: bool,
    pub(crate) style: Style,
    /// What an assistive technology reads of the node, as the core declares it.
    pub(crate) semantics: Semantics,
}

/// The core's accessibility semantics of a painted node: `role` is `None` for a backdrop or a
/// fill, which an assistive technology never sees.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Semantics {
    pub(crate) order: Option<usize>,
    pub(crate) role: Option<tessera_ui::toolkit::component::Role>,
    /// The core's accessible name, else the node's text.
    pub(crate) name: String,
    /// What a reader hears after the name: the unit, the notes and why the control is off.
    pub(crate) description: Option<String>,
    pub(crate) expanded: Option<bool>,
    pub(crate) selected: Option<bool>,
    pub(crate) live: Option<tessera_ui::toolkit::component::Live>,
}

/// Preserve paint stacking while keeping the core's traversal order.
pub(crate) fn set_order(items: &mut [Item], tree: &tessera_ui::toolkit::component::Tree) {
    let order: std::collections::HashMap<_, _> = tree
        .nodes()
        .enumerate()
        .map(|(index, node)| (&node.id, index))
        .collect();
    for item in items {
        item.semantics.order = order.get(&item.id).copied();
    }
}

impl Semantics {
    /// The semantics the core resolved for `node`.
    pub(crate) fn of(node: &ResolvedNode) -> Self {
        use tessera_ui::toolkit::component::{NodeKind, NodeState};
        let checked = match &node.state {
            NodeState::Checked(value) => Some(*value),
            _ => None,
        };
        Self {
            order: None,
            expanded: checked.filter(|_| node.kind == NodeKind::Fold),
            selected: checked.filter(|_| node.kind == NodeKind::Chip),
            // A separator is decorative: no assistive technology lists it.
            role: (node.kind != tessera_ui::toolkit::component::NodeKind::Separator)
                .then_some(node.role),
            name: node
                .accessible_name
                .clone()
                .or_else(|| node.text.clone())
                .unwrap_or_default(),
            description: node.description.clone(),
            live: node.live,
        }
    }
}

/// How an item's text is set beyond its widget: the ink role, the size and weight of a heading,
/// and what an empty choice says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style {
    pub(crate) scrolls: bool,
    pub(crate) ink: Option<Color>,
    pub(crate) badge: Option<(
        tessera_ui::toolkit::drawn::NavBadgeValues,
        tessera_ui::toolkit::component::Level,
    )>,
    pub(crate) levels: Option<((Color, Color, Color), bool)>,
    /// Surface against which a notice glyph must retain graphical contrast.
    contrast_ground: Option<Color>,
    pub(crate) size: Option<f32>,
    pub(crate) bold: bool,
    pub(crate) monospace: bool,
    pub(crate) placeholder: Option<String>,
    /// A button with no frame of its own: a bare glyph or text.
    pub(crate) flat: bool,
    /// What fills a prominent button: the accent, or the colour of a failure when it destroys.
    pub(crate) fill: Option<Color>,
    pub(crate) wrap_answer: bool,
    /// The key cap a key hint draws in.
    pub(crate) keycap: Option<tessera_ui::toolkit::drawn::KeycapValues>,
}

/// A control's output for a node.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Msg(pub(crate) NodeId, pub(crate) IcedInput);

/// The surface a group, card or sidebar draws behind its rows: a card is iced's bordered box.
fn surface_style(theme: &Theme, fill: Color, dark: bool) -> container::Style {
    if fill == Color::Card {
        return container::bordered_box(theme);
    }
    container::Style {
        background: Some(role(fill, dark).into()),
        ..container::Style::default()
    }
}

pub(crate) fn button_style(
    style: &Style,
    theme: &Theme,
    status: button::Status,
    dark: bool,
) -> button::Style {
    if let Some(((track, fill, ink), on)) = style.levels {
        let mut level = button::secondary(theme, status);
        level.background = Some(role(if on { fill } else { track }, dark).into());
        level.text_color = role(if on { ink } else { Color::Text }, dark);
        return level;
    }
    // A destructive answer also carries the prominent button's OnAccent ink.
    if style.fill == Some(Color::Danger) {
        button::danger(theme, status)
    } else if style.fill == Some(Color::Accent) || style.ink == Some(Color::OnAccent) {
        accent_button(theme, status)
    } else if style.ink == Some(Color::OnSelection) {
        let mut pill = button::text(theme, status);
        pill.text_color = role(Color::OnSelection, dark);
        pill
    } else if style.flat {
        button::text(theme, status)
    } else {
        button::secondary(theme, status)
    }
}

pub(crate) fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    let [r, g, b, _] = theme.extended_palette().primary.base.color.into_rgba8();
    let ([r, g, b], [red, green, blue]) = tessera_ui::accent::accent_fill([r, g, b]);
    let mut style = button::primary(theme, status);
    if status != button::Status::Disabled {
        style.background = Some(Rgb::from_rgb8(r, g, b).into());
        style.text_color = Rgb::from_rgb8(red, green, blue);
    }
    style
}

/// A navigation row: plain text, tinted while its section is open.
pub(super) fn tab_style(theme: &Theme, status: button::Status, open: bool, dark: bool) -> button::Style {
    let mut style = button::text(theme, status);
    if open {
        style.background = Some(role(Color::Selection, dark).into());
        style.text_color = role(Color::Text, dark);
        style.border = container::bordered_box(theme).border.width(0);
    }
    style
}

pub(super) fn tile_style(tile: IconTileValues, dark: bool) -> container::Style {
    let color = |spec: tessera_ui::toolkit::names::ColorSpec| {
        let base = role(spec.role, dark);
        let Some(mix) = spec.mix else {
            return base;
        };
        let other = role(mix.with, dark);
        let blend = |a: f32, b: f32| a + (b - a) * f32::from(mix.percent) / 100.0;
        Rgb::from_rgb(
            blend(base.r, other.r),
            blend(base.g, other.g),
            blend(base.b, other.b),
        )
    };
    container::Style {
        background: Some(color(tile.fill).into()),
        text_color: Some(color(tile.ink)),
        // The fallback renderer keeps the same outline as other grounds in both themes.
        border: iced::Border {
            color: role(Color::Outline, dark),
            width: tile.edge as f32,
            radius: (tile.radius as f32).into(),
        },
        ..Default::default()
    }
}
