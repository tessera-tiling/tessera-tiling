// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the Xfce design.

use super::*;
use crate::toolkit::design_values::DesignValues;

impl DrawnValues {
    /// The Xfce block.
    pub(super) const XFCE: Self = {
        const RADIUS: u32 = 3; // --r-ctl
        let base = Self::DEFAULT;
        // .window: --r-list: 0, --row-pad: 8px 10px, --card: #fcfcfc / #2d2e30
        let card = CardValues {
            radius: 0,
            padding_block: 8,
            padding_inline: 10,
            fill: CardFill {
                light: ColorSpec::role(Color::Card),
                dark: ColorSpec::role(Color::Card),
            },
            ..base.card
        };
        Self {
            sheet_backdrop: PreviewColor(0, 0, 0),
            sheet_backdrop_percent: DesignValues::XFCE_OWNER_DIALOG_BACKDROP_PERCENT,
            dark_detail_fill: ColorSpec::role(Color::Field),
            card,
            notice_fill_percent: 18,
            notice_outline_percent: 0,
            banner: CardValues {
                padding_block: base.banner.padding_block,
                padding_inline: base.banner.padding_inline,
                margin: base.banner.margin,
                ..card
            },
            rules: RulesValues {
                row_min_height: crate::toolkit::design_values::DesignValues::RULE_ROW_MIN_HEIGHT,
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
            // .nav-item: min-height: 36px, padding: 8px 10px, border-radius: 0
            sidebar_item: SidebarItemValues {
                min_height: 36,
                padding: Padding {
                    block: 8,
                    inline: 10,
                },
                radius: 0,
                ..base.sidebar_item
            },
            // .nav-item[aria-current=page]: full-row selection, --sel (#398ee740 / #145ba680), weight 400
            sidebar_selection: SidebarSelectionValues {
                fill_inset_inline: 0,
                fill_inset_block: 0,
                bar_width: 0,
                radius: 0,
                fill: Color::Accent,
                fill_alpha_light: 0x40,
                fill_alpha_dark: 0x80,
                text: Color::Text,
                weight: Weight::Regular,
                ..base.sidebar_selection
            },
            // .toast: background #222222cc (#5c1f1bcc for a failure), border-radius: 5px, box-shadow: 0 4px 14px #0006, button weight 400 / #fff26
            toast: ToastValues {
                pill_radius: 5,
                // `.toast` sits at `left: 50%`, so it shrinks to fit half the window.
                max_width_percent: 50,
                shadow_offset_y: 4,
                shadow_blur: 14,
                action_weight: Weight::Regular,
                action_fill_alpha_percent: 15,
                ..base.toast
            },
            dark: SchemeValues {
                toast: ToastColors {
                    background: ColorSpec::role(Color::ToastOsdFill).alpha(80),
                    error_background: ColorSpec::role(Color::ToastErrorFill).alpha(80),
                    ..base.dark.toast
                },
                page: Some(ColorSpec::role(Color::WindowBackground)),
                inset_fill: ColorSpec::role(Color::Inset),
                field: ColorSpec::role(Color::Field),
                ..base.dark
            },
            light: SchemeValues {
                toast: ToastColors {
                    background: ColorSpec::role(Color::ToastOsdFill).alpha(80),
                    error_background: ColorSpec::role(Color::ToastErrorFill).alpha(80),
                    ..base.light.toast
                },
                page: Some(ColorSpec::role(Color::WindowBackground)),
                inset_fill: ColorSpec::role(Color::Inset),
                field: ColorSpec::role(Color::Field),
                ..base.light
            },
            group_heading_weight: Weight::Bold,
            page_heading_weight: Weight::Heading,
            sidebar_caption_weight: Weight::Bold,
            choice_row_min_height: 24,
            button_min_height: 24,
            button_radius: 3,
            // `body[data-platform=xfce] .segc { gap: 0 }`: GtkBox `.linked`, one bordered block.
            segmented_gap: Some(0),
            // `body[data-platform=xfce] .sidebar { gap: 0 }`: only the line's own margin.
            sidebar_separator: SidebarSeparatorValues {
                gap_above: 8,
                gap_below: 2,
                ..base.sidebar_separator
            },
            nav_badge: NavBadgeValues {
                failure_fill: [
                    PreviewColor(0xcc, 0x00, 0x00),
                    PreviewColor(0xff, 0x6b, 0x6b),
                ],
                ..base.nav_badge
            },
            ..base
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wcag::contrast_ratio;

    #[test]
    fn the_sheet_dims_the_page_but_leaves_its_text_legible() {
        let look = DrawnValues::for_design(Design::Xfce);
        let PreviewColor(r, g, b) = look.sheet_backdrop;
        let shade = [r, g, b].map(f64::from);
        let alpha = f64::from(look.sheet_backdrop_percent) / 100.0;
        let dim = |rgb: [f64; 3]| {
            std::array::from_fn::<_, 3, _>(|i| rgb[i] * (1.0 - alpha) + shade[i] * alpha)
        };
        for (page, ink) in [
            ([206.0; 3], [34.0; 3]),
            ([59.0, 62.0, 63.0], [238.0, 238.0, 236.0]),
        ] {
            assert!(
                dim(page)
                    .iter()
                    .zip(page)
                    .all(|(after, before)| *after < before)
            );
            // These inactive Greybird samples retain 4.37:1 and 4.73:1.
            let contrast = contrast_ratio(dim(ink), dim(page));
            assert!(contrast > 4.0 && contrast < contrast_ratio(ink, page));
        }
    }

    #[test]
    fn dark_detail_stands_off_the_page_like_a_field() {
        let dark = DrawnValues::for_design(Design::Xfce).dark;
        let detail = DrawnValues::for_design(Design::Xfce).dark_detail_fill;
        assert_ne!(Some(detail), dark.page);
        assert_eq!(detail, dark.field);
    }
}
