// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the shared widgets: previews, cards, toasts, keycaps, rows, fields and tags.

use super::*;

/// The grid and strokes of the Mouse option diagram.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiagramValues {
    /// Width of the grid.
    pub width: i16,
    /// Height of the grid.
    pub height: i16,
    /// Corner radius of a window frame, in grid units.
    pub frame_radius: f64,
    /// Stroke width, in grid units.
    pub stroke: f64,
    /// Dash and gap of the inactive window, in grid units.
    pub dash: f64,
    /// The ends and the corners of every stroke.
    pub line_ends: LineEnds,
}

/// The drawing constants of a layout preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewValues {
    /// The logical screen area.
    pub area: Rect,
    /// Space between the canvas edge and the windows.
    pub canvas_padding: f64,
    /// Corner radius of the canvas.
    pub canvas_radius: f64,
    /// Space between two windows.
    pub window_gap: f64,
    /// Corner radius of a window.
    pub window_radius: f64,
    /// Stroke width of a window.
    pub window_stroke: f64,
    /// How many windows the picture of the spacing arranges: the count the Spacing page and
    /// the spacing thumbnail hand to the layout, one value for every provider.
    pub spacing_windows: u64,
    /// The title bar of a window.
    pub title_bar: TitleBarValues,
}

/// The title bar of a preview window: a line, in logical units from the
/// window's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarValues {
    /// Distance from the top edge to the line under the title bar.
    pub line_y: f64,
    /// Thickness of the line.
    pub line_height: f64,
    /// Opacity of the line, relative to its window.
    pub line_opacity: f64,
}

/// The picture of a layout in the tray menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuValues {
    /// Corner radius of a window, in logical pixels.
    pub tile_radius: f64,
    /// The translucent grey the picture lies on (`#8883`).
    pub backdrop: PreviewColor,
    /// Opacity of the backdrop, 0 to 1.
    pub backdrop_alpha: f64,
    /// Size of the "+N" text, in logical pixels.
    pub badge_text_size: f64,
    /// Corner radius of the tray menu thumbnail, in logical pixels.
    pub thumbnail_radius: f64,
    /// Weight of the "+N" text.
    pub badge_text_weight: Weight,
    /// Width of the layout thumbnail beside a layout entry, in logical pixels; a library
    /// converts the unit and keeps no size of its own.
    pub thumbnail_width: f64,
    /// Width of the border of the tray menu thumbnail, in logical pixels; the border lies
    /// inside the picture, so half of it is the inset its stroke is centred by.
    pub tile_border_width: f64,
}

impl MenuValues {
    /// Height of the layout thumbnail: the HUD thumbnail's 16:10 aspect.
    pub fn thumbnail_height(&self) -> f64 {
        self.thumbnail_width * THUMBNAIL_ASPECT
    }
}

/// The desktop notice a window-count or layout change posts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NoticeValues {
    /// How long the notice shows, in milliseconds.
    pub timeout_ms: u32,
    /// How long a notice with an action shows, in milliseconds: the time to read and press it.
    pub action_timeout_ms: u32,
}

/// Size, weight and colour of a [`DrawnText`] style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnTextValues {
    /// Size, in logical pixels.
    pub size: u32,
    /// Weight.
    pub weight: Weight,
    /// Colour.
    pub color: ColorSpec,
}

/// How a window of a picture is drawn, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowStyleValues {
    /// Border width; the border lies inside the window, as a CSS border does.
    pub border: f64,
    /// Corner radius.
    pub radius: f64,
    /// Whether the line under the title bar shows.
    pub title_line: bool,
}

/// The "+N" badge at the lower right of a picture, in pixels (`.lv-more`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeValues {
    /// Distance from the right edge.
    pub right: f64,
    /// Distance from the bottom edge.
    pub bottom: f64,
    /// Text size.
    pub text: f64,
    /// Padding before and after the text.
    pub padding: f64,
    /// Height.
    pub height: f64,
    /// Corner radius.
    pub radius: f64,
    /// Weight of the text.
    pub weight: Weight,
}

/// How a layout picture is drawn, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureValues {
    /// Share of the theme's ink that the canvas takes.
    pub canvas_ink: f64,
    /// Corner radius of the canvas.
    pub canvas_radius: f64,
    /// Distance of the title line from the top edge of a window.
    pub title_top: f64,
    /// Thickness of the title line.
    pub title_thickness: f64,
    /// Narrowest window, in logical units, that shows a title line.
    pub title_min_width: f64,
    /// Room a window keeps under its title line before the line shows.
    pub title_clearance: f64,
    /// A window of the big picture (`.lv.big i`).
    pub big: WindowStyleValues,
    /// A window of the small picture on a row or a card (`.lv i`).
    pub small: WindowStyleValues,
    /// Width from which a picture is the big one.
    pub big_from: f64,
    /// The "+N" badge.
    pub badge: BadgeValues,
}

