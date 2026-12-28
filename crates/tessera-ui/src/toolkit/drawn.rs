// SPDX-License-Identifier: GPL-3.0-or-later
//! The one logical value of everything Tessera draws itself: previews, diagram, HUD card,
//! cards, toast, failure strip, pill, chip, tray thumbnail and the brand colours. A provider
//! library only converts the unit (E5); it never picks a number. Values that already live in
//! a constant elsewhere are read from it; the rest come from the approved values
//!.

const THUMBNAIL_ASPECT: f64 = 10.0 / 16.0;

use tessera_core::geometry::Rect;

use super::component::{Level, Look};
use super::layout::Weight;
use super::names::{Color, ColorSpec, DrawnText, Tint};
use crate::hud::{HUD_CARD, HudCard};
use crate::preferences::diagram::{self, LineEnds};
use crate::preview::{self, PreviewColor, PreviewPalette, WindowColors};
use crate::provider::Design;

mod container_edges;
mod default;
mod gnome;
mod kde;
mod macos;
mod page_values;
mod palette;
mod scheme;
mod widgets;
mod windows;
mod xfce;
pub use page_values::*;
pub(crate) use palette::*;
pub use palette::{GtkPillColor, GtkPillPaint, IcedButtonPaint, WinTagPaint, WinTagSkin};
pub use scheme::*;
pub use widgets::*;

