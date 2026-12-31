// SPDX-License-Identifier: GPL-3.0-or-later
//! Every leaf of a [`DrawnValues`] as a (path, `Debug`) pair, and every semantic name a
//! provider translates: what the probe compares before and after one edit.

use std::fmt::Debug;

use crate::hud::HudCard;
use crate::toolkit::drawn::{
    BadgeValues, CardFill, CardValues, DiagramValues, DrawnValues, FieldValues, KeycapValues,
    NavBadgeValues, Padding, PictureValues, PreviewValues, ScreenValues, SmallValues, TagValues,
    ThumbnailValues, TitleBarValues, ToastValues, WellValues, WindowBarValues, WindowStyleValues,
};
use crate::toolkit::names::{Color, ControlSize, Measure, Spacing, Text};

macro_rules! leaves {
    ($out:ident, $path:expr, $ty:ident { $($f:ident),* $(; skip $($s:ident),+)? } = $e:expr) => {{
        let $ty { $($f,)* $($($s: _,)+)? } = $e;
        $( $out.push((concat!($path, ".", stringify!($f)), format!("{:?}", $f))); )*
    }};
}
macro_rules! scheme_leaves {
    ($out:ident, $path:literal, $e:expr) => {{
        let SchemeValues { accent_soft, accent_soft_ink, danger, failure, toast, preview, picture, page, inset_fill, field, button_face, checkbox_face } = $e;
        leaves!($out, concat!($path, ".toast"), ToastColors { background, error_background, text } = toast);
        $out.push((concat!($path, ".accent_soft"), format!("{:?}", accent_soft)));
        $out.push((concat!($path, ".accent_soft_ink"), format!("{:?}", accent_soft_ink)));
        leaves!($out, concat!($path, ".failure"), ColorPair { foreground, background } = failure);
        leaves!($out, concat!($path, ".preview"), PreviewPalette { canvas, ink, canvas_stroke; skip window, accent } = preview);
        leaves!($out, concat!($path, ".preview.window"), WindowColors { fill, stroke, dots } = preview.window);
        leaves!($out, concat!($path, ".preview.accent"), WindowColors { fill, stroke, dots } = preview.accent);
        leaves!($out, concat!($path, ".picture"), PictureColors { face, bar, backdrop_top, backdrop_bottom, outline } = picture);
        $out.push((concat!($path, ".danger"), format!("{danger:?}")));
        $out.push((concat!($path, ".page"), format!("{page:?}")));
        $out.push((concat!($path, ".inset_fill"), format!("{inset_fill:?}")));
        $out.push((concat!($path, ".field"), format!("{field:?}")));
        leaves!($out, concat!($path, ".button_face"), ControlFace { fill, border, border_width, shadow_alpha, shadow_blur, shadow_offset_y } = button_face);
        leaves!($out, concat!($path, ".checkbox_face"), ControlFace { fill, border, border_width, shadow_alpha, shadow_blur, shadow_offset_y } = checkbox_face);
    }};
}

mod controls;

/// Every leaf of `values` as a (path, `Debug`) pair. Each struct is destructured without `..`,
/// so a field added to a drawn type fails to compile here until it is listed, and so is given a
/// [`DrawnValues::PROBE`] value (the probe test fails on a leaf equal to its default).
pub fn drawn_leaves(values: &DrawnValues) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    chrome_leaves(values, &mut out);
    controls::control_leaves(values, &mut out);
    out
}

