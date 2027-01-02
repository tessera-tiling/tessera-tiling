// SPDX-License-Identifier: GPL-3.0-or-later
//! Xfce CSS from the neutral drawn values and GTK theme tokens.

use tessera_ui::Design;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{ControlSize, Measure, Text};
use tessera_ui_tables::gtk::chrome::*;
use tessera_ui_tables::gtk::{
    CARD_TITLE_CLASS, DARK_CLASS, GnomeHig, SECONDARY_CLASS, SMALL_MUTED_LIGHT, XfceGreybird,
    xfce::*,
};

use super::super::{SYSTEM_ACCENT_CLASS, WINDOW_CLASS, XFCE_CLASS, XFCE_TOOLBAR_CLASS};
use super::alpha_css;

/// The measures of the XFCE design over the rules above: a window that carries
/// [`XFCE_CLASS`] takes the Greybird radius and row heights, and wins by its extra class.
pub fn xfce_rules() -> String {
    let table = XfceGreybird;
    let window = format!("window.{WINDOW_CLASS}.{XFCE_CLASS}");
    // Every colour is a named colour of the GTK theme (Greybird names them `@theme_*` and
    // `@borders`) or a shade of one: a theme switch repaints the window with no rebuild.
    let bg = "@theme_bg_color";
    let fg = "@theme_fg_color";
    let dim = format!("alpha({fg}, {})", DesignValues::XFCE_SECONDARY_INK);
    let line = "@borders";
    let field = "@theme_base_color";
    let accent = "@theme_selected_bg_color";
    let tint = format!("alpha({accent}, {})", DesignValues::XFCE_SELECTED_TINT);
    let raise = format!("shade({bg}, {})", DesignValues::XFCE_RAISED_SHADE);
    let sink = format!("shade({bg}, {})", DesignValues::XFCE_SUNKEN_SHADE);
    let sidebar = format!("shade({bg}, {})", DesignValues::XFCE_SIDEBAR_SHADE);
    let shade_at = |(shade, alpha)| format!("alpha(shade({bg}, {shade}), {alpha})");
    let hi = shade_at(DesignValues::XFCE_INSET_HIGHLIGHT);
    let shade = shade_at(DesignValues::XFCE_SHADOW);
    let gradient = |ink, (top, bottom)| {
        format!("linear-gradient(to bottom, shade({ink}, {top}), shade({ink}, {bottom}))")
    };
    let button = gradient(bg, DesignValues::XFCE_BUTTON_GRADIENT);
    let hover = gradient(bg, DesignValues::XFCE_HOVER_GRADIENT);
    let pressed = gradient(bg, DesignValues::XFCE_PRESSED_GRADIENT);
    let primary = gradient(accent, DesignValues::XFCE_PRIMARY_GRADIENT);
    let primary_hover = gradient(accent, DesignValues::XFCE_PRIMARY_HOVER_GRADIENT);
    let nav_row = format!("{}px", table.metric(Measure::NavRowHeight));
    // GTK adds the hairline of the XFCE row to its content height: the row itself keeps the
    // height the table declares.
    let hairline = format!("{}px", table.metric(Measure::Hairline));
    let nav_row_inner = format!(
        "{}px",
        table
            .metric(Measure::NavRowHeight)
            .saturating_sub(table.metric(Measure::Hairline))
    );
    // The compact rule line shrinks the block margin of the row pad: the offset follows the
    // two margins, it is not a number of its own.
    let row_pad_shrink = format!("-{}px", XFCE_ROW_PAD_BLOCK - XFCE_COMPACT_ROW_PAD_BLOCK);
    let drawn = DrawnValues::for_design(Design::Xfce);
    let radius = format!("{}px", drawn.control_radius);
    let chip_radius = drawn.chip.radius;
    let card_radius = drawn.card.radius;
    let PreviewColor(r, g, b) = drawn.sheet_backdrop;
    let opacity = alpha_css(drawn.sheet_backdrop_percent);
    let detail = super::super::palette::GtkThemePalette::native_css(drawn.dark_detail_fill)
        .expect("Xfce detail fill has a GTK theme name");
    let btn_height = format!("{}px", table.control_size(ControlSize::Regular));
    let row_height = format!("{}px", table.metric(Measure::MinRowHeight));
    let control_h = format!("{}px", table.metric(Measure::ControlHeight));
    let slider_w = format!("{}px", table.metric(Measure::SliderPreferredWidth));
    let body_px = XFCE_BODY_FONT;
    // The rule for a heading gives it the body size; the title of a window keeps its share of it.
    let title_class = GnomeHig.text_size_class(Text::Title);
    let title_em = f64::from(Text::Title.em_permille()) / 1000.0;
    // Plain list cards; the area, catalog, and detail cards keep their own look.
    let plain_card = ".tessera-drawn-card:not(.tessera-area-card):not(.tessera-catalog-card):not(.tessera-catalog):not(.tessera-detail):not(.tessera-shortcut-row)";
    format!(
        "\
{window} {{ font-size: {body_px}; background-color: {bg}; color: {fg}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar {{ background-color: {sidebar}; background-image: none; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-compact-nav {{ background-color: {sidebar}; background-image: none; }}
{window} .heading {{ color: {fg}; font-size: {body_px}; }}
{window} .heading.{CARD_TITLE_CLASS} {{ font-size: {XFCE_CARD_TITLE_FONT}; }}
{window} .heading.{title_class} {{ font-size: {title_em}em; }}
{window} .tessera-search-bar {{ padding: {XFCE_SEARCH_BAR_PADDING}; }}
{window} .tessera-search-bar entry, {window} .tessera-search-bar entry > text {{ min-width: {NO_MIN_SIZE}; padding-right: {NO_PADDING}; }}
{window} .tessera-sidebar .navigation-sidebar row {{ min-height: {nav_row}; min-width: {NO_MIN_SIZE}; margin: {XFCE_NAV_ROW_MARGIN}; font-size: {body_px}; }}
{window} .tessera-sidebar .navigation-sidebar label {{ min-width: {NO_MIN_SIZE}; font-size: {body_px}; }}
{window} button.toggle.tessera-fold {{ min-height: {row_height}; padding-top: 0; padding-bottom: 0; border-top-width: 0; border-bottom-width: 0; }}
{window} list row label {{ font-size: {body_px}; }}
{window} radio:checked {{ background-image: none; background-color: transparent; border-color: {fg}; color: {fg}; }}
{window} switch {{ min-width: {XFCE_SWITCH_WIDTH}; min-height: {XFCE_SWITCH_HEIGHT}; }}
{window} switch > slider {{ min-width: {XFCE_SWITCH_SLIDER_SIZE}; min-height: {XFCE_SWITCH_SLIDER_SIZE}; }}
{window} button:not(.tessera-icon-button), {window} button.text-button:not(.tessera-icon-button) {{ min-height: {btn_height}; padding: {XFCE_BUTTON_PADDING}; border-radius: {radius}; font-size: {body_px}; }}
{window} button.tessera-drawn-chip:not(.tessera-icon-button) {{ border-radius: {chip_radius}px; }}
{window} .tessera-mon-nodes button.tessera-drawn-chip {{ border-radius: {radius}; }}
{window} .tessera-stepper {{ border: {hairline} solid {line}; border-radius: {radius}; background-image: {button}; box-shadow: {INSET_HIGHLIGHT} {hi}; }}
{window} .tessera-stepper > button.tessera-stepper-button {{ border: none; border-radius: {SQUARE_RADIUS}; background: none; box-shadow: none; }}
{window} .tessera-stepper > button.tessera-stepper-button:first-child {{ border-right: {hairline} solid {line}; }}
{window} .tessera-stepper > button.tessera-stepper-button:not(:first-child) {{ border-left: {hairline} solid {line}; }}
{window} .tessera-stepper > button.tessera-stepper-button:hover {{ background-image: {hover}; }}
{window} .tessera-stepper > button.tessera-stepper-button:active {{ background-image: {pressed}; }}
{window} dropdown > button {{ min-height: {btn_height}; padding: {XFCE_DROPDOWN_PADDING}; }}
{window} dropdown > button > box {{ border-spacing: {XFCE_DROPDOWN_GAP}; }}
{window} dropdown > button > box > stack > row {{ padding: {NO_PADDING}; }}
{window} dropdown > button arrow {{ -gtk-icon-size: {XFCE_ARROW_SIZE}; }}
{window} dropdown arrow, {window} menubutton arrow {{ min-width: {XFCE_ARROW_SIZE}; min-height: {XFCE_ARROW_SIZE}; color: {fg}; background: none; \
 -gtk-icon-source: -gtk-icontheme(\"pan-down-symbolic\"); }}
{window} label.{SECONDARY_CLASS}, {window} label.dim-label {{ font-size: {description_font}%; }}
{window} spinbutton {{ min-width: {NO_MIN_SIZE}; min-height: {control_h}; padding: {NO_PADDING}; border-radius: {radius}; }}
{window} spinbutton > text {{ min-width: {XFCE_SPIN_TEXT_MIN_WIDTH}; min-height: {control_h}; padding: {XFCE_FIELD_PADDING}; }}
{window} spinbutton > button:not(.tessera-icon-button) {{ min-width: {XFCE_SPIN_BUTTON_WIDTH}; min-height: {control_h}; padding: {NO_PADDING}; }}
{window} scale {{ min-width: {slider_w}; min-height: {XFCE_SCALE_HEIGHT}; margin: {NO_MARGIN}; padding: {NO_PADDING}; }}
{window} scale > trough {{ min-height: {XFCE_TROUGH_HEIGHT}; }}
{window} scale > trough > slider {{ min-width: {XFCE_KNOB_SIZE}; min-height: {XFCE_KNOB_SIZE}; margin: {XFCE_KNOB_MARGIN} 0; }}
/* GTK4 adds a widget's CSS margin to its set_margin_*, so the compact rule line shrinks the
   block margin of the row pad by the difference of the two margins. */
{window} .rule-row-content {{ margin-top: {row_pad_shrink}; margin-bottom: {row_pad_shrink}; }}
{window} .tessera-section-caption {{ font-size: {XFCE_CAPTION_FONT}; color: {dim}; }}
{window} headerbar .title {{ font-weight: {WEIGHT_REGULAR}; font-size: {body_px}; }}
{window} .{XFCE_TOOLBAR_CLASS} label {{ font-size: {XFCE_TOOLBAR_FONT}; color: {dim}; }}
{window} .{XFCE_TOOLBAR_CLASS} {{ min-height: {XFCE_TOOLBAR_HEIGHT}; padding: {XFCE_TOOLBAR_PADDING}; border-bottom: {hairline} solid {line}; \
 box-shadow: {INSET_HIGHLIGHT} {hi}; }}
{window} .tessera-sidebar {{ border-right-color: {line}; }}
{window} .tessera-sidebar .navigation-sidebar row {{ margin: {NO_MARGIN}; padding: {NO_PADDING}; border-radius: {SQUARE_RADIUS}; \
 border-top: {hairline} solid transparent; border-bottom: {hairline} solid transparent; }}
{window} .tessera-sidebar .navigation-sidebar row:focus-visible {{ outline: {XFCE_NAV_OUTLINE} alpha({accent}, {nav_focus}); \
 outline-offset: {XFCE_NAV_OUTLINE_OFFSET}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar .navigation-sidebar row:selected {{ \
 background-color: {tint}; background-image: linear-gradient(to bottom, alpha({raise}, {nav_shine}), alpha({sink}, {nav_shine})); \
 border-top-color: shade({bg}, {nav_top}); border-bottom-color: shade({bg}, {nav_bottom}); font-weight: {WEIGHT_REGULAR}; }}
{window} .tessera-search-bar > * {{ margin: {NO_MARGIN}; }}
{window} .tessera-search-bar entry {{ min-height: {XFCE_SEARCH_ENTRY_HEIGHT}; margin: {NO_MARGIN}; padding: {XFCE_FIELD_PADDING}; \
 border: {hairline} solid {line}; border-radius: {XFCE_RADIUS}; background-color: {field}; box-shadow: none; }}
{window} .tessera-search-bar entry > text {{ margin: {NO_MARGIN}; padding: {XFCE_FIELD_PADDING}; }}
{window} .tessera-search-bar entry > text:focus-visible {{ outline: none; }}
{window} .tessera-kbd {{ border: {hairline} solid {line}; border-radius: {XFCE_RADIUS}; padding: {XFCE_FIELD_PADDING}; \
 background-image: {button}; color: {SMALL_MUTED_LIGHT}; font-family: inherit; }}
{window}.{DARK_CLASS} .tessera-kbd {{ color: alpha({fg}, {hint_ink}); }}
{window} .keycap {{ border: {hairline} solid {line}; border-radius: {XFCE_RADIUS}; padding: {XFCE_KEYCAP_PADDING}; min-height: {NO_MIN_SIZE}; \
 background-image: {button}; background-color: transparent; \
 box-shadow: {INSET_HIGHLIGHT} {hi}; color: {fg}; font-weight: {WEIGHT_REGULAR}; }}
{window} button.tessera-disclosure-button, {window} menubutton > button {{ border: {hairline} solid {line}; border-radius: {XFCE_RADIUS}; \
 background-image: {button}; box-shadow: {INSET_HIGHLIGHT} {hi}; }}
{window} .tessera-sidebar list > label.tessera-group-title {{ font-size: {XFCE_CAPTION_FONT}; \
 color: {dim}; font-weight: {WEIGHT_BOLD}; padding: {XFCE_GROUP_TITLE_PADDING}; }}
{window} .tessera-sidebar .navigation-sidebar row {{ margin: 0 0 0 0; min-height: {nav_row_inner}; }}
{window} .tessera-sidebar .navigation-sidebar row > box {{ margin-left: {XFCE_ROW_INSET}; margin-right: {XFCE_ROW_INSET}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame {{ background-color: {field}; border-color: {line}; border-radius: {card_radius}px; }}
{window} .tessera-owner-dialog-backdrop {{ background-color: alpha(rgb({r}, {g}, {b}), {opacity}); }}
{window}.{DARK_CLASS} .tessera-drawn-card.tessera-detail {{ background-color: {detail}; }}
{window} {plain_card} {{ background-color: {field}; border: {hairline} solid {line}; border-radius: {SQUARE_RADIUS}; }}
{window} frame.tessera-group-frame {plain_card} {{ background-color: transparent; border: none; }}
{window} list.tessera-window-list {{ background-color: {field}; border: {hairline} solid {line}; border-radius: {SQUARE_RADIUS}; }}
{window} list.tessera-window-list > row {{ box-shadow: none; }}
{window} .tessera-drawn-card.tessera-card-bare > box > box:not(:first-child) {{ box-shadow: {RULE_ABOVE} {line}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame .tessera-drawn-card > box > box:not(:first-child) {{ box-shadow: {RULE_ABOVE} {line}; }}
{window} button.tessera-plain-button:not(.flat):not(.suggested-action):not(.tessera-add-row), {window} dropdown > button {{ \
 border: {hairline} solid {line}; border-radius: {XFCE_RADIUS}; \
 background-image: {button}; background-color: transparent; \
 box-shadow: {INSET_HIGHLIGHT} {hi}; color: {fg}; font-weight: {WEIGHT_REGULAR}; }}
{window} button.tessera-plain-button:not(.flat):not(.suggested-action):not(.tessera-add-row):hover, {window} dropdown > button:hover {{ \
 background-image: {hover}; }}
{window} button.tessera-plain-button:not(.flat):not(.suggested-action):not(.tessera-add-row):active, {window} dropdown > button:active {{ \
 background-image: {pressed}; box-shadow: {PRESSED_INSET} {shade}; }}
{window} button.suggested-action:not(:disabled):not(:active) {{ background-image: {primary}; }}
{window} button.suggested-action:hover:not(:disabled):not(:active) {{ background-image: {primary_hover}; }}
{window} .tessera-toast button.tessera-plain-button:not(.flat):not(.suggested-action):not(.tessera-add-row) {{ background-image: none; border: none; box-shadow: none; color: inherit; }}
{window} .tessera-toast {{ border-radius: {XFCE_TOAST_RADIUS}; box-shadow: {XFCE_SHADOW_TOAST} {shade}; }}
{window} .tessera-toast button {{ border-radius: {XFCE_RADIUS}; background-color: alpha(currentColor, {XFCE_TINT_SURFACE}); font-weight: {WEIGHT_REGULAR}; }}
{window} .tessera-area-bulk, {window} .tessera-catalog-card, {window} .tessera-catalog, \
{window} .tessera-identity, {window} .tessera-area-card {{ border-radius: {card_radius}px; }}
{window} .tessera-sidebar separator {{ background-color: {line}; }}
{window} .tessera-cycle-row.tessera-area-current {{ background-color: {tint}; }}
{window} button.tessera-plain-button.flat:not(.tessera-icon-button) {{ padding: {XFCE_FLAT_BUTTON_PADDING}; font-weight: {WEIGHT_MEDIUM}; }}
{window} .tessera-sidebar list > label.tessera-group-title {{ font-size: {caption_size}px; letter-spacing: {caption_tracking}em; }}
",
        description_font = DesignValues::XFCE_DESCRIPTION_FONT_PERCENT,
        caption_size = DesignValues::XFCE_NAV_CAPTION_PX,
        caption_tracking = DesignValues::NAV_CAPTION_TRACKING_EM,
        nav_focus = DesignValues::XFCE_NAV_FOCUS_ALPHA,
        nav_shine = DesignValues::XFCE_NAV_SHINE,
        nav_top = DesignValues::XFCE_NAV_BORDER_TOP,
        nav_bottom = DesignValues::XFCE_NAV_BORDER_BOTTOM,
        hint_ink = DesignValues::XFCE_KEY_HINT_DARK_INK,
    )
}
