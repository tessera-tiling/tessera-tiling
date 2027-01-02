// SPDX-License-Identifier: GPL-3.0-or-later
//! The leaves of the controls, the sidebar, the areas, the menus and the two schemes.

use crate::preview::PreviewPalette;
use crate::preview::WindowColors;
use crate::toolkit::drawn::{
    AreasValues, ColorPair, ControlFace, ControlWeights, DrawnValues, LayoutsValues, LookBox,
    MenuValues, NoticeValues, Padding, PictureColors, RulesValues, SchemeValues, SidebarItemValues,
    SidebarSelectionValues, SidebarSeparatorValues, TagValues, ToastColors,
};

/// The leaves of the controls, the sidebar, the areas, the menus and the two schemes.
pub(super) fn control_leaves(values: &DrawnValues, out: &mut Vec<(&'static str, String)>) {
    let DrawnValues {
        sheet_anchor: _,
        sheet_backdrop: _,
        sheet_backdrop_percent: _,
        dark_detail_fill: _,
        hud: _,
        diagram: _,
        preview: _,
        picture: _,
        thumbnail: _,
        screen: _,
        card: _,
        whole_list_row_size: _,
        form_rows_stack: _,
        toast: _,
        banner: _,
        banner_icon_size: _,
        banner_icon_gap: _,
        notice_fill_percent: _,
        page_padding: _,
        page_padding_compact: _,
        page_padding_block: _,
        page_compact_top: _,
        page_gap: _,
        group_heading_gap: _,
        chip_padding: _,
        notice_outline_percent: _,
        pill: _,
        chip: _,
        window_bar: _,
        keycap: _,
        field: _,
        well: _,
        sidebar_item,
        sidebar_separator,
        areas,
        layouts,
        rules,
        shortcut_row,
        read_row,
        segmented_gap: _,
        identity,
        sidebar_selection,
        tray_thumbnail,
        menu,
        notice,
        dimmed_opacity,
        disabled_opacity,
        drop_down_rows,
        choice_row_min_height,
        button_min_height,
        button_padding_inline,
        button_gap,
        button_icon_size,
        nav_font_size,
        group_heading_font_size,
        button_font_size,
        group_heading_line_height,
        button_padding_block,
        button_radius,
        spin_min_height,
        switch_width,
        switch_height,
        scale_min_height,
        group_heading_weight,
        page_heading_weight,
        sidebar_caption_weight,
        weights,
        sidebar_caption_percent,
        sidebar_keycap: _,
        nav_badge: _,
        control_radius,
        checkbox_radius,
        primary_button_fill_alpha,
        dark,
        light,
    } = *values;
    leaves!(out, "sidebar_item", SidebarItemValues { min_height, gap, radius; skip padding } = sidebar_item);
    leaves!(
        out,
        "sidebar_item.padding",
        Padding { block, inline } = sidebar_item.padding
    );
    leaves!(
        out,
        "sidebar_separator",
        SidebarSeparatorValues {
            thickness,
            gap_above,
            gap_below,
            inset
        } = sidebar_separator
    );
    leaves!(
        out,
        "areas",
        AreasValues {
            card_padding,
            card_gap,
            selected_border_width,
            thumbnail_radius,
            thumbnail_aspect,
            tall_aspect,
            tall_max_height,
            row_min_height,
            row_padding_block,
            row_padding_inline,
            row_gap,
            tile_radius,
            filter_width,
            empty_padding_block,
            empty_padding_inline,
            bar_gap,
            bar_padding_block,
            bar_padding_start,
            bar_padding_end,
            bar_outline_width,
            bar_shadow_offset_y,
            bar_shadow_blur,
            bar_shadow_alpha_percent,
            bar_shadow_color,
            monitor_name_weight,
            monitor_scope_weight;
            skip tag, here
        } = areas
    );
    leaves!(
        out,
        "layouts",
        LayoutsValues {
            row_padding_block,
            row_padding_inline,
            row_gap,
            row_thumbnail_width,
            selected_fill_percent,
            cycle_min_height,
            add_padding_block,
            add_padding_inline,
            add_gap,
            add_text_weight,
            column_gap,
            detail_padding,
            detail_gap,
            head_gap,
            knobs_gap,
            knobs_padding_top,
            knob_gap,
            knob_min_height,
            actions_padding_top,
            actions_gap_block,
            actions_gap_inline,
            action_padding_inline,
            stepper_button,
            stepper_value_min_width,
            matrix_row_padding_block,
            matrix_row_padding_inline,
            matrix_head_padding_block,
            matrix_column_gap,
            matrix_name_min_width,
            matrix_monitor_weight_tenths,
            cell_gap,
            cell_thumbnail_width,
            cell_label_min_width,
            catalog_card_min_width,
            catalog_gap,
            catalog_padding,
            catalog_name_gap
        } = layouts
    );
    leaves!(
        out,
        "areas.tag",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = areas.tag
    );
    leaves!(
        out,
        "areas.here",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = areas.here
    );
    leaves!(
        out,
        "shortcut_row",
        LookBox {
            padding_inline,
            padding_block,
            gap,
            min_height
        } = shortcut_row
    );
    leaves!(
        out,
        "read_row",
        LookBox {
            padding_inline,
            padding_block,
            gap,
            min_height
        } = read_row
    );
    leaves!(
        out,
        "identity",
        LookBox {
            padding_inline,
            padding_block,
            gap,
            min_height
        } = identity
    );
    leaves!(
        out,
        "rules",
        RulesValues {
            tester_padding,
            tester_gap,
            tester_title_height,
            tester_title_weight,
            verdict_fill_alpha_percent,
            verdict_label_weight,
            verdict_padding_block,
            verdict_padding_inline,
            verdict_gap,
            verdict_line_gap,
            verdict_line_height,
            row_min_height,
            row_padding_block,
            row_padding_inline,
            row_gap,
            copy_gap_line,
            copy_gap_part,
            when_gap,
            order_width,
            effect_gap,
            reach_padding_block,
            reach_padding_inline,
            reach_text_percent,
            reach_list_indent,
            reach_list_marker,
            reach_list_gap,
            form_gap,
            form_field_gap,
            form_heading_percent,
            form_heading_weight,
            form_heading_gap,
            form_line_gap,
            form_app_line_gap,
            form_actions_gap;
            skip code, effect
        } = rules
    );
    leaves!(
        out,
        "rules.code",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = rules.code
    );
    leaves!(
        out,
        "rules.effect",
        TagValues {
            radius,
            padding_block,
            padding_inline,
            border_width,
            text_percent,
            text_weight
        } = rules.effect
    );
    leaves!(
        out,
        "sidebar_selection",
        SidebarSelectionValues {
            fill_inset_inline,
            fill_inset_block,
            bar_width,
            bar_inset,
            bar_reference_row,
            radius,
            fill,
            fill_alpha_light,
            fill_alpha_dark,
            bar,
            text,
            weight
        } = sidebar_selection
    );
    out.push(("tray_thumbnail", format!("{tray_thumbnail:?}")));
    out.push(("dimmed_opacity", format!("{dimmed_opacity:?}")));
    out.push(("disabled_opacity", format!("{disabled_opacity:?}")));
    out.push(("drop_down_rows", format!("{drop_down_rows:?}")));
    out.push((
        "choice_row_min_height",
        format!("{choice_row_min_height:?}"),
    ));
    out.push(("button_min_height", format!("{button_min_height:?}")));
    out.push((
        "button_padding_inline",
        format!("{button_padding_inline:?}"),
    ));
    out.push(("button_gap", format!("{button_gap:?}")));
    out.push(("button_icon_size", format!("{button_icon_size:?}")));
    out.push(("nav_font_size", format!("{nav_font_size:?}")));
    out.push((
        "group_heading_font_size",
        format!("{group_heading_font_size:?}"),
    ));
    out.push(("button_font_size", format!("{button_font_size:?}")));
    out.push((
        "group_heading_line_height",
        format!("{group_heading_line_height:?}"),
    ));
    out.push(("button_padding_block", format!("{button_padding_block:?}")));
    out.push(("button_radius", format!("{button_radius:?}")));
    out.push(("spin_min_height", format!("{spin_min_height:?}")));
    out.push(("switch_width", format!("{switch_width:?}")));
    out.push(("switch_height", format!("{switch_height:?}")));
    out.push(("scale_min_height", format!("{scale_min_height:?}")));
    out.push(("group_heading_weight", format!("{group_heading_weight:?}")));
    out.push(("page_heading_weight", format!("{page_heading_weight:?}")));
    out.push((
        "sidebar_caption_weight",
        format!("{sidebar_caption_weight:?}"),
    ));
    out.push((
        "sidebar_caption_percent",
        format!("{sidebar_caption_percent:?}"),
    ));
    out.push(("control_radius", format!("{control_radius:?}")));
    out.push(("checkbox_radius", format!("{checkbox_radius:?}")));
    out.push((
        "primary_button_fill_alpha",
        format!("{primary_button_fill_alpha:?}"),
    ));
    leaves!(
        out,
        "weights",
        ControlWeights {
            button,
            selected_segment,
            row_title,
            form_row_title,
            stacked_row_title,
            fold_title
        } = weights
    );
    leaves!(
        out,
        "notice",
        NoticeValues {
            timeout_ms,
            action_timeout_ms
        } = notice
    );
    leaves!(
        out,
        "menu",
        MenuValues {
            tile_radius,
            backdrop,
            backdrop_alpha,
            badge_text_size,
            badge_text_weight,
            thumbnail_radius,
            thumbnail_width,
            tile_border_width
        } = menu
    );
    scheme_leaves!(out, "dark", dark);
    scheme_leaves!(out, "light", light);
}
