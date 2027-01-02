// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the Areas, Layouts and Rules pages.

use super::*;

/// The page of the areas and their windows: the card of an area, the row of a window, the block
/// of an empty list and the bar of the selection (`.area-card`, `.win-row`, `.app-ic`,
/// `.list-head input`, `.empty`, `.bulk`, `.lv`), in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreasValues {
    /// Padding inside a card of the board, on its four sides.
    pub card_padding: u32,
    /// Space between the parts of a card.
    pub card_gap: u32,
    /// Outline width of the selected area card.
    pub selected_border_width: u32,
    /// Corner radius of the picture of a card.
    pub thumbnail_radius: u32,
    /// Height over width of the picture of a card.
    pub thumbnail_aspect: f64,
    /// Height over width of the picture of a card whose monitor is taller than wide.
    pub tall_aspect: f64,
    /// The tallest the picture of a card whose monitor is taller than wide grows.
    pub tall_max_height: u32,
    /// The least height of the row of a window.
    pub row_min_height: u32,
    /// Padding above and below the content of a row of a window.
    pub row_padding_block: u32,
    /// Padding left and right of the content of a row of a window.
    pub row_padding_inline: u32,
    /// Space between the parts of a row of a window.
    pub row_gap: u32,
    /// Corner radius of the square that holds the icon of an application (side: `Measure::AppTileSize`).
    pub tile_radius: u32,
    /// Width of the filter over the list of windows.
    pub filter_width: u32,
    /// Padding above and below the block of an empty list.
    pub empty_padding_block: u32,
    /// Padding left and right of the block of an empty list.
    pub empty_padding_inline: u32,
    /// Space between the parts of the bar of the selection.
    pub bar_gap: u32,
    /// Padding above and below the content of the bar of the selection.
    pub bar_padding_block: u32,
    /// Padding before the content of the bar of the selection.
    pub bar_padding_start: u32,
    /// Padding after the content of the bar of the selection.
    pub bar_padding_end: u32,
    /// Width of the accent outline of the bar of the selection (`0 0 0 1px var(--accent)`).
    pub bar_outline_width: u32,
    /// How far the shadow of the bar falls below it (`0 10px 28px #0004`).
    pub bar_shadow_offset_y: u32,
    /// Blur of that shadow.
    pub bar_shadow_blur: u32,
    /// Opacity of that shadow, in percent.
    pub bar_shadow_alpha_percent: u8,
    /// Colour of that shadow, without its alpha (`#000` of `#0004`).
    pub bar_shadow_color: PreviewColor,
    /// The pill of the state of a window.
    pub tag: TagValues,
    /// The pill of the card the user is on.
    pub here: TagValues,
    /// Weight of the name of a monitor on the map (`.mon-node strong`).
    pub monitor_name_weight: Weight,
    /// Weight of the name of the monitor in the line under the map (`.mon-scope-head strong`).
    pub monitor_scope_weight: Weight,
}

/// The weights of the words that belong to a control and to no node of a tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlWeights {
    /// The words of a button (`.btn`).
    pub button: Weight,
    /// The words of the chosen segment of a filter (`.segc button[aria-pressed=true]`).
    pub selected_segment: Weight,
    /// The title of a row in a card (`.copy>strong`).
    pub row_title: Weight,
    /// The title of a row that stands in the columns of a form (`.list.form>.row`).
    pub form_row_title: Weight,
    /// The title of a form row over its options (`.list.form>.row.stack`).
    pub stacked_row_title: Weight,
    /// The title of a fold (`.fold>summary`).
    pub fold_title: Weight,
}

impl DrawnValues {
    /// The weight of a heading at `level` drawn in `look`: the weight it asks for, else the one of
    /// the rule form, of the title of a page (level 1) or of a group.
    #[must_use]
    pub fn heading_weight(&self, look: Look, level: u8, asked: Weight) -> Weight {
        match asked {
            Weight::Regular if look == Look::FormHeading => self.rules.form_heading_weight,
            Weight::Regular if level == 1 => self.page_heading_weight,
            Weight::Regular => self.group_heading_weight,
            asked => asked,
        }
    }
}

