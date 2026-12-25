// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the macOS design.

use super::*;

impl DrawnValues {
    /// The macOS block.
    pub(super) const MACOS: Self = {
        const RADIUS: u32 = 6; // --r-ctl
        let base = Self::DEFAULT;
        // .window: --r-list, --row-pad, --card
        let card = CardValues {
            radius: 9,
            padding_block: 10,
            padding_inline: 12,
            fill: CardFill {
                light: ColorSpec::role(Color::Card),
                // `--card` #292929 over the sheet #1e1e1e: the system card lifted toward white.
                dark: ColorSpec::role(Color::Card).mixed(Color::OnOverlay, 5),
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
            // `.codeline code`: `--r-ctl` of macOS.
            rules: RulesValues {
                code: TagValues {
                    radius: RADIUS,
                    ..base.rules.code
                },
                ..base.rules
            },
            control_radius: RADIUS,
            sidebar_item: SidebarItemValues {
                radius: RADIUS,
                ..base.sidebar_item
            },
            // .nav-item[aria-current=page]: the accent fills the whole row under its own ink.
            sidebar_selection: SidebarSelectionValues {
                fill_inset_inline: 0,
                fill_inset_block: 0,
                bar_width: 0,
                radius: RADIUS,
                fill: Color::Accent,
                fill_alpha_light: 0xFF,
                fill_alpha_dark: 0xFF,
                text: Color::OnAccent,
                weight: Weight::Medium,
                ..base.sidebar_selection
            },
            // --win
            dark: SchemeValues {
                page: Some(ColorSpec::role(Color::WindowBackground)),
                // Dark inset: white at 7% over the sheet #1e1e1e = #2e2e2e; light: white.
                inset_fill: ColorSpec::role(Color::Inset),
                // `--field`: white at 7% over the card #292929 = #383838.
                field: ColorSpec::role(Color::Text).alpha(7),
                ..base.dark
            },
            light: SchemeValues {
                // `--win` #ececec: the system window white pulled toward the ink, so the white card rises.
                page: Some(ColorSpec::role(Color::WindowBackground).mixed(Color::Text, 7)),
                inset_fill: ColorSpec::role(Color::Inset),
                // `--field`: #fff.
                field: ColorSpec::role(Color::Field),
                ..base.light
            },
            // The page heading is hidden there.
            group_heading_weight: Weight::Semibold,
            // `.window select { min-height: 32px }`.
            choice_row_min_height: 32,
            // `body[data-platform=macos] .btn { min-height: 26px }`.
            button_min_height: 26,
            // `body[data-platform=macos] .btn { padding: 3px 11px }`.
            button_padding_inline: 11,
            button_padding_block: 3,
            button_radius: 6,
            // `body[data-platform=macos] .layer { align-items: flex-start; padding-top: 0 }`:
            // the sheet hangs from the title bar.
            sheet_anchor: super::super::layout::Anchor::TopCenter,
            nav_badge: NavBadgeValues {
                failure_fill: [
                    PreviewColor(0xd7, 0x00, 0x15),
                    PreviewColor(0xff, 0x69, 0x61),
                ],
                ..base.nav_badge
            },
            ..base
        }
    };
}
