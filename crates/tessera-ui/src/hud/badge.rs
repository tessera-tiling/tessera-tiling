// SPDX-License-Identifier: GPL-3.0-or-later
//! The mark of Tessera on every card: one badge on the top edge, where reading starts, half
//! outside the card. A library draws the image in [`HudCard::badge`] and decides nothing.
use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;

use super::card::{HudCard, HudColor};
use crate::Platform;

/// The sizes of the badge, in logical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Badge {
    /// Side of the tile one sees.
    pub side: u32,
    /// Corner radius of that tile, for a library that has to draw its shadow itself.
    pub radius: u32,
    /// Side of the image: the artwork leaves a margin of 10% on each side.
    pub image: u32,
    /// From the card's leading edge to the tile.
    pub start: u32,
    /// Free space between the tile and the content.
    pub space: u32,
    /// The shadow of the badge, which has no ring and no plate.
    pub shadow_offset_y: u32,
    pub shadow_blur: u32,
    pub shadow: HudColor,
}

pub const BADGE: Badge = Badge {
    side: 32,
    radius: 7,
    image: 40,
    start: 14,
    space: 8,
    shadow_offset_y: 2,
    shadow_blur: 5,
    shadow: HudColor {
        red: 0,
        green: 0,
        blue: 0,
        alpha_percent: 40,
    },
};

/// The name under which a library that loads icons by name carries the image of the badge. The
/// image is [`ICON_SVG`](crate::ICON_SVG) on every system, never the mark for small sizes
/// ([`WINDOW_ICON_NAME`](crate::WINDOW_ICON_NAME)); an icon theme has no icon of this name.
pub const BADGE_ICON_NAME: &str = "tessera-badge";

/// The image of the badge as straight alpha RGBA, [`BADGE_RGBA_SIDE`] pixels on each side, for a
/// library that draws no SVG.
pub const BADGE_RGBA: &[u8] = include_bytes!("../../assets/icons/tessera-badge-80.rgba");

/// The side of [`BADGE_RGBA`]: sharp at a scale of 200%.
pub const BADGE_RGBA_SIDE: u32 = 2 * BADGE.image;

/// How often a library that has the badge of the shortcuts panel in a window of its own puts it
/// above the panel again, in milliseconds.
pub const BADGE_RAISE_MS: u32 = 30;

/// How a system keeps the room around a card see-through and lets a click there go below.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BadgeRoom {
    /// The badge stands in a window of its own that takes no click, because the system gives a
    /// window the mouse as a whole. Otherwise the card's window grows and names its input region.
    pub own_window: bool,
    /// A window is clear only while a compositor blends it; without one the card is
    /// [`HudCard::without_clear_window`].
    pub clear_needs_compositor: bool,
}

impl BadgeRoom {
    /// On Windows a see-through window either takes the clicks of its room or passes those of
    /// the card too.
    pub const fn of(platform: Platform) -> Self {
        let whole = !matches!(platform, Platform::Linux);
        Self {
            own_window: whole,
            clear_needs_compositor: !whole,
        }
    }
}

impl HudCard {
    /// The card in a window that cannot have a see-through part (X11 without a compositor):
    /// the badge stands inside the card, with the free space above and under it. The card has no
    /// shadow: what it leaves clear would be black. So would round corners, except on Windows,
    /// which cuts a window to the shape of its card.
    #[must_use]
    pub const fn without_clear_window(mut self, platform: Platform) -> Self {
        self.badge_outside = 0;
        self.background = self.background.alpha(100);
        self.padding_top = 2 * BADGE.space + BADGE.side;
        if !matches!(platform, Platform::Windows) {
            self.radius = 0;
        }
        self.shadow_blur = 0;
        self.shadow_offset_y = 0;
        self
    }

    /// A solid X11 card cut to its bounds and the badge. The clip cannot blend a shadow.
    #[must_use]
    pub const fn for_shaped_window(self) -> Self {
        Self {
            badge_outside: self.badge_outside,
            padding_top: self.padding_top,
            ..self.without_clear_window(Platform::Linux)
        }
    }

    /// The clear room `(top, side, bottom)` around the card that its shadow and its badge reach, for
    /// a library that draws both in a window of their own.
    pub const fn shadow_room(&self) -> (u32, u32, u32) {
        let above = self.shadow_blur.saturating_sub(self.shadow_offset_y);
        let badge = self.badge_room();
        (
            if above > badge { above } else { badge },
            self.shadow_blur,
            self.shadow_blur + self.shadow_offset_y,
        )
    }

    /// The rectangle of the badge's image for the card `card`, in the same coordinates.
    pub fn badge(&self, card: Rect, direction: TextDirection) -> Option<Rect> {
        let margin = (BADGE.image - BADGE.side) / 2;
        let tile_left = match direction {
            TextDirection::Ltr => BADGE.start,
            TextDirection::Rtl => card.width().checked_sub(BADGE.start + BADGE.side)?,
        };
        let tile_top = if self.badge_outside > 0 {
            0_i32.checked_sub_unsigned(self.badge_outside)?
        } else {
            i32::try_from(BADGE.space).ok()?
        };
        Rect::new(
            card.x()
                .checked_add_unsigned(tile_left)?
                .checked_sub_unsigned(margin)?,
            card.y()
                .checked_add(tile_top)?
                .checked_sub_unsigned(margin)?,
            BADGE.image,
            BADGE.image,
        )
    }

