// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawn values of the Windows design.

use super::*;

impl DrawnValues {
    /// The line around a card and a key cap, light then dark: its ink and its opacity (WinUI
    /// `CardStrokeColorDefault`). A contrast theme draws it in the ink of its text. A line between
    /// two parts takes [`Color::Separator`]: this one hardly shows on a dark ground.
    pub const WINDOWS_CARD_STROKE: [(PreviewColor, u8); 2] =
        [(PreviewColor(0, 0, 0), 0x0F), (PreviewColor(0, 0, 0), 0x19)];

    /// The shade of the system accent a text in the accent colour takes, light then dark, in steps
    /// lighter than the accent (WinUI `AccentTextFillColorPrimaryBrush`).
    pub const WINDOWS_ACCENT_TEXT_STEP: [i8; 2] = [-2, 3];

    /// The ink of a text in the accent colour: a colour chosen in Tessera as `paint` makes it
    /// readable, else the shade of the system accent, which `shade` reads and may not find.
    #[must_use]
    pub fn windows_accent_text(
        dark: bool,
        paint: crate::accent::AccentPaint,
        shade: impl FnOnce(i8) -> Option<[u8; 3]>,
    ) -> [u8; 3] {
        match crate::accent::user_accent() {
            Some(_) => None,
            None => shade(Self::WINDOWS_ACCENT_TEXT_STEP[usize::from(dark)]),
        }
        .unwrap_or_else(|| paint.text())
    }

    /// Whether a link takes [`Self::windows_accent_text`]. The hyperlink of Windows has the right
    /// colours by itself for the system accent, for a contrast theme and while it is disabled.
    #[must_use]
    pub fn windows_link_takes_accent_text(enabled: bool, contrast: bool) -> bool {
        enabled && !contrast && crate::accent::user_accent().is_some()
    }

    /// The fixed native mark on an accent fill, light then dark.
    const WINDOWS_ON_ACCENT: [[u8; 3]; 2] = [[255; 3], [0; 3]];

    /// Seven complete native shades, or no override when a required system shade is absent.
    /// A custom choice uses legible fills and text for both appearances.
    #[must_use]
    pub fn windows_accent_shades(
        contrast: bool,
        paint: impl Fn(bool) -> crate::accent::AccentPaint,
        shade: impl Fn(i8) -> Option<[u8; 3]>,
    ) -> Option<[[u8; 3]; 7]> {
        if contrast || crate::accent::user_accent().is_none() {
            let mut shades = [[0; 3]; 7];
            for (slot, step) in shades.iter_mut().zip(-3..) {
                *slot = shade(step)?;
            }
            return Some(shades);
        }
        let [(ink, fill), (dark_ink, dark_fill)] = [false, true].map(|dark| {
            let paint = paint(dark);
            let on_fill = Self::WINDOWS_ON_ACCENT[usize::from(dark)];
            (paint.text(), paint.fill_under(on_fill))
        });
        Some([ink, ink, fill, fill, dark_fill, dark_fill, dark_ink])
    }

    /// What a native button keeps at each side of its text: 11 of `ButtonPadding` and its border
    /// of 1. A flush button stands out by it, so its text lines up with its siblings.
    pub const WINDOWS_BUTTON_INSET: u32 = 12;

    /// The fill and the ink of a picked row of a list in a contrast theme, whose colours take no
    /// tint: the pair Windows gives the selected item of a list (WinUI
    /// `ListViewItemBackgroundSelected`, `ListViewItemForegroundSelected`). `None` for a `tint` that
    /// marks something else.
    pub fn windows_contrast_row(&self, tint: Tint) -> Option<(Color, Color)> {
        (tint == self.selected_fill()).then_some((Color::Selection, Color::OnSelection))
    }

    /// The Windows block.
    pub(super) const WINDOWS: Self = {
        const RADIUS: u32 = 4; // --r-ctl, --r-list
        let base = Self::DEFAULT;
        // .window: --r-list: 4px, --row-pad: 10px 12px, --card: #fbfbfb / #2b2b2b
        // The fill is the translucent card of Fluent (`CardBackgroundFillColorDefault`, `#B3FFFFFF`
        // and `#0DFFFFFF`), which gives those two over the window and lets its Mica show through.
        let card = CardValues {
            radius: RADIUS,
            padding_block: 10,
            padding_inline: 12,
            fill: CardFill {
                light: ColorSpec::role(Color::OnOverlay).alpha(70),
                dark: ColorSpec::role(Color::OnOverlay).alpha(5),
            },
            ..base.card
        };
        Self {
            card,
            page_padding: 36,         // body[data-platform=windows] .page
            page_padding_compact: 14, // .page at the compact width
            page_padding_block: 22,   // .page
            group_heading_gap: 6,     // body[data-platform=windows] .group>h3
            notice_fill_percent: 9,
            notice_outline_percent: 0,
            banner: CardValues {
                padding_block: base.banner.padding_block,
                padding_inline: base.banner.padding_inline,
                margin: base.banner.margin,
                ..card
            },
            rules: RulesValues {
                row_min_height: 89,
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
            // .nav-item: min-height: 38px, padding: 6px 10px, border-radius: var(--r-ctl)
            sidebar_item: SidebarItemValues {
                min_height: 38,
                radius: RADIUS,
                ..base.sidebar_item
            },
            // .nav-item[aria-current=page]: left accent bar (3px), --sel (#0000000f / #ffffff14), weight 400
            sidebar_selection: SidebarSelectionValues {
                fill_inset_inline: 4,
                fill_inset_block: 0,
                bar_width: 3,
                bar_inset: 10,
                bar_reference_row: 38,
                radius: RADIUS,
                fill: Color::Text,
                fill_alpha_light: 0x0F,
                fill_alpha_dark: 0x14,
                bar: Color::Accent,
                text: Color::Text,
                weight: Weight::Regular,
            },
            // .toast: border-radius: var(--r-list)
            toast: ToastValues {
                pill_radius: RADIUS,
                ..base.toast
            },
            group_heading_weight: Weight::Semibold,
            page_heading_weight: Weight::Semibold,
            sidebar_caption_weight: Weight::Semibold,
            choice_row_min_height: 32,
            button_min_height: 32,
            button_radius: 4,
            // `body[data-platform=windows] .titlebar`: 34px and no line under it.
            window_bar: WindowBarValues {
                min_height: 34,
                ..base.window_bar
            },
            nav_badge: NavBadgeValues {
                failure_fill: [
                    PreviewColor(0xc4, 0x2b, 0x1c),
                    PreviewColor(0xff, 0x99, 0xa4),
                ],
                ..base.nav_badge
            },
            ..base
        }
    };
}