/// Every drawn value, once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnValues {
    /// Placement of sheets and attached questions relative to their owner.
    pub sheet_anchor: super::layout::Anchor,
    /// Shade painted over the owner of an embedded sheet.
    pub sheet_backdrop: PreviewColor,
    /// Opacity of the shade in percent.
    pub sheet_backdrop_percent: u8,
    /// Surface of a detail card in the dark scheme.
    pub dark_detail_fill: ColorSpec,
    /// The HUD card.
    pub hud: HudCard,
    /// The option diagram.
    pub diagram: DiagramValues,
    /// The layout preview.
    pub preview: PreviewValues,
    /// The look of a layout picture.
    pub picture: PictureValues,
    /// The thumbnail of an area.
    pub thumbnail: ThumbnailValues,
    /// The screen frame and its panel strip.
    pub screen: ScreenValues,
    /// A card.
    pub card: CardValues,
    /// Size rule for a default list row measured as a whole native control.
    pub whole_list_row_size: super::layout::SizeRule,
    /// A row of a sidebar.
    pub sidebar_item: SidebarItemValues,
    /// The line before the untitled last group of a sidebar (`.nav-sep`).
    pub sidebar_separator: SidebarSeparatorValues,
    /// The selected row of a sidebar.
    pub sidebar_selection: SidebarSelectionValues,
    /// The toast.
    pub toast: ToastValues,
    /// A banner across the top of a page, such as a failure (`.banner`): its shape follows the
    /// card.
    pub banner: CardValues,
    /// Side of the status banner's leading glyph.
    pub banner_icon_size: u32,
    /// Space between the status banner's glyph and text.
    pub banner_icon_gap: u32,
    /// Level colour mixed into the card ground of a page notice, in percent.
    pub notice_fill_percent: u8,
    /// Padding around the page of a preferences window, in logical pixels.
    pub page_padding: u32,
    /// Side padding of the page when the navigation is compact, in logical pixels.
    pub page_padding_compact: u32,
    /// Top and bottom padding of the page, in logical pixels.
    pub page_padding_block: u32,
    /// Top padding of the page when the navigation is compact: the pane toggle floats over the
    /// page's top-left corner.
    pub page_compact_top: u32,
    /// Space between the title of a page and its controls.
    pub page_gap: u32,
    /// Space between the title of a titled group of rows and its first row (`.group>h3`).
    pub group_heading_gap: u32,
    /// Padding of the button of a chip, both sides together, in logical pixels.
    pub chip_padding: u32,
    /// Level colour in the notice outline, in percent. Zero uses the neutral line.
    pub notice_outline_percent: u8,
    /// A pill button (`.btn.pill`), and a ratio preset of the layout card (`.chip-btn`).
    pub pill: SmallValues,
    /// A chip that stands alone (`.chip-btn`): a pill. A segment and a monitor of the map are
    /// chips in the tree too, and round by [`Self::control_radius`].
    pub chip: SmallValues,
    /// The title bar of the window, when the library draws it.
    pub window_bar: WindowBarValues,
    /// A key cap of a shortcut (`kbd`).
    pub keycap: KeycapValues,
    /// A box the person types in.
    pub field: FieldValues,
    /// A sunken box of text.
    pub well: WellValues,
    /// The page of the areas and their windows.
    pub areas: AreasValues,
    /// The page of the layouts.
    pub layouts: LayoutsValues,
    /// The page of the rules and the form that edits one.
    pub rules: RulesValues,
    /// The row of a shortcut (`.sc-row`): its own padding, gap and least height, on every
    /// platform.
    pub shortcut_row: LookBox,
    /// The row of a short list that is read and never set: its own padding, on every platform.
    pub read_row: LookBox,
    /// The gap between the tabs of a segmented control, where the platform glues them into one
    /// bordered block (Xfce, GtkBox `.linked`: none); `None` keeps the gap the layout names.
    pub segmented_gap: Option<u32>,
    /// The card of the identity on the About page (`.about`): its own padding, on every
    /// platform; the gap is the one the card declares.
    pub identity: LookBox,
    /// The tray thumbnail: the preview screen area.
    pub tray_thumbnail: Rect,
    /// The tray menu thumbnail.
    pub menu: MenuValues,
    /// The desktop notice.
    pub notice: NoticeValues,
    /// The opacity of a node the tree marks as dimmed.
    pub dimmed_opacity: f64,
    /// The opacity of a control that is disabled (`.window :disabled { opacity: .5 }`).
    pub disabled_opacity: f64,
    /// Rows a drop-down list shows before it scrolls.
    pub drop_down_rows: u32,
    /// The least height a pop-up choice keeps (`.window select { min-height: 32px }`).
    pub choice_row_min_height: u32,
    /// The least height a button keeps (`.btn { min-height: 32px }`).
    pub button_min_height: u32,
    /// Accent alpha (0–255) over the face of an enabled primary button. Zero uses native paint.
    pub primary_button_fill_alpha: u8,
    /// Horizontal inset of a button (`.btn { padding: 5px 13px }`).
    pub button_padding_inline: u32,
    /// Space between a button's words and the arrow after them (`.btn { gap: 7px }`).
    pub button_gap: u32,
    /// Side of the square the arrow after a button's words is drawn in.
    pub button_icon_size: u32,
    /// Font size of a navigation row, in logical pixels.
    pub nav_font_size: u32,
    /// Font size of a group heading, in logical pixels.
    pub group_heading_font_size: u32,
    /// Font size of a button, in logical pixels.
    pub button_font_size: f64,
    /// Line height of a group heading, in logical pixels.
    pub group_heading_line_height: f64,
    /// Vertical inset of a button, in logical pixels.
    pub button_padding_block: u32,
    /// Corner radius of a button, in logical pixels.
    pub button_radius: u32,
    /// Minimum height of a spin control, in logical pixels.
    pub spin_min_height: f64,
    /// Width of a switch, in logical pixels.
    pub switch_width: u32,
    /// Height of a switch, in logical pixels.
    pub switch_height: u32,
    /// Minimum height of a scale, in logical pixels.
    pub scale_min_height: u32,
    /// Weight of the heading of a group of a page (`.group>h3`).
    pub group_heading_weight: Weight,
    /// Weight of the heading of a page (`.page-head h2`).
    pub page_heading_weight: Weight,
    /// Weight of the caption over a group of rows of a sidebar (`.nav-caption`).
    pub sidebar_caption_weight: Weight,
    /// Size of the caption of the navigation (`.nav-caption` and the label of the compact
    /// selector), as a percentage of the body text.
    pub sidebar_caption_percent: u32,
    /// The key cap of the navigation: the hint that focuses the search box (`.sidebar kbd`).
    pub sidebar_keycap: KeycapValues,
    /// The pill at the end of a sidebar row ([`Look::NavBadge`], `.nav-badge`).
    pub nav_badge: NavBadgeValues,
    /// Corner radius of a control, in logical pixels (`--r-ctl`): a field, a well and the
    /// verdict of the rules test.
    pub control_radius: u32,
    /// Corner radius of the face of an unchecked check box, in logical pixels. Sampled from the
    /// prototype capture, which draws the browser's own check box.
    pub checkbox_radius: u32,
    /// The dark scheme.
    pub dark: SchemeValues,
    /// The light scheme.
    pub light: SchemeValues,
}

