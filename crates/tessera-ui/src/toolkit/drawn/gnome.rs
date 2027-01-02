// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the GNOME design.

use super::*;

impl DrawnValues {
    /// The GNOME block.
    pub(super) const GNOME: Self = {
        const RADIUS: u32 = 8; // --r-ctl
        let base = Self::DEFAULT;
        // .window: --r-list: 12px, --row-pad: 13px 14px, --card: #fff / #343437
        let card = CardValues {
            radius: 12,
            padding_block: 13,
            padding_inline: 14,
            fill: CardFill {
                light: ColorSpec::role(Color::Card),
                dark: ColorSpec::role(Color::Card),
            },
            ..base.card
        };
        Self {
            card,
            banner: CardValues {
                padding_block: base.banner.padding_block,
                padding_inline: base.banner.padding_inline,
                margin: base.banner.margin,
                ..card
            },
            rules: RulesValues {
                code: TagValues {
                    radius: RADIUS,
                    ..base.rules.code
                },
                ..base.rules
            },
            well: WellValues {
                code: TagValues {
                    radius: RADIUS,
                    ..base.well.code
                },
                ..base.well
            },
            control_radius: RADIUS,
            sidebar_item: SidebarItemValues {
                radius: RADIUS,
                ..base.sidebar_item
            },
            // .nav-item[aria-current=page]: --sel (#0000061a / #ffffff1f), semibold, no bar.
            sidebar_selection: SidebarSelectionValues {
                fill_inset_inline: 0,
                fill_inset_block: 0,
                bar_width: 0,
                radius: RADIUS,
                fill: Color::Text,
                fill_alpha_light: 0x1A,
                fill_alpha_dark: 0x1F,
                text: Color::Text,
                weight: Weight::Semibold,
                ..base.sidebar_selection
            },
            dark: SchemeValues {
                page: Some(ColorSpec::role(Color::WindowBackground)),
                inset_fill: ColorSpec::role(Color::Inset),
                field: ColorSpec::role(Color::Field),
                ..base.dark
            },
            light: SchemeValues {
                page: Some(ColorSpec::role(Color::WindowBackground)),
                inset_fill: ColorSpec::role(Color::Inset),
                field: ColorSpec::role(Color::Field),
                ..base.light
            },
            group_heading_weight: Weight::Heading,
            page_heading_weight: Weight::Heading,
            // `--field` of the dark scheme: white at 0.08 over the card.
            keycap: KeycapValues {
                dark_face: Some(ColorSpec::role(Color::Text).alpha(8)),
                ..base.keycap
            },
            sidebar_caption_weight: Weight::Heading,
            choice_row_min_height: 32,
            button_min_height: 32,
            button_radius: 9,
            nav_badge: NavBadgeValues {
                failure_fill: [
                    PreviewColor(0xc0, 0x1c, 0x28),
                    PreviewColor(0xff, 0x7b, 0x63),
                ],
                ..base.nav_badge
            },
            ..base
        }
    };
}
