// SPDX-License-Identifier: GPL-3.0-or-later
//! The CSS of one scheme of the preferences window.

use tessera_ui::accent::to_hex;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::{DrawnValues, SchemeValues};
use tessera_ui::toolkit::focus_ring::{self, InBox, Ringed};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{AREA_SEGMENT_STYLE, Color, ControlSize, Measure};

use super::palette::Palette;
use super::{SYSTEM_ACCENT_CLASS, XFCE_CLASS};
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_tables::gtk::chrome::*;

/// The CSS of one scheme; `scope` is empty for the light one and
/// `.tessera-dark ` for the dark one, `window` the selector of the window in that scheme.
/// The neutral colours are named colours of the theme and tints of its text colour; the
/// teal, the tint behind a seal and the failure border are the core's, per scheme.
/// The ring ink of the light scheme: `accent` darkened 30 % toward black.
pub fn text_safe_ring(accent: &str) -> String {
    format!(
        "color-mix(in srgb, {accent} {}%, black)",
        DesignValues::GTK_LIGHT_FOCUS_ACCENT_PERCENT
    )
}

/// How far outside a row of a list its ring runs, and the corner it takes at an end of a card with
/// corners of `card_radius`.
fn row_ring(card_radius: f64) -> (String, String) {
    let row = Ringed::ListRow;
    let end = InBox {
        radius: card_radius,
        beside: 0.0,
        to_end: 0.0,
    };
    (
        format!("{}px", row.outset() - focus_ring::WIDTH),
        format!("{}px", row.corner(0.0, 0.0, Some(end))),
    )
}