const CARD: CardValues = CardValues {
    radius: 12,        // --r-list
    padding_block: 13, // --row-pad
    padding_inline: 16,
    border_width: 1, // --line
    margin: 8,       // --r-ctl
    // --card of the Windows block, the one the scheme pages follow.
    fill: CardFill {
        light: ColorSpec::role(Color::Card),
        dark: ColorSpec::role(Color::Card),
    },
};

/// Corner radius of a control (`--r-ctl`).
const CONTROL_RADIUS: u32 = 8;

impl DrawnValues {
    /// The values with `accent`, the accent colour of the system theme, in every preview and
    /// diagram that would otherwise paint the brand teal.
    #[must_use]
    pub fn with_accent(mut self, accent: PreviewColor) -> Self {
        self.light.preview = self
            .light
            .preview
            .on_canvas(accent, self.picture.canvas_ink);
        self.dark.preview = self.dark.preview.on_canvas(accent, self.picture.canvas_ink);
        self
    }

    /// The raw accent in force in every preview and diagram, resolved on each canvas.
    /// Leaves the supplied values unchanged while no accent is known.
    #[must_use]
    pub fn with_accent_in_force(mut self) -> Self {
        let raw =
            |dark| crate::accent::raw_accent_in_force(dark).map(|[r, g, b]| PreviewColor(r, g, b));
        if let (Some(light), Some(dark)) = (raw(false), raw(true)) {
            self.light.preview = self.light.preview.on_canvas(light, self.picture.canvas_ink);
            self.dark.preview = self.dark.preview.on_canvas(dark, self.picture.canvas_ink);
        }
        self
    }

    /// Resolve pictures again when a page replaces or drops its supplied drawing values.
    #[must_use]
    pub fn for_pictures(supplied: Option<&Self>) -> Self {
        supplied
            .copied()
            .unwrap_or(Self::DEFAULT)
            .with_accent_in_force()
    }

    /// The values a notice that opens now is drawn with, on a system that looks like
    /// `appearance`: the provider says whether more contrast is asked for, never what changes.
    #[must_use]
    pub fn for_notice(mut self, appearance: &dyn super::appearance::EnvironmentAppearance) -> Self {
        let high_contrast = appearance.prefers_high_contrast();
        if high_contrast {
            self.hud = self.hud.with_more_contrast();
        }
        self = self.with_accent_in_force();
        if !high_contrast {
            for (dark, palette) in [
                (false, &mut self.light.preview),
                (true, &mut self.dark.preview),
            ] {
                if let Some(raw) = crate::accent::raw_accent_in_force(dark) {
                    let fill = crate::accent::layout_card_fill(raw);
                    let ink = crate::accent::on_accent(fill);
                    palette.accent.fill = PreviewColor(fill[0], fill[1], fill[2]);
                    palette.accent.dots = PreviewColor(ink[0], ink[1], ink[2]);
                }
            }
        }
        self
    }

    /// The role of the outline of a badge on the selected row: the text of that row. An
    /// emphasized selection (the accent of the focused window) takes the text over it.
    pub const fn badge_outline_ink(&self, emphasized: bool) -> Color {
        if emphasized {
            Color::OnSelection
        } else {
            self.sidebar_selection.text
        }
    }