/// The box a drawn [`Look`] lays its children out in, in logical pixels: what replaces the
/// padding, gap and least height its layout names for a node of that look.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LookBox {
    pub padding_inline: u32,
    pub padding_block: u32,
    /// Between children; `None` keeps the gap the layout names.
    pub gap: Option<u32>,
    /// The least height; `None` keeps the one the layout names.
    pub min_height: Option<u32>,
}

/// The page of the layouts: the cycle and its rows, the card of the layout shown, the table
/// "Where to use" and the catalog of the sheet that adds a layout (`.cycle-box`, `.cycle-row`,
/// `.add-row`, `.detail`, `.knobs`, `.stepper`, `.matrix`, `.catalog`), in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutsValues {
    /// Padding above and below the content of a row of the cycle.
    pub row_padding_block: u32,
    /// Padding left and right of the content of a row of the cycle.
    pub row_padding_inline: u32,
    /// Space between the parts of a row of the cycle.
    pub row_gap: u32,
    /// Width of the picture of a row of the cycle.
    pub row_thumbnail_width: u32,
    /// How much of the text colour fills the row of the layout shown, in percent.
    pub selected_fill_percent: u32,
    /// The least height of the box of the cycle.
    pub cycle_min_height: u32,
    /// Padding above and below the row that adds a layout.
    pub add_padding_block: u32,
    /// Padding left and right of the row that adds a layout.
    pub add_padding_inline: u32,
    /// Space between the plus and the words of the row that adds a layout.
    pub add_gap: u32,
    /// Weight of the text of the row that adds a layout.
    pub add_text_weight: Weight,
    /// Space between the cycle and the card of the layout shown.
    pub column_gap: u32,
    /// Padding inside the card of the layout shown, on its four sides.
    pub detail_padding: u32,
    /// Space between the parts of the card of the layout shown.
    pub detail_gap: u32,
    /// Space between the name, the description and the button of the head of the card.
    pub head_gap: u32,
    /// Space between the parts of the main pane.
    pub knobs_gap: u32,
    /// Space between the line that sets the main pane apart and its first part.
    pub knobs_padding_top: u32,
    /// Space between the label and the value of one control of the main pane (`.knob` `gap`).
    pub knob_gap: u32,
    /// The least height of a control of the main pane.
    pub knob_min_height: u32,
    /// Space between the line above the buttons of the card and the buttons.
    pub actions_padding_top: u32,
    /// Space between two lines of the buttons of the card.
    pub actions_gap_block: u32,
    /// Space between two buttons of the card.
    pub actions_gap_inline: u32,
    /// Padding left and right of a button of the card.
    pub action_padding_inline: u32,
    /// Side of the square buttons of a stepper.
    pub stepper_button: u32,
    /// The least width of the value of a stepper.
    pub stepper_value_min_width: u32,
    /// Padding above and below a row of the table "Where to use".
    pub matrix_row_padding_block: u32,
    /// Padding left and right of a row of the table "Where to use".
    pub matrix_row_padding_inline: u32,
    /// Padding above and below the head of the table.
    pub matrix_head_padding_block: u32,
    /// Space between the columns of the table.
    pub matrix_column_gap: u32,
    /// The least width of the column that names the area.
    pub matrix_name_min_width: u32,
    /// How many times wider than the area column the column of a monitor is, out of a tenth.
    pub matrix_monitor_weight_tenths: u32,
    /// Space between the picture of a cell and its choice.
    pub cell_gap: u32,
    /// Width of the picture of a cell.
    pub cell_thumbnail_width: u32,
    /// The least width of the name of a monitor that leads a cell in the compact form.
    pub cell_label_min_width: u32,
    /// The least width of a card of the catalog of the sheet that adds a layout.
    pub catalog_card_min_width: u32,
    /// Space between the cards of the catalog.
    pub catalog_gap: u32,
    /// Padding inside a card of the catalog.
    pub catalog_padding: u32,
    /// Space between the picture of a card of the catalog and its name.
    pub catalog_name_gap: u32,
}

