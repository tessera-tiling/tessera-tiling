// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values every design starts from.

use super::*;

impl DrawnValues {
    /// The values every system shares; [`Self::for_design`] changes some of them for a system.
    pub const DEFAULT: Self = Self {
        whole_list_row_size: super::super::layout::SizeRule::AtLeast(
            super::super::names::Measure::MinRowHeight,
        ),
        form_rows_stack: None,
        sheet_anchor: super::super::layout::Anchor::Center,
        sheet_backdrop: PreviewColor(0, 0, 0),
        sheet_backdrop_percent: 0,
        dark_detail_fill: ColorSpec::role(Color::Card),
        hud: HUD_CARD,
        diagram: DiagramValues {
            width: DIAGRAM_WIDTH,
            height: DIAGRAM_HEIGHT,
            frame_radius: diagram::FRAME_RADIUS,
            stroke: diagram::STROKE,
            dash: diagram::DASH,
            // `stroke-linecap` and `stroke-linejoin: round`
            line_ends: LineEnds::Round,
        },
        preview: PreviewValues {
            area: PREVIEW_AREA,
            canvas_padding: CANVAS_PADDING,
            canvas_radius: CANVAS_RADIUS,
            window_gap: preview::WINDOW_GAP,
            window_radius: preview::WINDOW_RADIUS,
            window_stroke: preview::WINDOW_STROKE,
            spacing_windows: 3,
            title_bar: TitleBarValues {
                line_y: 8.0,
                line_height: 0.5,
                line_opacity: 0.45,
            },
        },
        picture: PictureValues {
            canvas_ink: 0.07,
            canvas_radius: 6.0,
            title_top: 11.0,
            title_thickness: 1.5,
            title_min_width: 15.0,
            title_clearance: 3.0,
            big: WindowStyleValues {
                border: 2.0,
                radius: 7.0,
                title_line: true,
            },
            small: WindowStyleValues {
                border: 1.5,
                radius: 4.0,
                title_line: false,
            },
            big_from: 140.0,
            badge: BadgeValues {
                right: 5.0,
                bottom: 4.0,
                text: 10.0,
                padding: 5.0,
                height: 14.0,
                radius: 8.0,
                weight: Weight::Semibold,
            },
        },
        thumbnail: ThumbnailValues {
            spacing: 12,
            floating_max: 3,
            floating_start: (0.58, 0.46),
            floating_step: (0.09, 0.08),
            floating_size: (0.34, 0.42),
            shadow_layers: 3,
            shadow_offset: 3.0,
            shadow_growth: 3.0,
            shadow_alpha: 0.05,
            shadow_color: PreviewColor(0, 0, 0),
            dash: (4.0, 3.0),
            letter: 10.0,
            letter_weight: Weight::Bold,
        },
        screen: ScreenValues {
            width: 420,
            height: 270,
            padding: 10.0,
            radius: 10.0,
            ring_ink: 0.12,
            ring_stroke: 1.0,
            gradient_start: 0.22,
            gradient_end: 0.20,
            bar: 9.0,
            bar_logical: 6.0,
            bar_gap: 6.0,
            bar_radius: 3.0,
            bar_ink: 0.55,
        },
        card: CARD,
        toast: ToastValues {
            pill_radius: 99,
            gap: 12,
            padding_block: 9,
            padding_start: 16,
            padding_end: 10,
            edge_gap: 18,
            max_width_percent: 100,
            // `box-shadow: 0 10px 30px #0006`
            shadow_offset_y: 10,
            shadow_blur: 30,
            shadow_alpha_percent: 40,
            shadow_color: PreviewColor(0, 0, 0),
            // `.toast button`: `#fff2`, `min-height: 28px`, `font-weight: 600`
            action_min_height: 28,
            action_weight: Weight::Semibold,
            action_fill_alpha_percent: 13,
            action_padding_inline: 12,
        },
        // `.banner`: `padding: 12px 14px`, a full-width strip: the space around it
        // is the gap before it and the one after it, not a margin; the frame is the card's.
        banner: CardValues {
            padding_block: 12,
            padding_inline: 14,
            margin: 0,
            ..CARD
        },
        banner_icon_size: 18,
        banner_icon_gap: 12,
        notice_fill_percent: 0,
        page_padding: 16,
        page_padding_compact: 16,
        page_padding_block: 16,
        page_compact_top: 56,
        page_gap: 12,
        group_heading_gap: 8,
        chip_padding: 32,
        notice_outline_percent: 0,
        pill: SmallValues {
            radius: 99,
            padding_block: 4,
            padding_inline: 12,
            border_width: 0,
        },
        // `.chip-btn`: a pill in every design.
        chip: SmallValues {
            radius: 99,
            padding_block: 3,
            padding_inline: 9,
            border_width: 1,
        },
        // `kbd, .key`
        keycap: KeycapValues {
            shape: SmallValues {
                radius: 5,
                padding_block: 2,
                padding_inline: 7,
                border_width: 1,
            },
            bottom_border_width: 2,
            fill: Color::Field,
            dark_face: None,
            ink: Color::Text,
            weight: Weight::Medium,
            text_percent: 85,
            line_height_percent: 140,
            gap: 4,
        },
        // `.titlebar`, `.caption span`
        window_bar: WindowBarValues {
            min_height: 46,
            border_bottom_width: 0,
            caption_width: 44,
            caption_height: 30,
        },
        // `.nav-badge`: `padding: 1px 6px`, `border-radius: 99px`, `font-size: .74em`,
        // `font-weight: 600`, no border; `.warn`, `.error`, `.ok` at 18%, the brand at 16%.
        nav_badge: NavBadgeValues {
            pill: TagValues {
                radius: 99,
                padding_block: 1,
                padding_inline: 6,
                border_width: 0,
                text_percent: 74,
                text_weight: Weight::Semibold,
            },
            fill_alpha_percent: 18,
            info_fill_alpha_percent: 16,
            failure_fill: [
                PreviewColor(0xc3, 0x42, 0x3f),
                PreviewColor(0xe5, 0x80, 0x7d),
            ],
        },
        // `.sidebar kbd`: the hint that focuses the search box.
        sidebar_keycap: KeycapValues {
            shape: SmallValues {
                radius: 5,
                padding_block: 1,
                padding_inline: 5,
                border_width: 1,
            },
            bottom_border_width: 1,
            fill: Color::Field,
            dark_face: None,
            ink: Color::SecondaryText,
            weight: Weight::Medium,
            text_percent: 72,
            line_height_percent: 140,
            gap: 4,
        },
        // `.window input`
        field: FieldValues {
            padding: Padding {
                block: 5,
                inline: 9,
            },
            border_width: 1,
        },
        // `.reach`, `.report`, `.codeline code`
        well: WellValues {
            note: Padding {
                block: 10,
                inline: 12,
            },
            report: Padding {
                block: 12,
                inline: 12,
            },
            code: TagValues {
                radius: CONTROL_RADIUS,
                padding_block: 7,
                padding_inline: 10,
                border_width: 0,
                // `.codeline code { font: .9em }`.
                text_percent: 90,
                text_weight: Weight::Regular,
            },
        },
        // `.nav-item`
        sidebar_item: SidebarItemValues {
            min_height: 34,
            padding: Padding {
                block: 6,
                inline: 10,
            },
            gap: 10,
            radius: CONTROL_RADIUS,
        },
        // `.nav-sep` in `.sidebar`: the line's margin (8 above, 2 below) plus the column's
        // 2px gap. A design whose sidebar column has no gap overrides it.
        sidebar_separator: SidebarSeparatorValues {
            thickness: 1,
            gap_above: 10,
            gap_below: 4,
            inset: 10,
        },
        areas: DEFAULT_AREAS,
        layouts: DEFAULT_LAYOUTS,
        // `.sc-row { gap: 12px; padding: 9px 14px; min-height: 52px }`
        shortcut_row: LookBox {
            padding_inline: 14,
            padding_block: 9,
            gap: Some(12),
            min_height: Some(52),
        },
        // `.welcome-body .list .row { padding-block: 6px }` holds a line of text, and a key cap
        // (`kbd`) reaches 2 px into the padding on both sides: 4 px stay around the cap.
        read_row: LookBox {
            padding_inline: 14,
            padding_block: 4,
            gap: Some(12),
            min_height: Some(31),
        },
        segmented_gap: None,
        // `.about { padding: 18px }`
        identity: LookBox {
            padding_inline: 18,
            padding_block: 18,
            gap: None,
            min_height: None,
        },
        rules: DEFAULT_RULES,
        sidebar_selection: SidebarSelectionValues {
            fill_inset_inline: 4,
            fill_inset_block: 0,
            bar_width: 3,
            bar_inset: 10,
            bar_reference_row: 38,
            radius: 4,
            // `--sel` of the Windows block: `#0000000f` (light), `#ffffff14` (dark).
            fill: Color::Text,
            fill_alpha_light: 0x0F,
            fill_alpha_dark: 0x14,
            bar: Color::Accent,
            text: Color::Text,
            // `.nav-item[aria-current=page]`
            weight: Weight::Semibold,
        },
        tray_thumbnail: PREVIEW_AREA,
        menu: MenuValues {
            tile_radius: 2.0,
            // The one neutral grey, the same in both schemes: the translucent scrim behind the
            // menu tiles, not a theme color.
            backdrop: PreviewColor(0x88, 0x88, 0x88),
            backdrop_alpha: 0.2,
            badge_text_size: 8.0,
            badge_text_weight: Weight::Semibold,
            thumbnail_radius: 3.0,
            thumbnail_width: tessera_core::shell::INDICATOR_IMAGE_WIDTH as f64,
            tile_border_width: 1.0,
        },
        notice: NoticeValues {
            timeout_ms: 2500,
            // `HUD_MS` of the prototype.
            action_timeout_ms: 8000,
        },
        // A rule that is off is drawn faded.
        dimmed_opacity: 0.6,
        disabled_opacity: 0.5,
        drop_down_rows: 8,
        // `.window select { min-height: 32px }`, the shared block.
        choice_row_min_height: 32,
        // `.btn { min-height: 32px }`, the shared block.
        button_min_height: 32,
        primary_button_fill_alpha: 0,
        // `.btn { padding: 5px 13px }`, the shared block. KDE does not override it.
        button_padding_inline: 13,
        // `.btn { gap: 7px }`, the shared block.
        button_gap: 7,
        // `.window svg.ic { width: 18px; height: 18px }`, the arrow after a button's words.
        button_icon_size: 18,
        nav_font_size: 15,
        group_heading_font_size: 15,
        button_font_size: 15.0,
        group_heading_line_height: 21.75,
        button_padding_block: 5,
        button_radius: 8,
        spin_min_height: 33.75,
        switch_width: 46,
        switch_height: 26,
        scale_min_height: 16,
        // `.group>h3`, `.page-head h2`
        group_heading_weight: Weight::Heading,
        page_heading_weight: Weight::Heading,
        // `.nav-caption`
        sidebar_caption_weight: Weight::Heading,
        weights: ControlWeights {
            button: Weight::Medium,
            selected_segment: Weight::Semibold,
            row_title: Weight::Medium,
            form_row_title: Weight::Medium,
            stacked_row_title: Weight::Medium,
            fold_title: Weight::Medium,
        },
        // `.nav-caption { font-size: .78em }`
        sidebar_caption_percent: 78,
        // `.window` `--r-ctl`
        control_radius: CONTROL_RADIUS,
        // Sampled from the prototype capture (Chrome's own check box): 2 px.
        checkbox_radius: 2,
        dark: SchemeValues {
            accent_soft: ColorSpec::role(Color::Accent).mixed(Color::WindowBackground, 80),
            accent_soft_ink: ColorSpec::role(Color::Accent).mixed(Color::Text, 25),
            danger: ColorSpec::role(Color::Danger),
            failure: ColorPair {
                foreground: ColorSpec::role(Color::Danger),
                background: ColorSpec::role(Color::Card),
            },
            toast: ToastColors {
                // The pill is the same in both schemes (`.toast` has no dark rule)
                background: ColorSpec::role(Color::ToastFill),
                error_background: ColorSpec::role(Color::ToastErrorFill),
                text: ColorSpec::role(Color::OnOverlay),
            },
            preview: PALETTE_DARK,
            page: Some(ColorSpec::role(Color::WindowBackground)),
            // Dark inset: white at 7% over the sheet #202020 = #2d2d2d; light: white.
            inset_fill: ColorSpec::role(Color::Inset),
            // `--field`: #ffffff0f over the card #2b2b2b = #383838; light: #ffffffb3 over #fbfbfb = #fefefe.
            field: ColorSpec::role(Color::Field),
            button_face: ControlFace {
                fill: ColorSpec::role(Color::Card),
                border: ColorSpec::role(Color::Separator),
                border_width: 1.0,
                shadow_alpha: 0.2,
                shadow_blur: 1.5,
                shadow_offset_y: 0.5,
            },
            checkbox_face: ControlFace {
                fill: ColorSpec::role(Color::Card).mixed(Color::OnOverlay, 8),
                border: ColorSpec::role(Color::SecondaryText).alpha(38),
                border_width: 1.0,
                shadow_alpha: 0.0,
                shadow_blur: 0.0,
                shadow_offset_y: 0.0,
            },
            picture: PictureColors {
                face: Some(role_color(Color::Card.srgb(true))),
                bar: role_color(Color::SecondaryText.srgb(true)),
                backdrop_top: role_color(blend(
                    Color::WindowBackground.srgb(true),
                    Color::Accent.srgb(true),
                    15,
                )),
                backdrop_bottom: role_color(blend(
                    Color::WindowBackground.srgb(true),
                    Color::Accent.srgb(true),
                    25,
                )),
                outline: role_color(Color::Separator.srgb(true)),
            },
        },
        light: SchemeValues {
            accent_soft: ColorSpec::role(Color::Accent).mixed(Color::WindowBackground, 80),
            accent_soft_ink: ColorSpec::role(Color::Accent).mixed(Color::Text, 25),
            danger: ColorSpec::role(Color::Danger),
            failure: ColorPair {
                foreground: ColorSpec::role(Color::Danger),
                background: ColorSpec::role(Color::Card),
            },
            toast: ToastColors {
                background: ColorSpec::role(Color::ToastFill),
                error_background: ColorSpec::role(Color::ToastErrorFill),
                text: ColorSpec::role(Color::OnOverlay),
            },
            preview: PALETTE_LIGHT,
            page: Some(ColorSpec::role(Color::WindowBackground)),
            inset_fill: ColorSpec::role(Color::Inset),
            // `--field`: #ffffffb3 over card #fbfbfb.
            field: ColorSpec::role(Color::Field),
            button_face: ControlFace {
                fill: ColorSpec::role(Color::Card),
                border: ColorSpec::role(Color::Separator),
                border_width: 1.0,
                shadow_alpha: 0.2,
                shadow_blur: 1.5,
                shadow_offset_y: 0.5,
            },
            checkbox_face: ControlFace {
                fill: ColorSpec::role(Color::Field),
                border: ColorSpec::role(Color::SecondaryText).alpha(54),
                border_width: 1.0,
                shadow_alpha: 0.0,
                shadow_blur: 0.0,
                shadow_offset_y: 0.0,
            },
            picture: PictureColors {
                face: None,
                bar: role_color(Color::SecondaryText.srgb(false)),
                backdrop_top: role_color(blend(
                    Color::WindowBackground.srgb(false),
                    Color::Accent.srgb(false),
                    10,
                )),
                backdrop_bottom: role_color(blend(
                    Color::WindowBackground.srgb(false),
                    Color::Accent.srgb(false),
                    15,
                )),
                outline: role_color(Color::Separator.srgb(false)),
            },
        },
    };
}