pub fn rules(scope: &str, window: &str, scheme: &SchemeValues, drawn: &DrawnValues) -> String {
    let row_padding = frame_row_padding();
    // The ring of a stepper runs around its box and its buttons.
    let (ring_width, ring_gap) = (
        focus_ring::WIDTH,
        Ringed::Control.outset() - focus_ring::WIDTH,
    );
    let is_dark = !scope.is_empty();
    let p = Palette::new(scheme, is_dark);
    // The text-safe system accent: the plain accent reads 2.8:1 on the selected row in light.
    // The dark selected row is dark: the light scheme's ring reads 1.85:1 on it, so the dark
    // scheme lightens the accent with white (`FOCUS_DARK`) to keep 3:1 on both.
    let focus = if is_dark {
        FOCUS_DARK
    } else {
        &GnomeHig.color(Color::Focus)
    };
    // A ring of the light scheme is the accent darkened to a text-safe ink: the plain accent reads
    // 2.4:1 on the selected row with an orange system accent, under the 3:1 of WCAG 1.4.11.
    let ring = if is_dark {
        focus.to_string()
    } else {
        text_safe_ring(focus)
    };
    let card_fill = match DrawnValues::plain_gtk_card_role(is_dark) {
        Color::Card => &p.raised,
        _ => &p.surface,
    };
    // libadwaita paints its own selection pill: the row colours are ours only off `tessera-adw`.
    let plain_rows =
        format!("{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar .navigation-sidebar row");
    let (hairline, ring_hairline) = (hairline(), ring_hairline());
    let segc = AREA_SEGMENT_STYLE;
    let card_radius = format!("{}px", GnomeHig.metric(Measure::CardRadius));
    let (row_offset, row_corner) = row_ring(f64::from(GnomeHig.metric(Measure::CardRadius)));
    let outline = GnomeHig.color(Color::Outline);
    let row_height = format!("{}px", GnomeHig.control_size(ControlSize::Regular));
    let target_size = format!("{}px", GnomeHig.control_size(ControlSize::Compact));
    let fold_height = format!("{}px", GnomeHig.metric(Measure::MinRowHeight));
    let drop_line = format!("{}px", GnomeHig.metric(Measure::DropLine));
    let areas = &drawn.areas;
    // The wider border of the chosen card grows outwards: its content stays on the lines of the
    // cards beside it.
    let card_border = areas.selected_border_width;
    let bulk_shadow = drop_shadow(
        areas.bar_shadow_offset_y,
        areas.bar_shadow_blur,
        areas.bar_shadow_color,
        areas.bar_shadow_alpha_percent,
    );
    let toast_values = &drawn.toast;
    let toast_shadow = drop_shadow(
        toast_values.shadow_offset_y,
        toast_values.shadow_blur,
        toast_values.shadow_color,
        toast_values.shadow_alpha_percent,
    );
    format!(
        "\
{window} button {{ min-width: {target_size}; min-height: {target_size}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar {{ background-color: {sidebar}; \
 border-right: {hairline} solid {line}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar.tessera-stacked {{ border-right: none; \
 border-bottom: {hairline} solid {line}; }}
{scope}.tessera-statusbar {{ background-color: {sidebar}; color: {muted}; }}
{scope}headerbar.tessera-sidebar .title {{ color: {ink}; }}
{scope}.tessera-search-bar {{ background-color: {sidebar}; padding: {SEARCH_BAR_PADDING}; }}
{scope}.tessera-search-bar entry > text {{ padding-right: {SEARCH_TEXT_END}; }}
{scope}popover.tessera-search-results {{ background: none; border: none; box-shadow: none; }}
{scope}popover.tessera-search-results > contents {{ border-radius: {card_radius}; \
 padding: {POPOVER_PADDING}; box-shadow: {SHADOW_POPOVER}; }}
{scope}.tessera-compact-nav {{ background-color: {sidebar}; border-bottom: {hairline} solid {line}; \
 padding: {BLOCK_PADDING}; }}
{scope}.tessera-compact-nav-label {{ color: {muted}; font-size: {TEXT_LABEL}; }}
{scope}.tessera-compact-nav dropdown > button {{ font-weight: {WEIGHT_REGULAR}; }}
{window} .tessera-row dropdown > button {{ font-weight: {WEIGHT_REGULAR}; }}
{scope}.tessera-sidebar .navigation-sidebar {{ background-color: transparent; }}
{scope}.tessera-sidebar .navigation-sidebar row {{ border-radius: {RADIUS_BOX}; \
 min-height: {row_height}; margin: {NAV_ROW_MARGIN}; outline: none; }}
{plain_rows} {{ background-color: transparent; color: {ink}; box-shadow: none; }}
{plain_rows} image {{ color: {muted}; }}
{plain_rows}:hover {{ background-color: {raised}; color: {ink}; }}
{plain_rows}:selected {{ background-color: {active}; color: {ink}; font-weight: {WEIGHT_SEMIBOLD}; \
 box-shadow: none; }}
{plain_rows}:selected image {{ color: {muted}; }}
{plain_rows}:selected label:not(.tessera-nav-badge) {{ color: {ink}; }}
{scope}.tessera-group-title {{ color: {muted}; font-size: {TEXT_GROUP_TITLE}; \
 font-weight: {WEIGHT_BOLD}; padding: {GROUP_TITLE_PADDING}; }}
{scope}.tessera-kbd {{ color: {muted}; background-color: alpha(@window_fg_color, {TINT}); border: {hairline} solid {line}; border-radius: {RADIUS_KEY}; \
 padding: {KBD_PADDING}; font-size: {TEXT_KBD}; }}
{window} .tessera-banner {{ background-color: @card_bg_color; background-image: none; color: {ink}; \
 border: {hairline} solid {line}; border-radius: {notice_radius}px; \
 padding: {BANNER_PADDING}; margin: {BANNER_MARGIN}; }}
{window} .tessera-banner.tessera-drawn-failure {{ background-color: mix(@card_bg_color, {danger}, {tint}); }}
{window} .tessera-banner.tessera-banner-warning {{ background-color: mix(@card_bg_color, @warning_color, {tint}); }}
{window} .tessera-banner.tessera-banner-info {{ background-color: mix(@card_bg_color, {accent}, {tint}); }}
{window} .tessera-banner.tessera-status-line {{ background-color: transparent; border: none; padding: 0; }}
{window} .tessera-drawn-failure .tessera-notice-icon {{ color: {danger}; }}
{window} .tessera-banner-info .tessera-notice-icon {{ color: {accent}; }}
{window} .tessera-banner-warning .tessera-notice-icon {{ color: @warning_color; }}
{window} .tessera-banner-success .tessera-notice-icon {{ color: @success_color; }}
{window} .tessera-banner label {{ color: {ink}; font-weight: {WEIGHT_REGULAR}; }}
{window} .tessera-banner > box > label:first-child {{ font-weight: {WEIGHT_SEMIBOLD}; }}
{window} .tessera-banner > box > box label {{ color: {muted}; font-size: {TEXT_BANNER_NOTE}; }}
{window} .tessera-banner > box > box button label {{ color: {ink}; font-size: 1em; }}
{window} .tessera-banner label.tessera-banner-title {{ color: {ink}; font-size: 1em; font-weight: {WEIGHT_SEMIBOLD}; }}
{window} .tessera-banner.tessera-banner-inset {{ margin: {BANNER_INSET_MARGIN}; }}
{window} .tessera-health-card.tessera-level-success image, \
{window} .tessera-health-card.tessera-level-success drawingarea {{ color: @success_color; }}
{window} .tessera-health-card.tessera-level-warning image, \
{window} .tessera-health-card.tessera-level-warning drawingarea {{ color: @warning_color; }}
{window} .tessera-health-card.tessera-level-failure image, \
{window} .tessera-health-card.tessera-level-failure drawingarea {{ color: {danger}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) *:focus-visible {{ outline: {OUTLINE_WIDTH} solid {focus}; outline-offset: {FOCUS_OFFSET}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) *:focus-visible:not(:focus):not(entry):not(spinbutton) \
 {{ outline: none; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) row.tessera-cycle-row:focus-visible, \
{window}:not(.{SYSTEM_ACCENT_CLASS}) button.tessera-add-row:focus-visible {{ outline-offset: {row_offset}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}):not(.{XFCE_CLASS}) row.tessera-cycle-row:first-child {{ border-top-left-radius: {row_corner}; border-top-right-radius: {row_corner}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}):not(.{XFCE_CLASS}).{compact} .tessera-boxed button.tessera-add-row {{ border-radius: 0 0 {row_corner} {row_corner}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar .navigation-sidebar row:focus-visible, \
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-sidebar .navigation-results button:focus-visible \
 {{ outline: {OUTLINE_WIDTH} solid {ring}; outline-offset: -{OUTLINE_WIDTH}; }}
{window} .tessera-seal {{ background-color: {selected}; color: {selected_ink}; border-radius: {RADIUS_PILL}; \
 padding: {BADGE_PADDING}; font-size: {TEXT_BADGE}; font-weight: {WEIGHT_BOLD}; }}
{window} .tessera-tag {{ border: {hairline} solid {line}; border-radius: {RADIUS_PILL}; \
 padding: {BADGE_PADDING}; font-size: {TEXT_BADGE}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-area-current {{ background-color: {active}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {accent}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-area-current:focus-visible {{ box-shadow: {RING_OUTLINE} {accent}; }}
{window} row.tessera-cycle-row.tessera-drop-above {{ box-shadow: inset 0 {drop_line} 0 0 {accent}; }}
{window} row.tessera-cycle-row.tessera-drop-below {{ box-shadow: inset 0 -{drop_line} 0 0 {accent}; }}
{window}.{SYSTEM_ACCENT_CLASS} row.tessera-cycle-row.tessera-drop-above {{ box-shadow: inset 0 {drop_line} 0 0 @accent_bg_color; }}
{window}.{SYSTEM_ACCENT_CLASS} row.tessera-cycle-row.tessera-drop-below {{ box-shadow: inset 0 -{drop_line} 0 0 @accent_bg_color; }}
{window} .tessera-area-brand {{ background-color: transparent; color: {accent}; \
 border: {hairline} solid {accent}; }}
{window} .tessera-area-selected {{ background-color: {active}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}):not(.{XFCE_CLASS}) list.tessera-window-list,
{window}:not(.{SYSTEM_ACCENT_CLASS}):not(.{XFCE_CLASS}) .tessera-boxed {{ border: {hairline} solid {line}; border-radius: {card_radius}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}).{compact} headerbar label.tessera-text-title {{ font-size: 100%; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}):not(.{XFCE_CLASS}) .tessera-stepper button.tessera-stepper-button:first-child {{ border-right: {hairline} solid {line}; }}
{window} list.tessera-window-list > row {{ padding: {NO_PADDING}; border: none; }}
{window} .tessera-area-icon {{ background-color: {selected}; color: {accent}; border-radius: {RADIUS_BOX}; \
 min-width: {AREA_ICON_SIZE}; min-height: {AREA_ICON_SIZE}; }}
{window} .tessera-icon-button {{ background: none; border: none; box-shadow: none; padding: {ICON_BUTTON_PADDING}; \
 min-width: {CONTROL_ICON_SIZE}; min-height: {CONTROL_ICON_SIZE}; }}
{window} .tessera-icon-button:hover {{ background-color: {raised}; }}
{window} .tessera-area-bulk {{ border-radius: {card_radius}; padding: {BULK_PADDING}; \
box-shadow: {ring_hairline} {accent}, {bulk_shadow}; }}
{window}:not(.{XFCE_CLASS}) {segc} {{ padding: {SEGMENT_PADDING}; background-color: {sidebar}; \
 border: {hairline} solid {line}; border-radius: {RADIUS_BOX}; }}
{window}:not(.{XFCE_CLASS}) {segc} flowboxchild {{ padding: {NO_PADDING}; }}
{window}:not(.{XFCE_CLASS}) {segc} button.toggle {{ border: none; border-radius: {RADIUS_CONTROL}; \
 background: none; box-shadow: none; min-height: {COMPACT_BUTTON_HEIGHT}; \
 padding: {COMPACT_BUTTON_PADDING}; font-weight: {WEIGHT_REGULAR}; }}
{window}:not(.{XFCE_CLASS}) {segc} button.toggle:checked {{ background-color: {surface}; \
 box-shadow: {SHADOW_RAISED}; font-weight: {WEIGHT_SEMIBOLD}; \
 outline: {hairline} solid {accent}; outline-offset: -{hairline}; }}
{window} flowboxchild.layout-card:selected {{ outline-color: {accent}; background-color: {selected}; }}
{window} flowboxchild.layout-card:selected label {{ color: {ink}; }}
{window} flowboxchild.layout-card:selected label.tessera-seal {{ background-color: {surface}; color: {accent}; }}
{window} .tessera-tag-brand {{ background-color: {selected}; border-color: {accent}; color: {accent}; }}
{window} .tessera-brand-small {{ color: {accent}; font-size: {TEXT_SMALL}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) button.link, {window}:not(.{SYSTEM_ACCENT_CLASS}) button.link label {{ color: {accent}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) button.toggle.tessera-fold {{ min-height: {fold_height}; padding-top: 0; padding-bottom: 0; border-top-width: 0; border-bottom-width: 0; font-weight: {WEIGHT_MEDIUM}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) button.toggle.tessera-fold:checked {{ background: none; }}
{window} .tessera-toast {{ background-color: {toast}; color: {toast_ink}; border-radius: {RADIUS_PILL}; \
padding: {TOAST_PADDING}; box-shadow: {toast_shadow}; }}
{window} .tessera-toast.error {{ background-color: {toast_error}; }}
{window} label.error {{ background: none; text-shadow: none; }}
{window} .tessera-toast button {{ color: {toast_ink}; \
 border-radius: {RADIUS_PILL}; padding: {COMPACT_BUTTON_PADDING}; min-height: {COMPACT_BUTTON_HEIGHT}; \
 font-weight: {WEIGHT_SEMIBOLD}; }}
{window} .tessera-verdict {{ background-color: {verdict_danger}; color: {verdict_ink}; border-radius: {RADIUS_BOX}; padding: {VERDICT_PADDING}; }}
{window} .tessera-verdict label:not(.error) {{ color: {verdict_ink}; }}
{window} .tessera-verdict.tessera-verdict-success {{ background-color: {verdict_success}; }}
{window} .tessera-tester dropdown button, {window} .tessera-tester dropdown label {{ font-weight: {WEIGHT_REGULAR}; }}
{window} button.tessera-add-row {{ background: transparent; border: none; border-radius: {SQUARE_RADIUS}; \
 box-shadow: none; color: {accent}; font-weight: {WEIGHT_SEMIBOLD}; padding: {row_padding}; }}
{window} button.tessera-add-row:hover {{ background-color: {raised}; }}
{window} button.tessera-add-row:link, {window} button.tessera-add-row:visited, \
{window} button.tessera-add-row label, {window} button.tessera-add-row image {{ color: {accent}; }}
{window}.{SYSTEM_ACCENT_CLASS} .tessera-seal, {window}.{SYSTEM_ACCENT_CLASS} .tessera-area-brand, \
{window}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row, {window}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row label, \
{window}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row image {{ color: @accent_bg_color; }}
{window}.{SYSTEM_ACCENT_CLASS} .tessera-area-brand {{ border-color: @accent_bg_color; }}
{window} button.tessera-disclosure-button {{ background: none; border: none; box-shadow: none; \
 color: {ink}; font-weight: {WEIGHT_MEDIUM}; }}
{window} button.tessera-disclosure-button:hover {{ background-color: {raised}; }}
{window} .tessera-stepper > entry.tessera-stepper-value {{ border: none; border-radius: {SQUARE_RADIUS}; box-shadow: none; outline: none; min-height: {NO_MIN_SIZE}; padding: {COMPACT_BUTTON_PADDING}; font-weight: {WEIGHT_SEMIBOLD}; }}
{window} .tessera-stepper > entry.tessera-stepper-value > text {{ min-width: {STEPPER_VALUE_WIDTH}; outline: none; }}
{window} .tessera-stepper.tessera-stepper-typing {{ outline: {ring_width}px solid {focus}; outline-offset: {ring_gap}px; }}
{window} .tessera-stepper-button {{ min-width: {CONTROL_ICON_SIZE}; min-height: {CONTROL_ICON_SIZE}; }}
{window} .tessera-catalog-card {{ border-radius: {card_radius}; }}
{window} .tessera-catalog {{ border-radius: {card_radius}; }}
{window} .tessera-identity {{ border-radius: {card_radius}; }}
{window} .tessera-area-card {{ border: {hairline} solid {outline}; border-radius: {card_radius}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-area-card.tessera-area-current \
{{ border: {card_border}px solid @theme_selected_bg_color; margin: -{card_border_extra}px; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) .tessera-drawn-card {{ background-color: {card_fill}; }}
{window} .tessera-mon-scope {{ padding: {NO_PADDING}; border: {hairline} solid {line}; border-radius: {card_radius}; }}
{window} .tessera-mon-scope > box {{ padding: {NO_PADDING}; }}
{window} .tessera-mon-nodes {{ padding: {MON_NODES_PADDING}; }}
{window} .tessera-mon-nodes button.tessera-drawn-chip {{ min-width: {MON_NODE_WIDTH}; min-height: {MON_NODE_HEIGHT}; \
 padding: {MON_NODE_PADDING}; border: {MON_NODE_BORDER} solid {line}; border-radius: {RADIUS_CONTROL}; \
 background-image: none; background-color: {line_tint}; box-shadow: none; font-weight: {WEIGHT_BOLD}; }}
{window} .tessera-mon-nodes button.tessera-drawn-chip:checked {{ border-color: {accent}; background-color: {selected}; }}
{window} .tessera-mon-head {{ padding: {MON_HEAD_PADDING}; border-top: {hairline} solid {line}; background-color: {sidebar}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame {{ background-color: {card_fill}; border: {hairline} solid {line}; border-radius: {card_radius}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame > list {{ background-color: transparent; padding: {NO_PADDING}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame > list > row {{ border: none; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame .tessera-drawn-card > box > box:not(:first-child) {{ box-shadow: 0 -{hairline} 0 0 {line}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame list > row,
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame list > row.tessera-row {{ padding: {row_padding}; }}
{window}:not(.{SYSTEM_ACCENT_CLASS}) frame.tessera-group-frame list > row.tessera-row.tessera-flush-row {{ padding: {NO_PADDING}; }}
",
        compact = crate::peers::COMPACT_CLASS,
        card_fill = card_fill,
        card_border = card_border,
        card_border_extra = card_border - drawn.card.border_width,
        outline = outline,
        surface = p.surface,
        ink = p.ink,
        muted = p.muted,
        line = p.line,
        line_tint = p.sidebar,
        sidebar = p.sidebar,
        raised = p.raised,
        active = p.active,
        accent = p.accent,
        selected = p.selected,
        selected_ink = p.selected_ink,
        verdict_success = p.verdict_success,
        verdict_danger = p.verdict_danger,
        verdict_ink = p.verdict_ink,
        danger = p.danger,
        notice_radius = drawn.banner.radius,
        tint = f64::from(drawn.notice_fill_percent) / 100.0,
        toast = p.toast,
        toast_ink = p.toast_ink,
        toast_error = p.toast_error,
    ) + &plain_level_marks(window, is_dark, drawn.notice_fill_percent)
}

/// The marks of the levels in a window without libadwaita, in the colours of the core. GTK's own
/// theme names colours for a warning and a success that read 2.8:1 and 2:1 on a light card, and
/// the same red for a failure in both schemes, which reads 2.2:1 on a dark one.
fn plain_level_marks(window: &str, dark: bool, band_percent: u8) -> String {
    let w = format!("{window}:not(.{SYSTEM_ACCENT_CLASS})");
    let card_ground = to_hex(DrawnValues::plain_gtk_card_role(dark).srgb(dark));
    let tint = f64::from(band_percent) / 100.0;
    let mark = |banner: &str, card: &str, role: Color| {
        let color = to_hex(role.srgb(dark));
        format!(
            "\
{w} .{banner} .tessera-notice-icon, {w} .tessera-health-card.{card} image, \
{w} .tessera-health-card.{card} drawingarea {{ color: {color}; }}
"
        )
    };
    let band = |banner: &str, role: Color| {
        let color = to_hex(role.srgb(dark));
        format!(
            "{w} .tessera-banner.{banner}:not(.tessera-status-line) \
             {{ background-color: mix({card_ground}, {color}, {tint}); }}\n"
        )
    };
    use tessera_ui::toolkit::component::Level;
    let mut css = String::new();
    for (level, banner, card) in [
        (
            Level::Warning,
            "tessera-banner-warning",
            "tessera-level-warning",
        ),
        (
            Level::Success,
            "tessera-banner-success",
            "tessera-level-success",
        ),
        (
            Level::Failure,
            "tessera-drawn-failure",
            "tessera-level-failure",
        ),
    ] {
        if let Some((role, show_band)) = DrawnValues::gtk_plain_mark(level, dark) {
            if show_band {
                css += &band(banner, role);
            }
            css += &mark(banner, card, role);
        }
    }
    css += &format!(
        "{w} .tessera-banner .tessera-notice-icon, {w} .tessera-health-card.tessera-level-warning image {{ -gtk-icon-palette: error currentColor, warning currentColor, success currentColor; }}\n{w} .tessera-health-card.tessera-level-warning {{ background-color: {card_ground}; }}\n"
    );
    let danger = to_hex(Color::Danger.srgb(dark));
    let ink = to_hex(Color::Text.srgb(dark));
    css += &format!(
        "{w} .tessera-banner.tessera-banner-warning label, {w} .tessera-banner.tessera-drawn-failure label {{ color: {ink}; }}\n"
    );
    css += &format!(
        "{w} .tessera-banner.tessera-banner-warning button label, {w} .tessera-banner.tessera-drawn-failure button label {{ color: inherit; }}\n"
    );
    // The text of a refusal and of a shortcut conflict. It also stands on the window itself, and
    // on the grey of Greybird the red alone reads 4.2:1: a fifth of the text colour takes it past
    // 4.5:1 in both schemes.
    css += &format!(
        "{w} label.error {{ color: @theme_fg_color; }}\n{w} image.error {{ color: mix({danger}, @theme_fg_color, {}); }}\n",
        DrawnValues::GTK_ERROR_LABEL_INK_SHARE,
    );
    // The theme lays a red veil under the text of a refused field, which takes more of that colour.
    css + &format!(
        "{w} entry.error, {w} spinbutton.error \
         {{ color: mix({danger}, @theme_fg_color, {}); }}\n",
        DrawnValues::GTK_REJECTED_FIELD_INK_SHARE,
    )
}

/// Drop shadow from a drawn offset, blur, colour and opacity.
pub fn drop_shadow(offset_y: u32, blur: u32, color: PreviewColor, alpha_percent: u8) -> String {
    let alpha = alpha_css(alpha_percent);
    format!(
        "0 {offset_y}px {blur}px alpha(rgb({}, {}, {}), {alpha})",
        color.0, color.1, color.2
    )
}

pub fn alpha_css(percent: u8) -> String {
    let percent = u32::from(percent.min(100));
    if percent == 100 {
        return "1".to_owned();
    }
    if percent % 10 == 0 {
        format!("0.{}", percent / 10)
    } else {
        format!("0.{percent:02}")
    }
}

mod xfce;
pub use xfce::xfce_rules;

#[cfg(test)]
mod detail_card_title_size {
    use super::xfce_rules;
    use tessera_ui_tables::gtk::{CARD_TITLE_CLASS, xfce::XFCE_CARD_TITLE_FONT};

    /// `.detail h3` reads at 1.15 em of the body text (15.33 px), not at the body size of
    /// every other heading.
    #[test]
    fn detail_card_titles_read_at_card_title_size_not_body_size() {
        let css = xfce_rules();
        assert!(
            css.contains(&format!(
                ".heading.{CARD_TITLE_CLASS} {{ font-size: {XFCE_CARD_TITLE_FONT}; }}"
            )),
            "the card-title heading keeps its own size"
        );
        assert!(
            css.contains("font-size: 15.33px"),
            "the card-title size is the prototype 15.3295 px rounded"
        );
    }
}

#[cfg(test)]
mod drop_shadow_format {
    use super::drop_shadow;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui_tables::gtk::chrome::{BULK_SHADOW_DEFAULT, TOAST_SHADOW_DEFAULT};

    #[test]
    fn default_bulk_and_toast_shadows_follow_drawn_values() {
        let drawn = DrawnValues::DEFAULT;
        let areas = &drawn.areas;
        assert_eq!(
            drop_shadow(
                areas.bar_shadow_offset_y,
                areas.bar_shadow_blur,
                areas.bar_shadow_color,
                areas.bar_shadow_alpha_percent,
            ),
            BULK_SHADOW_DEFAULT
        );
        let toast = &drawn.toast;
        assert_eq!(
            drop_shadow(
                toast.shadow_offset_y,
                toast.shadow_blur,
                toast.shadow_color,
                toast.shadow_alpha_percent,
            ),
            TOAST_SHADOW_DEFAULT
        );
    }
}

#[cfg(test)]
mod xfce_theme_tokens {
    use super::xfce_rules;

    /// The XFCE sheet follows the active GTK theme: the generated CSS resolves
    /// themed surfaces from symbolic tokens, never from frozen Greybird hexes.
    #[test]
    fn xfce_rules_use_theme_tokens_not_greybird_hex() {
        let css = xfce_rules();
        for token in [
            "@theme_bg_color",
            "@theme_fg_color",
            "@theme_base_color",
            "@theme_selected_bg_color",
            "@borders",
        ] {
            assert!(css.contains(token), "missing GTK theme token {token}");
        }
        let lower = css.to_lowercase();
        for hex in [
            "#cecece", "#3b3e3f", "#dae0e6", "#222222", "#fcfcfc", "#2d2e30", "#b1b7bd", "#b8bdc1",
            "#5f5f5f", "#3c3c3c", "#eeeeec",
        ] {
            assert!(
                !lower.contains(hex),
                "frozen Greybird hex {hex} in generated CSS"
            );
        }
    }
}

#[cfg(test)]
mod xfce_surfaces {
    use super::super::palette::GtkThemePalette;
    use super::{DrawnValues, PreviewColor, xfce_rules};
    use tessera_ui::Design;

    fn background(selector: &str) -> Option<String> {
        xfce_rules().split('}').find_map(|rule| {
            let (selectors, body) = rule.split_once('{')?;
            if !selectors.split(',').any(|s| s.trim() == selector) {
                return None;
            }
            body.split(';').find_map(|property| {
                property
                    .trim()
                    .strip_prefix("background-color:")
                    .map(|value| value.trim().to_owned())
            })
        })
    }

    #[test]
    fn dark_layout_detail_uses_the_theme_base() {
        let fill = background(
            "window.tessera-preferences.tessera-xfce.tessera-dark .tessera-drawn-card.tessera-detail",
        );
        let look = DrawnValues::for_design(Design::Xfce);
        assert_eq!(fill, GtkThemePalette::native_css(look.dark_detail_fill));
        let page = [59.0, 62.0, 63.0];
        let ink = [238.0, 238.0, 236.0];
        let base = [45.0, 46.0, 48.0];
        let painted = match fill.as_deref() {
            Some("@theme_base_color") => base,
            Some("@theme_bg_color") => page,
            None => std::array::from_fn(|i| page[i] + 0.06 * (ink[i] - page[i])),
            other => panic!("unexpected detail fill {other:?}"),
        };
        assert_eq!(painted, base);
        assert!(tessera_ui::wcag::contrast_ratio(ink, painted) >= 4.5);
    }

    #[test]
    fn owner_sheet_shades_both_page_colours() {
        let fill =
            background("window.tessera-preferences.tessera-xfce .tessera-owner-dialog-backdrop");
        let look = DrawnValues::for_design(Design::Xfce);
        let PreviewColor(r, g, b) = look.sheet_backdrop;
        let alpha = f64::from(look.sheet_backdrop_percent) / 100.0;
        assert_eq!(fill, Some(format!("alpha(rgb({r}, {g}, {b}), {alpha})")));
        for (page, expected) in [
            ([206, 206, 206], [124, 124, 124]),
            ([59, 62, 63], [35, 37, 38]),
        ] {
            let painted: [u8; 3] = std::array::from_fn(|i| {
                (f64::from(page[i]) * (1.0 - alpha) + f64::from([r, g, b][i]) * alpha).round() as u8
            });
            assert_eq!(painted, expected);
        }
    }
}

#[cfg(test)]
mod secondary_label_paint {
    use super::xfce_rules;

    /// The accent rule owns the colour and the opacity of a secondary label; the base sheet
    /// keeps only its size. A base sheet that paints them too brings the theme's dim label back
    /// over the readable one whenever it is re-installed at the accent's priority, in silence.
    #[test]
    fn the_base_sheet_leaves_the_secondary_colour_and_opacity_to_the_accent_rule() {
        let css = xfce_rules();
        let body = css
            .split_once("label.tessera-secondary")
            .expect("the base sheet sizes the secondary label")
            .1
            .split_once('{')
            .expect("a rule body")
            .1
            .split_once('}')
            .expect("the rule body ends")
            .0;
        for paint in ["color:", "opacity:"] {
            assert!(
                !body.contains(paint),
                "the base sheet paints {paint} on a secondary label, one re-install away from unreadable text: {body}"
            );
        }
        assert!(
            body.contains("font-size:"),
            "the base sheet keeps the size: {body}"
        );
    }
}