/// The leaves of the HUD, diagram, preview, picture, card, banner and page values.
fn chrome_leaves(values: &DrawnValues, out: &mut Vec<(&'static str, String)>) {
    let DrawnValues {
        sheet_anchor,
        dark_detail_fill,
        sheet_backdrop_percent,
        sheet_backdrop,
        hud,
        diagram,
        preview,
        picture,
        thumbnail,
        screen,
        card,
        whole_list_row_size,
        form_rows_stack,
        toast,
        banner,
        banner_icon_size,
        banner_icon_gap,
        notice_fill_percent,
        page_padding,
        page_padding_compact,
        page_padding_block,
        page_compact_top,
        page_gap,
        group_heading_gap,
        chip_padding,
        notice_outline_percent,
        pill,
        chip,
        window_bar,
        keycap,
        field,
        well,
        sidebar_item: _,
        sidebar_separator: _,
        areas: _,
        layouts: _,
        rules: _,
        shortcut_row: _,
        read_row: _,
        segmented_gap,
        identity: _,
        sidebar_selection: _,
        tray_thumbnail: _,
        menu: _,
        notice: _,
        dimmed_opacity: _,
        disabled_opacity: _,
        drop_down_rows: _,
        choice_row_min_height: _,
        button_min_height: _,
        button_padding_inline: _,
        button_gap: _,
        button_icon_size: _,
        nav_font_size: _,
        group_heading_font_size: _,
        button_font_size: _,
        group_heading_line_height: _,
        button_padding_block: _,
        button_radius: _,
        spin_min_height: _,
        switch_width: _,
        switch_height: _,
        scale_min_height: _,
        group_heading_weight: _,
        page_heading_weight: _,
        sidebar_caption_weight: _,
        weights: _,
        sidebar_caption_percent: _,
        sidebar_keycap,
        nav_badge,
        control_radius: _,
        checkbox_radius: _,
        primary_button_fill_alpha: _,
        dark: _,
        light: _,
    } = *values;
    out.push(("sheet_anchor", format!("{sheet_anchor:?}")));
    out.push(("whole_list_row_size", format!("{whole_list_row_size:?}")));
    out.push(("form_rows_stack", format!("{form_rows_stack:?}")));
    out.push(("dark_detail_fill", format!("{dark_detail_fill:?}")));
    out.push((
        "sheet_backdrop_percent",
        format!("{sheet_backdrop_percent:?}"),
    ));
    out.push(("sheet_backdrop", format!("{sheet_backdrop:?}")));
    out.push(("segmented_gap", format!("{segmented_gap:?}")));
    leaves!(
        out,
        "hud",
        HudCard {
            radius,
            padding_top,
            padding_right,
            padding_bottom,
            padding_left,
            spacing,
            line_gap,
            border_width,
            background,
            text,
            title_font_size,
            title_font_weight,
            detail,
            detail_font_size,
            detail_font_weight,
            shadow_offset_y,
            shadow_blur,
            shadow,
            badge_outside,
            sign,
            sign_gap,
            warning,
            failure,
            thumbnail_width,
            thumbnail_radius,
            thumbnail_background,
            tile_border,
            tile_border_width,
            tile_fill,
            main_tile,
            tile_radius,
            floating_tile_dash,
            vertical_center_percent,
            fade_in_ms,
            fade_in_scale_percent,
            fade_in_curve
        } = hud
    );
    leaves!(
        out,
        "diagram",
        DiagramValues {
            width,
            height,
            frame_radius,
            stroke,
            dash,
            line_ends
        } = diagram
    );
    leaves!(out, "preview", PreviewValues { area, canvas_padding, canvas_radius, window_gap, window_radius, window_stroke, spacing_windows; skip title_bar } = preview);
    leaves!(
        out,
        "preview.title_bar",
        TitleBarValues {
            line_y,
            line_height,
            line_opacity
        } = preview.title_bar
    );
    leaves!(out, "picture", PictureValues { canvas_ink, canvas_radius, title_top, title_thickness, title_min_width, title_clearance, big_from; skip big, small, badge } = picture);
    leaves!(
        out,
        "picture.big",
        WindowStyleValues {
            border,
            radius,
            title_line
        } = picture.big
    );
    leaves!(
        out,
        "picture.small",
        WindowStyleValues {
            border,
            radius,
            title_line
        } = picture.small
    );
    leaves!(
        out,
        "picture.badge",
        BadgeValues {
            right,
            bottom,
            text,
            padding,
            height,
            radius,
            weight
        } = picture.badge
    );
    leaves!(
        out,
        "thumbnail",
        ThumbnailValues {
            spacing,
            floating_max,
            floating_start,
            floating_step,
            floating_size,
            shadow_layers,
            shadow_offset,
            shadow_growth,
            shadow_alpha,
            shadow_color,
            dash,
            letter,
            letter_weight
        } = thumbnail
    );
    leaves!(
        out,
        "screen",
        ScreenValues {
            width,
            height,
            padding,
            radius,
            ring_ink,
            ring_stroke,
            gradient_start,
            gradient_end,
            bar,
            bar_logical,
            bar_gap,
            bar_radius,
            bar_ink
        } = screen
    );
    leaves!(
        out,
        "card",
        CardValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            margin;
            skip fill
        } = card
    );
    leaves!(out, "card.fill", CardFill { light, dark } = card.fill);
    leaves!(
        out,
        "toast",
        ToastValues {
            pill_radius,
            gap,
            padding_block,
            padding_start,
            padding_end,
            edge_gap,
            max_width_percent,
            shadow_offset_y,
            shadow_blur,
            shadow_alpha_percent,
            shadow_color,
            action_min_height,
            action_weight,
            action_fill_alpha_percent,
            action_padding_inline
        } = toast
    );
    leaves!(
        out,
        "banner",
        CardValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            margin;
            skip fill
        } = banner
    );
    leaves!(out, "banner.fill", CardFill { light, dark } = banner.fill);
    out.push(("banner_icon_size", format!("{banner_icon_size:?}")));
    out.push(("banner_icon_gap", format!("{banner_icon_gap:?}")));
    out.push(("notice_fill_percent", format!("{notice_fill_percent:?}")));
    out.push(("page_padding", format!("{page_padding:?}")));
    out.push(("page_padding_compact", format!("{page_padding_compact:?}")));
    out.push(("page_padding_block", format!("{page_padding_block:?}")));
    out.push(("page_compact_top", format!("{page_compact_top:?}")));
    out.push(("page_gap", format!("{page_gap:?}")));
    out.push(("group_heading_gap", format!("{group_heading_gap:?}")));
    out.push(("chip_padding", format!("{chip_padding:?}")));
    out.push((
        "notice_outline_percent",
        format!("{notice_outline_percent:?}"),
    ));
    leaves!(
        out,
        "pill",
        SmallValues {
            radius,
            padding_block,
            padding_inline,
            border_width
        } = pill
    );
    leaves!(
        out,
        "chip",
        SmallValues {
            radius,
            padding_block,
            padding_inline,
            border_width
        } = chip
    );
    leaves!(
        out,
        "window_bar",
        WindowBarValues {
            min_height,
            border_bottom_width,
            caption_width,
            caption_height
        } = window_bar
    );
    leaves!(out, "keycap", KeycapValues { bottom_border_width, fill, dark_face, ink, weight, text_percent, line_height_percent, gap; skip shape } = keycap);
    leaves!(
        out,
        "keycap.shape",
        SmallValues {
            radius,
            padding_block,
            padding_inline,
            border_width
        } = keycap.shape
    );
    leaves!(out, "sidebar_keycap", KeycapValues { bottom_border_width, fill, dark_face, ink, weight, text_percent, line_height_percent, gap; skip shape } = sidebar_keycap);
    leaves!(
        out,
        "sidebar_keycap.shape",
        SmallValues {
            radius,
            padding_block,
            padding_inline,
            border_width
        } = sidebar_keycap.shape
    );
    leaves!(out, "nav_badge", NavBadgeValues { fill_alpha_percent, info_fill_alpha_percent, failure_fill; skip pill } = nav_badge);
    leaves!(
        out,
        "nav_badge.pill",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = nav_badge.pill
    );
    leaves!(out, "field", FieldValues { border_width; skip padding } = field);
    leaves!(
        out,
        "field.padding",
        Padding { block, inline } = field.padding
    );
    let WellValues { note, report, code } = well;
    leaves!(out, "well.note", Padding { block, inline } = note);
    leaves!(out, "well.report", Padding { block, inline } = report);
    leaves!(
        out,
        "well.code",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = code
    );
}

/// Every semantic name of `names.rs` a provider translates, as (enum, variant) (`DrawnText` is
/// not one: `DrawnValues` holds its value).
pub fn all_names() -> Vec<(&'static str, String)> {
    fn of<T: Debug>(enum_name: &'static str, all: &[T]) -> Vec<(&'static str, String)> {
        all.iter()
            .map(|name| (enum_name, format!("{name:?}")))
            .collect()
    }
    [
        of("Spacing", Spacing::ALL),
        of("ControlSize", ControlSize::ALL),
        of("Text", Text::ALL),
        of("Color", Color::ALL),
        of("Measure", Measure::ALL),
    ]
    .concat()
}