    /// Selector field of a menu button. A library paints this, not a pill.
    pub const SELECTOR: SelectorValues = SelectorValues {
        radius: CONTROL_RADIUS,
        padding_block: 5,
        padding_inline: 9,
        arrow_pad: 28,
        border_width: 1,
        min_height: 32,
        fill: Color::Field,
    };
    /// Shared list-row metrics.
    pub const fn list_row() -> ListRowValues {
        use super::design_values::DesignValues;
        ListRowValues {
            padding: Padding {
                block: DesignValues::LIST_ROW_PAD_BLOCK,
                inline: DesignValues::LIST_ROW_PAD_INLINE,
            },
            note_height: DesignValues::LIST_ROW_NOTE_HEIGHT,
            radio_option_height: DesignValues::LIST_ROW_RADIO_OPTION_HEIGHT,
            radio_option_gap: DesignValues::LIST_ROW_RADIO_OPTION_GAP,
        }
    }

    /// The fill of a list row that is picked: the text colour at `layouts.selected_fill_percent`.
    pub fn selected_fill(&self) -> Tint {
        Tint {
            color: Color::Text,
            percent: u8::try_from(self.layouts.selected_fill_percent).unwrap_or(u8::MAX),
        }
    }

    /// The size, weight and colour of the named text style.
    pub const fn text(&self, style: DrawnText) -> DrawnTextValues {
        match style {
            DrawnText::HudTitle => DrawnTextValues {
                size: self.hud.title_font_size,
                weight: self.hud.title_font_weight,
                color: self.hud.text,
            },
            DrawnText::HudDetail => DrawnTextValues {
                size: self.hud.detail_font_size,
                weight: self.hud.detail_font_weight,
                color: self.hud.detail,
            },
        }
    }