    /// Visits the rows of the rounded tile that are outside a solid window's card.
    pub fn badge_rows_above(
        &self,
        card: Rect,
        direction: TextDirection,
        mut row: impl FnMut(Rect),
    ) {
        let Some(image) = self.badge(card, direction) else {
            return;
        };
        let inset = ((BADGE.image - BADGE.side) / 2) as i32;
        let (x, y) = (image.x() + inset, image.y() + inset);
        let radius = f64::from(BADGE.radius);
        for offset in 0..(card.y() - y) {
            let reach = (radius - f64::from(offset) - 0.5).max(0.0);
            let inset = (radius - (radius * radius - reach * reach).sqrt()).round() as i32;
            if let Some(tile) = Rect::new(x + inset, y + offset, BADGE.side - 2 * inset as u32, 1) {
                row(tile);
            }
        }
    }

    /// How much clear room the window needs above the card for the badge and its shadow. The
    /// badge never reaches past the other three edges. A window keeps the larger of this and
    /// the room of the card's own shadow. It takes no click.
    pub const fn badge_room(&self) -> u32 {
        if self.badge_outside == 0 {
            return 0;
        }
        self.badge_outside + (BADGE.image - BADGE.side) / 2 + BADGE.shadow_blur
            - BADGE.shadow_offset_y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{HUD_CARD, fit_card};

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(x, y, width, height).expect("a rectangle")
    }

    #[test]
    fn the_tile_is_centred_on_the_top_edge_and_leaves_its_space_over_the_content() {
        let card = rect(100, 200, 300, 80);
        let image = HUD_CARD.badge(card, TextDirection::Ltr);
        assert_eq!(image, Some(rect(110, 180, 40, 40)));
        assert_eq!(HUD_CARD.padding_top, BADGE.side / 2 + BADGE.space);
        assert_eq!(HUD_CARD.padding_bottom, 16);
        assert_eq!(HUD_CARD.badge_room(), 23);
    }

    #[test]
    fn the_room_around_a_card_holds_its_shadow_and_its_badge() {
        assert_eq!(crate::hud::HUD_CARD.shadow_room(), (26, 40, 54));
        let mut flat = crate::hud::HUD_CARD;
        (flat.shadow_blur, flat.shadow_offset_y) = (4, 14);
        assert_eq!(flat.shadow_room(), (flat.badge_room(), 4, 18));
    }

    #[test]
    fn only_linux_names_an_input_region_in_the_window_of_its_card() {
        let of = |platform| {
            let room = BadgeRoom::of(platform);
            (room.own_window, room.clear_needs_compositor)
        };
        assert_eq!(of(Platform::Linux), (false, true));
        assert_eq!(of(Platform::MacOs), (true, false));
        assert_eq!(of(Platform::Windows), (true, false));
    }

    #[test]
    fn right_to_left_mirrors_the_badge() {
        let card = rect(100, 200, 300, 80);
        let image = HUD_CARD.badge(card, TextDirection::Rtl);
        assert_eq!(image, Some(rect(350, 180, 40, 40)));
    }

    #[test]
    fn a_window_without_a_clear_part_keeps_the_badge_inside_the_card() {
        let look = HUD_CARD.without_clear_window(Platform::Linux);
        let image = look.badge(rect(0, 0, 300, 120), TextDirection::Ltr);
        assert_eq!(image, Some(rect(10, 4, 40, 40)));
        assert_eq!(look.padding_top, 48);
        assert_eq!(look.background.alpha, 100, "nothing under it to blend with");
        assert_eq!(look.badge_room(), 0);
        assert_eq!(
            (look.radius, look.shadow_blur, look.shadow_offset_y),
            (0, 0, 0)
        );
        let cut = HUD_CARD.without_clear_window(Platform::Windows);
        let radius = HUD_CARD.radius;
        assert_eq!(cut, HudCard { radius, ..look });
    }

    #[test]
    fn a_narrow_text_still_gets_a_card_as_wide_as_the_badge_and_its_two_insets() {
        let fit = fit_card(&HUD_CARD, rect(0, 0, 800, 600), false, Some((1, 20)));
        assert_eq!(fit.card.map(|card| card.width()), Some(60));
    }

    #[test]
    fn the_highest_card_keeps_the_badge_in_the_work_area() {
        let work = rect(0, 30, 800, 200);
        let padding = HUD_CARD.padding_top + HUD_CARD.padding_bottom;
        let highest = 200 - HUD_CARD.badge_outside - padding;
        let card = fit_card(&HUD_CARD, work, false, Some((100, highest))).card;
        assert_eq!(card.map(|card| card.y()), Some(30 + 16));
        assert_eq!(
            fit_card(&HUD_CARD, work, false, Some((100, highest + 1))).card,
            None
        );
    }
}