/// The thumbnail of an area: its spacing, its floating windows and their look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThumbnailValues {
    /// Gap between windows and distance from the picture edge, in pixels (`thumb` gap and pad).
    pub spacing: u32,
    /// Most floating windows a thumbnail shows.
    pub floating_max: usize,
    /// Where the first floating window starts, as a share of the scene.
    pub floating_start: (f64, f64),
    /// How far each next floating window moves up and to the left, as a share of the scene.
    pub floating_step: (f64, f64),
    /// Size of a floating window, as a share of the scene.
    pub floating_size: (f64, f64),
    /// Layers of the shadow of a floating window.
    pub shadow_layers: u32,
    /// How far the shadow sits below the window, in pixels.
    pub shadow_offset: f64,
    /// How much each shadow layer grows past the one before, in pixels.
    pub shadow_growth: f64,
    /// Opacity of each shadow layer.
    pub shadow_alpha: f64,
    /// Colour of every shadow layer; its opacity is `shadow_alpha`.
    pub shadow_color: PreviewColor,
    /// Dash and gap of the outline of a floating window, in pixels.
    pub dash: (f64, f64),
    /// Size of the letter, in pixels.
    pub letter: f64,
    /// Weight of the letter.
    pub letter_weight: Weight,
}

/// The frame around the picture of the spacing, and the desktop panel strip over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenValues {
    /// Width of the frame, in pixels.
    pub width: i32,
    /// Height of the frame without the panel strip, in pixels.
    pub height: i32,
    /// Room between the frame edge and the picture.
    pub padding: f64,
    /// Corner radius of the frame.
    pub radius: f64,
    /// Share of the theme's ink that the ring around the frame takes.
    pub ring_ink: f64,
    /// Stroke width of the ring around the frame, in pixels.
    pub ring_stroke: f64,
    /// Opacity of the accent at the start of the frame gradient.
    pub gradient_start: f64,
    /// Opacity of the brand at the end of the frame gradient.
    pub gradient_end: f64,
    /// Height of the panel strip, in pixels (`.panelbar`).
    pub bar: f64,
    /// Height of the panel strip, in logical units of the scene.
    pub bar_logical: f64,
    /// Gap under the panel strip, in pixels.
    pub bar_gap: f64,
    /// Corner radius of the panel strip, in pixels.
    pub bar_radius: f64,
    /// Share of the theme's ink that the panel strip takes.
    pub bar_ink: f64,
}

/// A card: a bordered, rounded group of rows (`--r-list`, `--row-pad`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CardValues {
    /// Corner radius, in logical pixels.
    pub radius: u32,
    /// Padding above and below the content.
    pub padding_block: u32,
    /// Padding left and right of the content.
    pub padding_inline: u32,
    /// Border width.
    pub border_width: u32,
    /// Margin between the card and what surrounds it (`--r-ctl`).
    pub margin: u32,
    /// The fill of the card in each colour scheme (`--card`).
    pub fill: CardFill,
}

/// The fill of a card in the light and in the dark colour scheme.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CardFill {
    /// The fill in the light scheme.
    pub light: ColorSpec,
    /// The fill in the dark scheme.
    pub dark: ColorSpec,
}

/// The transient message at the foot of a window (`.toast`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ToastValues {
    /// Radius of the round form, in logical pixels.
    pub pill_radius: u32,
    /// Gap between the text and the action.
    pub gap: u32,
    /// Padding above and below.
    pub padding_block: u32,
    /// Padding before the text.
    pub padding_start: u32,
    /// Padding after the action.
    pub padding_end: u32,
    /// Distance from the bottom edge of the window to the toast, which is centred at the bottom.
    pub edge_gap: u32,
    /// The widest the toast grows, in percent of its window; its text wraps past it.
    pub max_width_percent: u32,
    /// How far the shadow of the toast falls below it (`box-shadow: 0 10px 30px #0006`).
    pub shadow_offset_y: u32,
    /// Blur of that shadow.
    pub shadow_blur: u32,
    /// Opacity of that shadow, in percent.
    pub shadow_alpha_percent: u8,
    /// Colour of that shadow, without its alpha (`#000` of `#0006`).
    pub shadow_color: PreviewColor,
    /// The least height of the action of a toast.
    pub action_min_height: u32,
    /// Weight of the label of the action.
    pub action_weight: Weight,
    /// How much of the ink the fill of the action takes (`#fff2`), in percent.
    pub action_fill_alpha_percent: u8,
    /// Padding before and after the label of the action (`.toast button`: `padding: 4px 12px`).
    pub action_padding_inline: u32,
}