    /// The box a node drawn in `look` takes, or `None` for a look that changes no layout.
    pub const fn look_box(&self, look: Look) -> Option<LookBox> {
        let rules = &self.rules;
        let layouts = &self.layouts;
        match look {
            Look::Tester => Some(LookBox {
                padding_inline: rules.tester_padding,
                padding_block: rules.tester_padding,
                gap: Some(rules.tester_gap),
                min_height: None,
            }),
            Look::TesterTitle => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: None,
                min_height: Some(rules.tester_title_height),
            }),
            Look::Verdict => Some(LookBox {
                padding_inline: rules.verdict_padding_inline,
                padding_block: rules.verdict_padding_block,
                gap: Some(rules.verdict_gap),
                min_height: None,
            }),
            Look::VerdictLines => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: Some(rules.verdict_line_gap),
                min_height: None,
            }),
            Look::VerdictLine => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: None,
                min_height: Some(rules.verdict_line_height),
            }),
            Look::RuleRow => Some(LookBox {
                padding_inline: rules.row_padding_inline,
                padding_block: rules.row_padding_block,
                gap: Some(rules.row_gap),
                min_height: Some(rules.row_min_height),
            }),
            Look::Reach => Some(LookBox {
                padding_inline: rules.reach_padding_inline,
                padding_block: rules.reach_padding_block,
                gap: None,
                min_height: None,
            }),
            Look::ReachItem => Some(LookBox {
                padding_inline: rules.reach_list_indent,
                padding_block: 0,
                gap: None,
                min_height: None,
            }),
            Look::CycleRow => Some(LookBox {
                padding_inline: layouts.row_padding_inline,
                padding_block: layouts.row_padding_block,
                gap: Some(layouts.row_gap),
                min_height: None,
            }),
            Look::AddRow => Some(LookBox {
                padding_inline: layouts.add_padding_inline,
                padding_block: layouts.add_padding_block,
                gap: Some(layouts.add_gap),
                min_height: None,
            }),
            Look::MatrixRow => Some(LookBox {
                padding_inline: layouts.matrix_row_padding_inline,
                padding_block: layouts.matrix_row_padding_block,
                gap: Some(layouts.matrix_column_gap),
                min_height: None,
            }),
            Look::MatrixHead => Some(LookBox {
                padding_inline: layouts.matrix_row_padding_inline,
                padding_block: layouts.matrix_head_padding_block,
                gap: Some(layouts.matrix_column_gap),
                min_height: None,
            }),
            Look::CatalogCard => Some(LookBox {
                padding_inline: layouts.catalog_padding,
                padding_block: layouts.catalog_padding,
                gap: Some(layouts.catalog_name_gap),
                min_height: None,
            }),
            Look::Catalog => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: Some(layouts.catalog_gap),
                min_height: None,
            }),
            Look::Detail => Some(LookBox {
                padding_inline: layouts.detail_padding,
                padding_block: layouts.detail_padding,
                gap: Some(layouts.detail_gap),
                min_height: None,
            }),
            Look::Knobs => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: Some(layouts.knobs_gap),
                min_height: None,
            }),
            Look::Knob => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                gap: Some(layouts.knob_gap),
                min_height: Some(layouts.knob_min_height),
            }),
            // `.detail .actions`: the buttons of the card; the line above them is its top.
            Look::Actions => Some(LookBox {
                padding_inline: 0,
                padding_block: 0,
                // `.actions` wraps at `gap: 4px 6px`; its row gap is the one the two
                // divider offsets of the card measure.
                gap: Some(layouts.actions_gap_block),
                min_height: None,
            }),
            Look::WindowRow => Some(LookBox {
                padding_inline: self.areas.row_padding_inline,
                padding_block: self.areas.row_padding_block,
                gap: Some(self.areas.row_gap),
                min_height: Some(self.areas.row_min_height),
            }),
            // The end padding (`bar_padding_end`) is the one of the button the bar ends in.
            Look::SelectionBar => Some(LookBox {
                padding_inline: self.areas.bar_padding_start,
                padding_block: self.areas.bar_padding_block,
                gap: Some(self.areas.bar_gap),
                min_height: None,
            }),
            Look::EmptyList => Some(LookBox {
                padding_inline: self.areas.empty_padding_inline,
                padding_block: self.areas.empty_padding_block,
                gap: None,
                min_height: None,
            }),
            Look::StatusBanner => Some(LookBox {
                padding_inline: self.banner.padding_inline,
                padding_block: self.banner.padding_block,
                // `.banner { gap: 12px }`: between the glyph, the text and the button.
                gap: Some(self.banner_icon_gap),
                min_height: None,
            }),
            // `.row { padding: var(--row-pad) }`: the padding a card of the page gives its rows.
            Look::FormRow => Some(LookBox {
                padding_inline: self.card.padding_inline,
                padding_block: self.card.padding_block,
                gap: None,
                min_height: None,
            }),
            Look::ShortcutRow => Some(self.shortcut_row),
            Look::ReadRow => Some(self.read_row),
            // `.pad { padding: 14px 16px }` above, but inline it pads as the rows under it
            // (`--row-pad`) so their text starts on one edge.
            Look::Pad => Some(LookBox {
                padding_inline: Self::list_row().padding.inline,
                padding_block: 14,
                gap: None,
                min_height: None,
            }),
            Look::Levels | Look::Segmented => match self.segmented_gap {
                Some(gap) => Some(LookBox {
                    padding_inline: 0,
                    padding_block: 0,
                    gap: Some(gap),
                    min_height: None,
                }),
                None => None,
            },
            Look::Identity => Some(self.identity),
            Look::CardEdge => Some(LookBox {
                padding_inline: self.card.margin,
                padding_block: 0,
                gap: None,
                min_height: None,
            }),
            _ => None,
        }
    }

    /// The room a node drawn in `look` keeps inside its own box above its content: the line
    /// that sets it apart from what is above, and the space under that line. The box measures
    /// it itself, so the space before the node holds none of it.
    pub const fn look_top(&self, look: Look) -> u32 {
        match look {
            Look::Knobs => self.card.border_width + self.layouts.knobs_padding_top,
            Look::Actions => self.card.border_width + self.layouts.actions_padding_top,
            _ => 0,
        }
    }

    /// The drawn values of `design`: the block for that system.
    pub const fn for_design(design: Design) -> Self {
        match design {
            Design::MacOs => Self::MACOS,
            Design::Gnome => Self::GNOME,
            Design::Windows => Self::WINDOWS,
            Design::Kde => Self::KDE,
            Design::Xfce => Self::XFCE,
        }
    }
}