/// The page of the rules and the form that edits one: the test card and its verdict, the row
/// of a rule, the pills that name what a rule does, and the form's spaces (`.tester`,
/// `.verdict`, `.rule-row`, `.fx`, `.reach`, `.editor`, `.actions`), in logical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RulesValues {
    /// Padding inside the card of the test, on its four sides.
    pub tester_padding: u32,
    /// Space between the parts of the card of the test.
    pub tester_gap: u32,
    /// The height of the title line of the card of the test (`.tester label`: 14px at 1.5).
    pub tester_title_height: u32,
    /// Weight of the title line of the card of the test.
    pub tester_title_weight: Weight,
    /// Opacity, in percent, of the verdict's positive fill.
    pub verdict_fill_alpha_percent: u8,
    /// Weight of the verdict labels.
    pub verdict_label_weight: Weight,
    /// Padding above and below the content of the verdict.
    pub verdict_padding_block: u32,
    /// Padding left and right of the content of the verdict.
    pub verdict_padding_inline: u32,
    /// Space between the glyph of the verdict and its lines.
    pub verdict_gap: u32,
    /// Space between the lines of the verdict.
    pub verdict_line_gap: u32,
    /// The height of a line of the verdict: the window's text at `1.45` (`.window`, `font: var(--fs)/1.45`,
    /// prototype.css:584; KDE `--fs: 13.5px`, prototype.css:520), rounded to a whole pixel.
    pub verdict_line_height: u32,
    /// The least height of the row of a rule.
    pub row_min_height: u32,
    /// Padding above and below the content of a row of a rule.
    pub row_padding_block: u32,
    /// Padding left and right of the content of a row of a rule.
    pub row_padding_inline: u32,
    /// Space between the parts of a row of a rule.
    pub row_gap: u32,
    /// Space between two lines of what a rule says, when it wraps.
    pub copy_gap_line: u32,
    /// Space between two parts of what a rule says on one line.
    pub copy_gap_part: u32,
    /// Space between the application and the words of its condition (`.when`: the one space
    /// of `<strong>app</strong> <small>…</small>`).
    pub when_gap: u32,
    /// Width of the place number of a rule.
    pub order_width: u32,
    /// The expression of a rule written by hand.
    pub code: TagValues,
    /// The pill that names what a rule does.
    pub effect: TagValues,
    /// Space between the parts of that pill.
    pub effect_gap: u32,
    /// Padding above and below the box of the windows a rule reaches.
    pub reach_padding_block: u32,
    /// Padding left and right of that box.
    pub reach_padding_inline: u32,
    /// Size of its text, as a percentage of the body text.
    pub reach_text_percent: u32,
    /// Indent of the list of windows in that box.
    pub reach_list_indent: u32,
    /// The bullet before each window of that list.
    pub reach_list_marker: char,
    /// Space between the count of that box and its list.
    pub reach_list_gap: u32,
    /// Space between the groups of the form.
    pub form_gap: u32,
    /// Space between a label and its field.
    pub form_field_gap: u32,
    /// Size of the heading of a group of the form, as a percentage of the body text.
    pub form_heading_percent: u32,
    /// Weight of that heading.
    pub form_heading_weight: Weight,
    /// Space between that heading and its group.
    pub form_heading_gap: u32,
    /// Space between the parts of a line of the form (a switch and its choice).
    pub form_line_gap: u32,
    /// Space between the entry of the application and the choice beside it.
    pub form_app_line_gap: u32,
    /// Space between the buttons of the form and the reason before them.
    pub form_actions_gap: u32,
}