/// The colours of a toast that change with the colour scheme: its fill and its ink.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ToastColors {
    /// Fill of a plain toast.
    pub background: ColorSpec,
    /// Fill of a failure toast.
    pub error_background: ColorSpec,
    /// Text and action.
    pub text: ColorSpec,
}

/// A rounded small control: a pill button or a chip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SmallValues {
    /// Corner radius, in logical pixels.
    pub radius: u32,
    /// Padding above and below.
    pub padding_block: u32,
    /// Padding left and right.
    pub padding_inline: u32,
    /// Border width.
    pub border_width: u32,
}

/// The title bar a library draws itself (`.titlebar`, `.caption`), in logical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowBarValues {
    /// The least height of the bar (`.titlebar { min-height }`).
    pub min_height: u32,
    /// Width of the line under the bar (`border-bottom`); 0 draws none.
    pub border_bottom_width: u32,
    /// Width of one caption button (`.caption span`).
    pub caption_width: u32,
    /// Height of one caption button.
    pub caption_height: u32,
}

/// The shape and ink of a shortcut key cap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeycapValues {
    /// Rounded box and its ordinary border.
    pub shape: SmallValues,
    /// Width of the bottom border.
    pub bottom_border_width: u32,
    /// Fill and label system colours.
    pub fill: Color,
    /// The face of a key in the dark scheme, over its ground; `None` keeps the one the library
    /// draws.
    pub dark_face: Option<ColorSpec>,
    /// Label colour.
    pub ink: Color,
    /// Label weight.
    pub weight: Weight,
    /// Size of the label, as a percentage of the body text.
    pub text_percent: u32,
    /// Height of its line, as a percentage of its text size (`font: 500 .85em/1.4`).
    pub line_height_percent: u32,
    /// Space between two caps of a combination: the keys are joined by a space,
    /// one `Spacing::Tight` wide.
    pub gap: u32,
}

/// Space inside a box: above and below its content, and left and right of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Padding {
    /// Above and below.
    pub block: u32,
    /// Left and right.
    pub inline: u32,
}

/// Metrics of a list row. Every design uses the same numbers, so this is not a field of
/// [`DrawnValues`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ListRowValues {
    /// Space inside the row.
    pub padding: Padding,
    /// Height of one line of the note under the title.
    pub note_height: u32,
    /// Height of one radio option when its caption does not wrap.
    pub radio_option_height: u32,
    /// Space between radio options of one control.
    pub radio_option_gap: u32,
}

/// A box the person types in: a text, number or search field (`.window input`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FieldValues {
    /// Space between the frame and the text.
    pub padding: Padding,
    /// Width of the frame.
    pub border_width: u32,
}

/// A menu button drawn as a selector field (`.window select` inside `.sel`), not a pill.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelectorValues {
    /// Corner radius (`--r-ctl`), not the pill radius.
    pub radius: u32,
    /// Padding above and below (`padding: 5px 9px`).
    pub padding_block: u32,
    /// Padding at the start.
    pub padding_inline: u32,
    /// Padding at the end, room for the chevron (`.sel select { padding-right: 28px }`).
    pub arrow_pad: u32,
    /// Frame width.
    pub border_width: u32,
    /// Least height (`.window select { min-height: 32px }`).
    pub min_height: u32,
    /// Fill of the field.
    pub fill: Color,
}

/// A sunken box that sets a block of text off the page: a note that points the way, a report,
/// a line of code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WellValues {
    /// Padding of a note that points the way (`.reach`).
    pub note: Padding,
    /// Padding of a report (`.report`).
    pub report: Padding,
    /// The line of code that connects an agent (`.codeline code`).
    pub code: TagValues,
}

/// A row of a sidebar (`.nav-item`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SidebarItemValues {
    /// The least height of the row, in logical pixels.
    pub min_height: u32,
    /// Space between the edge of the row and its content.
    pub padding: Padding,
    /// Space between the icon and the label.
    pub gap: u32,
    /// Corner radius of the row, in logical pixels.
    pub radius: u32,
}

/// The line that sets the untitled last group of the sidebar apart (`.nav-sep`).
///
/// `gap_above` and `gap_below` are the distance from the line to the sidebar row above it and
/// the row below it. The prototype draws that line as `.nav-sep { margin: 8px 10px 2px }` in
/// the sidebar column, whose `.sidebar { gap: 2px }` stands between the line and those rows, so
/// each distance is the line's margin plus the column's gap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SidebarSeparatorValues {
    /// Thickness of the line, in logical pixels.
    pub thickness: u32,
    /// Space between the row above and the line, in logical pixels.
    pub gap_above: u32,
    /// Space between the line and the row below, in logical pixels.
    pub gap_below: u32,
    /// Space between the line and each end of the sidebar rows, in logical pixels.
    pub inset: u32,
}

