// SPDX-License-Identifier: GPL-3.0-or-later
//! The XFCE (Greybird) look of the segmented filter, the text entry, the closed-by-default fold
//! card and the card of the area the user is on. It paints with the named colours of the
//! GTK theme (Greybird names them `@theme_*`), so a theme switch repaints it; it decides no size or spacing.

use super::{DARK_CLASS, WINDOW_CLASS, XFCE_CLASS};
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{AREA_SEGMENT_STYLE, ControlSize, Measure, Spacing};
use tessera_ui_tables::gtk::XfceGreybird;
use tessera_ui_tables::gtk::chrome::{
    INSET_HIGHLIGHT, NO_MIN_SIZE, PRESSED_INSET, SQUARE_RADIUS, WEIGHT_REGULAR, hairline,
};

/// The chevron of the fold of "Combinações base", recoloured by the ink of its label.
pub const CHEVRON: &str = "-gtk-icontheme(\"pan-down-symbolic\")";

pub fn xfce_segmented_rules() -> String {
    let window = format!("window.{WINDOW_CLASS}.{XFCE_CLASS}");
    let table = XfceGreybird;
    let drawn = DrawnValues::for_design(Design::Xfce);
    let radius = drawn.control_radius;
    // The toggle's own hairlines add to its content height.
    let toggle_h = table.control_size(ControlSize::Regular) - 2;
    let toggle_pad = table.spacing(Spacing::Related);
    let icon = table.metric(Measure::IconSide);
    let line = hairline();
    let segc = AREA_SEGMENT_STYLE;
    // The prototype's row is 52 px with its rule inside it; the list's separator is a pixel of its own.
    let shortcut_row = drawn
        .shortcut_row
        .min_height
        .map_or(0, |least| least - table.metric(Measure::Hairline));
    let (rest_top, rest_bottom) = XfceGreybird::SEGMENT_REST_SHADES;
    let (checked_top, checked_bottom) = XfceGreybird::SEGMENT_CHECKED_SHADES;
    let (dark_top, dark_bottom) = XfceGreybird::SEGMENT_CHECKED_DARK_SHADES;
    let (highlight_tint, highlight) = (
        XfceGreybird::SEGMENT_HIGHLIGHT_TINT,
        XfceGreybird::SEGMENT_HIGHLIGHT_ALPHA,
    );
    let (pressed_tint, pressed) = (
        XfceGreybird::SEGMENT_PRESSED_TINT,
        XfceGreybird::SEGMENT_PRESSED_ALPHA,
    );
    format!(
        "\
{window} {segc} {{ padding: 0; border: {line} solid @borders; border-radius: {radius}px; \
 background-color: transparent; background-image: linear-gradient(to bottom, shade(@theme_bg_color, {rest_top}), shade(@theme_bg_color, {rest_bottom})); \
 box-shadow: {INSET_HIGHLIGHT} alpha({highlight_tint}, {highlight}); }}
{window} {segc} button.toggle {{ background-image: none; background-color: transparent; \
 box-shadow: none; border: none; border-left: {line} solid @borders; border-radius: {SQUARE_RADIUS}; \
 min-height: {toggle_h}px; padding: 0 {toggle_pad}px; font-weight: normal; }}
{window} {segc} flowboxchild:first-child button.toggle, \
{window} {segc} > button.toggle:first-child {{ border-left: none; }}
{window} {segc} button.toggle:checked {{ \
 background-image: linear-gradient(to bottom, shade(@theme_bg_color, {checked_top}), shade(@theme_bg_color, {checked_bottom})); \
 box-shadow: {PRESSED_INSET} alpha({pressed_tint}, {pressed}); font-weight: {WEIGHT_REGULAR}; }}
{window} {segc} button.toggle:checked:not(:focus-visible) {{ outline: none; }}
{window}.{DARK_CLASS} {segc} button.toggle:checked {{ \
 background-image: linear-gradient(to bottom, shade(@theme_bg_color, {dark_top}), shade(@theme_bg_color, {dark_bottom})); }}
{window} entry {{ border: {line} solid @borders; border-radius: {radius}px; background-color: @theme_base_color; \
 background-image: none; box-shadow: none; }}
{window} radio {{ border: {line} solid @borders; }}
{window} radio:checked {{ border-color: @borders; color: @theme_selected_fg_color; \
background-color: @theme_fg_color; background-image: none; }}
{window} .tessera-fold-card {{ border: {line} solid @borders; background-color: @theme_base_color; border-radius: {SQUARE_RADIUS}; }}
{window} .tessera-fold-card button.toggle.tessera-fold {{ padding: 0 {toggle_pad}px; min-height: {NO_MIN_SIZE}; background: none; border: none; box-shadow: none; }}
{window} .tessera-fold-card button.toggle.tessera-fold label {{ color: @theme_fg_color; margin: 0; padding: 0; }}
{window} .tessera-fold-card button.toggle.tessera-fold image {{ min-width: {icon}px; min-height: {icon}px; \
 color: @theme_fg_color; -gtk-icon-source: {CHEVRON}; }}
{window} .tessera-fold-card button.toggle.tessera-fold:checked image {{ -gtk-icon-transform: rotate(180deg); }}
{window} .tessera-shortcut-row {{ min-height: {shortcut_row}px; }}
"
    )
}