/// The areas values every design starts from.
pub(super) const DEFAULT_AREAS: AreasValues = AreasValues {
    card_padding: 10,
    card_gap: 8,
    selected_border_width: 2,
    thumbnail_radius: 6,
    thumbnail_aspect: THUMBNAIL_ASPECT,
    tall_aspect: 14.0 / 10.0,
    tall_max_height: 150,
    row_min_height: 54,
    row_padding_block: 9,
    row_padding_inline: 14,
    row_gap: 12,
    tile_radius: 8,
    filter_width: 220,
    empty_padding_block: 28,
    empty_padding_inline: 20,
    bar_gap: 10,
    bar_padding_block: 10,
    bar_padding_start: 16,
    bar_padding_end: 12,
    bar_outline_width: 1,
    bar_shadow_offset_y: 10,
    bar_shadow_blur: 28,
    // `#0004`: 0x44 of 0xff.
    bar_shadow_alpha_percent: 27,
    bar_shadow_color: PreviewColor(0, 0, 0),
    tag: TagValues {
        radius: 20,
        padding_block: 1,
        padding_inline: 8,
        border_width: 1,
        text_percent: 78,
        text_weight: Weight::Medium,
    },
    here: TagValues {
        radius: 20,
        padding_block: 0,
        padding_inline: 7,
        border_width: 1,
        text_percent: 75,
        text_weight: Weight::Semibold,
    },
    monitor_name_weight: Weight::Semibold,
    monitor_scope_weight: Weight::Bold,
};

/// The layouts values every design starts from.
pub(super) const DEFAULT_LAYOUTS: LayoutsValues = LayoutsValues {
    // `.cycle-row` padding 8 plus the `.cycle-pick` padding 2 around the picture.
    row_padding_block: 10,
    row_padding_inline: 10,
    row_gap: 10,
    row_thumbnail_width: 64,
    selected_fill_percent: 8,
    cycle_min_height: 190,
    add_padding_block: 11,
    add_padding_inline: 14,
    add_gap: 8,
    add_text_weight: Weight::Semibold,
    column_gap: 14,
    detail_padding: 14,
    detail_gap: 12,
    head_gap: 4,
    knobs_gap: 10,
    knobs_padding_top: 12,
    knob_gap: 10,
    knob_min_height: 32,
    actions_padding_top: 12,
    actions_gap_block: 4,
    actions_gap_inline: 6,
    action_padding_inline: 6,
    stepper_button: 30,
    stepper_value_min_width: 34,
    matrix_row_padding_block: 9,
    matrix_row_padding_inline: 14,
    matrix_head_padding_block: 7,
    matrix_column_gap: 10,
    matrix_name_min_width: 110,
    matrix_monitor_weight_tenths: 13,
    cell_gap: 8,
    cell_thumbnail_width: 38,
    cell_label_min_width: 64,
    catalog_card_min_width: 130,
    catalog_gap: 10,
    catalog_padding: 10,
    catalog_name_gap: 8,
};

/// The rules values every design starts from.
pub(super) const DEFAULT_RULES: RulesValues = RulesValues {
    tester_padding: 14,
    tester_gap: 10,
    tester_title_height: 21,
    tester_title_weight: Weight::Semibold,
    verdict_fill_alpha_percent: 30,
    verdict_label_weight: Weight::Semibold,
    verdict_padding_block: 10,
    verdict_padding_inline: 12,
    verdict_gap: 10,
    verdict_line_gap: 3,
    verdict_line_height: 20,
    row_min_height: crate::toolkit::design_values::DesignValues::RULE_ROW_MIN_HEIGHT,
    row_padding_block: 10,
    row_padding_inline: 14,
    row_gap: 12,
    copy_gap_line: 6,
    copy_gap_part: 10,
    when_gap: 3,
    order_width: 18,
    code: TagValues {
        radius: 4,
        padding_block: 1,
        padding_inline: 5,
        border_width: 0,
        text_percent: 90,
        text_weight: Weight::Regular,
    },
    effect: TagValues {
        radius: 20,
        padding_block: 2,
        padding_inline: 9,
        border_width: 0,
        text_percent: 88,
        text_weight: Weight::Medium,
    },
    effect_gap: 5,
    reach_padding_block: 10,
    reach_padding_inline: 12,
    reach_text_percent: 93,
    reach_list_indent: 18,
    reach_list_marker: '•',
    reach_list_gap: 4,
    form_gap: 16,
    form_field_gap: 6,
    form_heading_percent: 80,
    form_heading_weight: Weight::Heading,
    form_heading_gap: 8,
    form_line_gap: 10,
    form_app_line_gap: 8,
    form_actions_gap: 8,
};
