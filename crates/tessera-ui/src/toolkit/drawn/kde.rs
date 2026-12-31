// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the KDE Plasma design.

use super::*;

impl DrawnValues {
    /// The KDE block.
    pub(super) const KDE: Self = {
        const RADIUS: u32 = 5; // --r-ctl, --r-list
        let base = Self::DEFAULT;
        // .window: --r-list: 5px, --row-pad: 8px 12px, --card: #fcfcfc / #141618
        let card = CardValues {
            radius: RADIUS,
            padding_block: 8,
            padding_inline: 12,
            fill: CardFill {
                light: ColorSpec::role(Color::Card),
                dark: ColorSpec::role(Color::Card),
            },
            ..base.card
        };
        Self {
            card,
            whole_list_row_size: super::super::layout::SizeRule::Intrinsic,
            form_rows_stack: Some(super::super::names::Spacing::Help),
            notice_fill_percent: 12,
            notice_outline_percent: 70,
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
            // .nav-item: border-radius: 0, padding: 7px 12px, min-height: 36px
            sidebar_item: SidebarItemValues {
                min_height: 36,
                padding: Padding {
                    block: 7,
                    inline: 12,
                },
                radius: 0,
                ..base.sidebar_item
            },
            // .nav-item[aria-current=page]: --sel (#3daee94d), 1px inset accent border, bold
            sidebar_selection: SidebarSelectionValues {
                fill_inset_inline: 0,
                fill_inset_block: 0,
                bar_width: 0,
                radius: 0,
                fill: Color::Accent,
                fill_alpha_light: 0x4D,
                fill_alpha_dark: 0x4D,
                text: Color::Text,
                weight: Weight::Bold,
                ..base.sidebar_selection
            },
            // .toast: border-radius: var(--r-list)
            toast: ToastValues {
                pill_radius: RADIUS,
                ..base.toast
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
            group_heading_weight: Weight::Semibold,
            page_heading_weight: Weight::Medium,
            sidebar_caption_weight: Weight::Semibold,
            // `.list.form>.row`: a regular title before its control, a semibold one over its options.
            weights: ControlWeights {
                form_row_title: Weight::Regular,
                stacked_row_title: Weight::Semibold,
                ..base.weights
            },
            choice_row_min_height: 32,
            button_min_height: 32,
            primary_button_fill_alpha: 0x4D,
            button_radius: 5,
            button_font_size: 13.5,
            // `body[data-platform=kde] .titlebar`: 34px, a line under it.
            window_bar: WindowBarValues {
                min_height: 34,
                border_bottom_width: 1,
                ..base.window_bar
            },
            nav_badge: NavBadgeValues {
                failure_fill: [
                    PreviewColor(0xc0, 0x39, 0x2b),
                    PreviewColor(0xed, 0x6a, 0x76),
                ],
                ..base.nav_badge
            },
            ..base
        }
    };

    /// The ink of the key hint in the search field (`--muted` of the KDE block), opaque: the
    /// theme's secondary text is translucent and reads too faint on the key cap.
    #[must_use]
    pub const fn kde_key_hint_ink(dark: bool) -> PreviewColor {
        if dark {
            PreviewColor(0xa4, 0xab, 0xb3)
        } else {
            PreviewColor(0x56, 0x5a, 0x5e)
        }
    }
}