/// The leading symbol of a row, drawn over its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconTileValues {
    /// Side in logical pixels.
    pub side: u32,
    /// Control corner radius.
    pub radius: u32,
    /// Accent on the card.
    pub fill: ColorSpec,
    /// Accent text on a tinted ground.
    pub ink: ColorSpec,
    /// Outline for increased contrast.
    pub edge: u32,
}

impl DrawnValues {
    /// Geometry and colours of a leading icon tile.
    pub const fn icon_tile(&self) -> IconTileValues {
        IconTileValues {
            side: super::design_values::DesignValues::ICON_TILE_SIDE,
            radius: self.control_radius,
            fill: ColorSpec::role(Color::Accent).mixed(Color::Card, 90),
            ink: self.light.accent_soft_ink,
            edge: self.card.border_width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_tile_uses_the_control_radius_and_accent_on_card() {
        use crate::toolkit::{design_values::DesignValues, names::Spacing};
        assert_eq!(DesignValues::spacing(Spacing::IconTileGap), 12);
        for design in [
            Design::MacOs,
            Design::Gnome,
            Design::Windows,
            Design::Kde,
            Design::Xfce,
        ] {
            let drawn = DrawnValues::for_design(design);
            let tile = drawn.icon_tile();
            assert_eq!(tile.side, 32);
            assert_eq!(tile.radius, drawn.control_radius);
            assert_eq!(
                tile.fill,
                ColorSpec::role(Color::Accent).mixed(Color::Card, 90)
            );
            assert_eq!(tile.ink, drawn.light.accent_soft_ink);
            assert_eq!(tile.ink, drawn.dark.accent_soft_ink);
            assert!(tile.edge > 0);
        }
    }

    #[test]
    fn the_bar_of_the_selection_takes_the_box_its_values_name() {
        let drawn = DrawnValues::for_design(Design::MacOs);
        let bar = drawn.look_box(Look::SelectionBar).expect("a box");
        assert_eq!(bar.padding_inline, drawn.areas.bar_padding_start);
        assert_eq!(bar.padding_block, drawn.areas.bar_padding_block);
        assert_eq!(bar.gap, Some(drawn.areas.bar_gap));
    }

    #[test]
    fn the_sidebar_separator_keeps_the_prototype_gap() {
        let macos = DrawnValues::for_design(Design::MacOs).sidebar_separator;
        assert_eq!(macos.thickness, 1);
        assert_eq!(macos.gap_above, 10);
        assert_eq!(macos.gap_below, 4);
        let xfce = DrawnValues::for_design(Design::Xfce).sidebar_separator;
        assert_eq!(xfce.thickness, 1);
        assert_eq!(xfce.gap_above, 8);
        assert_eq!(xfce.gap_below, 2);
    }
}

#[test]
fn level_contrast() {
    for &design in Design::ALL {
        for dark in [false, true] {
            let (track, chosen, _) = DrawnValues::for_design(design).levels();
            assert!(
                crate::wcag::contrast_ratio(
                    track.srgb(dark).map(f64::from),
                    chosen.srgb(dark).map(f64::from)
                ) >= 3.
            );
        }
    }
}

impl DrawnValues {
    /// Track, selected fill and selected text of permission levels.
    pub const fn levels(&self) -> (Color, Color, Color) {
        (Color::Card, Color::Accent, Color::OnAccent)
    }
}

#[test]
fn nav_badge_contrast() {
    for &design in Design::ALL {
        let badge = DrawnValues::for_design(design).nav_badge;
        for dark in [false, true] {
            for level in [Level::Info, Level::Success, Level::Warning, Level::Failure] {
                for background in [Color::Card, Color::Selection] {
                    let fill = badge.fill(level);
                    assert_eq!(fill.alpha, 100, "{background:?}");
                    let (ground, ink) = badge.colors(level, dark);
                    assert!(
                        crate::wcag::contrast_ratio(ground.map(f64::from), ink.map(f64::from))
                            >= 4.5
                    );
                }
            }
        }
    }
}