/// A pill that states a fact: the text of a [`Look::Tag`](super::super::component::Look::Tag) or of
/// the mark of the card the user is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TagValues {
    /// Corner radius, in logical pixels.
    pub radius: u32,
    /// Padding above and below.
    pub padding_block: u32,
    /// Padding left and right.
    pub padding_inline: u32,
    /// Border width.
    pub border_width: u32,
    /// Size of the text, as a percentage of the body text.
    pub text_percent: u32,
    /// Weight of the text.
    pub text_weight: Weight,
}

/// The pill at the end of a sidebar row that counts or flags something (`.nav-badge`): it ends
/// the row, holds no outline, and is filled with the colour of its level at a share of its
/// strength, its text in that colour at full strength.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NavBadgeValues {
    /// The shape and the text of the pill; `border_width` is 0.
    pub pill: TagValues,
    /// Opacity of the fill of a success, a warning or a failure, in percent.
    pub fill_alpha_percent: u8,
    /// Opacity of the fill of an information, in the accent, in percent.
    pub info_fill_alpha_percent: u8,
    /// The solid fill of a failure, the error red of the system: light, then dark.
    pub failure_fill: [PreviewColor; 2],
}

impl NavBadgeValues {
    /// The colour of a badge of `level`: its text at full strength, its fill at a share.
    pub const fn ink(level: Level) -> Color {
        match level {
            Level::Info => Color::Accent,
            Level::Success => Color::Success,
            Level::Warning => Color::Warning,
            Level::Failure => Color::Danger,
        }
    }

    /// The ink of a warning badge (`--warn`): it reads on its own tint, where the warning colour
    /// of a theme, made for marks, is too faint for small text.
    #[must_use]
    pub const fn warning_ink(dark: bool) -> PreviewColor {
        if dark {
            PreviewColor(0xf3, 0xcf, 0x73)
        } else {
            PreviewColor(0x7a, 0x4f, 0x00)
        }
    }

    /// Width of the outline a badge of `level` takes on a selected row, outside the pill, in
    /// the text colour of the row (`SidebarSelectionValues::text`). The accent may be the red
    /// of the pill.
    pub const fn outline(&self, level: Level) -> Option<u32> {
        match level {
            Level::Failure => Some(1),
            _ => None,
        }
    }

    /// The roles that paint a pill, fill then ink, in place of [`Self::colors`] while the system
    /// runs a contrast theme: the window and window text of the theme. `None` without one.
    pub const fn theme_roles(contrast_theme: bool) -> Option<(Color, Color)> {
        if contrast_theme {
            Some((Color::Card, Color::Text))
        } else {
            None
        }
    }

    /// The tint behind the text of a badge below a failure; a failure is solid
    /// ([`Self::colors`]).
    pub const fn fill(&self, level: Level) -> ColorSpec {
        let share = match level {
            Level::Info => self.info_fill_alpha_percent,
            _ => self.fill_alpha_percent,
        };
        ColorSpec::role(Color::Card).mixed(Self::ink(level), share)
    }
    /// Opaque fill and readable ink in sRGB, independent of the row beneath the pill.
    pub fn colors(&self, level: Level, dark: bool) -> ([u8; 3], [u8; 3]) {
        if level == Level::Failure {
            let PreviewColor(r, g, b) = self.failure_fill[usize::from(dark)];
            let fill = [r, g, b];
            let ratio =
                |ink: [u8; 3]| crate::wcag::contrast_ratio(fill.map(f64::from), ink.map(f64::from));
            let (white, black) = ([0xff; 3], [0x1c, 0x1c, 0x1f]);
            let ink = if ratio(white) >= ratio(black) {
                white
            } else {
                black
            };
            return (fill, ink);
        }
        let fill = self.fill(level).resolve(dark);
        let ground = [fill.red, fill.green, fill.blue];
        let base = if level == Level::Warning {
            let PreviewColor(r, g, b) = Self::warning_ink(dark);
            [r, g, b]
        } else {
            Self::ink(level).srgb(dark)
        };
        let text = Color::Text.srgb(dark);
        for share in 0..=100u16 {
            let ink = std::array::from_fn(|i| {
                ((u16::from(base[i]) * (100 - share) + u16::from(text[i]) * share) / 100) as u8
            });
            if crate::wcag::contrast_ratio(ground.map(f64::from), ink.map(f64::from)) >= 4.5 {
                return (ground, ink);
            }
        }
        (ground, text)
    }
}
