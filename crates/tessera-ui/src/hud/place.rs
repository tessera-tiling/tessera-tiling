// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Point, Rect};

use super::badge::BADGE;
use super::card::{HUD_CARD, HudCard};

/// The top-left corner that puts a `width` × `height` card in the output
/// holding `focus`: centred across, its centre at [`HUD_CARD`]'s
/// [`HudCard::vertical_center_percent`] of the output's height and never past
/// its top or bottom. `None` when no output holds `focus` or the card does not
/// fit in that output.
pub fn centered_origin(outputs: &[Rect], focus: Point, width: u32, height: u32) -> Option<Point> {
    let output = outputs
        .iter()
        .copied()
        .find(|output| output.contains_point(focus))?;
    origin_in(output, width, height, &HUD_CARD)
}

/// The top-left corner of a `width` × `height` card in `output`: centred across, its centre at
/// `vertical_center_percent` of the output's height, never past its bottom and never so high
/// that the badge leaves it. `None` when the card does not fit in the output.
fn origin_in(output: Rect, width: u32, height: u32, card: &HudCard) -> Option<Point> {
    let above = card.badge_outside;
    if width > output.width() || height.saturating_add(above) > output.height() {
        return None;
    }
    let x = i64::from(output.x()) + (i64::from(output.width()) - i64::from(width)) / 2;
    let centre = i64::from(output.height()) * i64::from(card.vertical_center_percent) / 100;
    let top = (centre - i64::from(height) / 2).clamp(
        i64::from(above),
        i64::from(output.height()) - i64::from(height),
    );
    let y = i64::from(output.y()) + top;
    Some(Point::new(i32::try_from(x).ok()?, i32::try_from(y).ok()?))
}

/// What the HUD card needs from a work area, see [`fit_card`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HudFit {
    /// Widest a line of text may be, in logical pixels: the work area's width
    /// less the card's padding, and the thumbnail and its spacing when there
    /// is one. Never below 0.
    pub text_room: u32,
    /// The card's rectangle in the work area: centred across as
    /// [`centered_origin`] places it, its centre at the card's own
    /// [`HudCard::vertical_center_percent`]. `None` without a measure or when
    /// the card does not fit.
    pub card: Option<Rect>,
}

/// Fits `card`, the look the core declares for the HUD, to `work`, the area it may use. Call it
/// with `content` `None` to learn the [`HudFit::text_room`] to measure the text against, then
/// with `content` the measured `(width, height)` of the text block (the widest line; the title
/// and detail stacked) for the card's rectangle. The card is as wide as the text plus its
/// padding and, when it has a thumbnail, that picture and its spacing; never narrower than the
/// badge with the same inset on both sides. It is as high as the taller of the text and the
/// picture plus its padding.
pub fn fit_card(
    card: &HudCard,
    work: Rect,
    thumbnail: bool,
    content: Option<(u32, u32)>,
) -> HudFit {
    let (beside, beside_height) = if thumbnail {
        (card.thumbnail_width + card.spacing, card.thumbnail_height())
    } else {
        (0, 0)
    };
    let width_aside = card.padding_left + card.padding_right + beside;
    let fitted = content.and_then(|(text_width, text_height)| {
        let width = text_width
            .saturating_add(width_aside)
            .max(2 * BADGE.start + BADGE.side);
        let height = text_height
            .max(beside_height)
            .saturating_add(card.padding_top + card.padding_bottom);
        let origin = origin_in(work, width, height, card)?;
        Rect::new(origin.x, origin.y, width, height)
    });
    HudFit {
        text_room: work.width().saturating_sub(width_aside),
        card: fitted,
    }
}

/// The swap offer's maximum width and its total horizontal clearance.
pub const SWAP_CARD_WIDTH: u32 = 520;
pub const SWAP_CARD_CLEARANCE: u32 = 24;
pub const SWAP_CARD_PADDING_X: u32 = 32;
pub const SWAP_CARD_PADDING_TOP: u32 = 34;
pub const SWAP_CARD_PADDING_BOTTOM: u32 = 28;
pub const SWAP_PICTURE_GAP: u32 = 16;
pub const SWAP_ARROW_WIDTH: u32 = 32;
pub const SWAP_PICTURE_ASPECT: f64 = 0.625;
pub const SWAP_PICTURE_MIN_WIDTH: u32 = 32;

/// The width of each equal picture when both can be read, otherwise no pictures fit.
pub const fn swap_picture_width(room: u32) -> Option<u32> {
    let width = room.saturating_sub(SWAP_ARROW_WIDTH + 2 * SWAP_PICTURE_GAP) / 2;
    if width < SWAP_PICTURE_MIN_WIDTH {
        None
    } else {
        Some(width)
    }
}

/// The directional cue follows the reading direction of the offer.
pub const fn swap_arrow(direction: tessera_i18n::TextDirection) -> &'static str {
    match direction {
        tessera_i18n::TextDirection::Ltr => "→",
        tessera_i18n::TextDirection::Rtl => "←",
    }
}

/// Fits the vertically stacked comparison after its content has been measured.
pub fn fit_swap_card(card: &HudCard, work: Rect, content_height: Option<u32>) -> HudFit {
    let width = work
        .width()
        .saturating_sub(SWAP_CARD_CLEARANCE)
        .min(SWAP_CARD_WIDTH);
    let text_room = width.saturating_sub(2 * SWAP_CARD_PADDING_X);
    let fitted = content_height
        .filter(|_| text_room > 0)
        .and_then(|content| {
            let height = content.saturating_add(SWAP_CARD_PADDING_TOP + SWAP_CARD_PADDING_BOTTOM);
            let origin = origin_in(work, width, height, card)?;
            Rect::new(origin.x, origin.y, width, height)
        });
    HudFit {
        text_room,
        card: fitted,
    }
}

/// An output a library reports to [`hud_screen`]: its rect and the two facts the
/// core ranks by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudScreen {
    pub rect: Rect,
    /// The output the session keeps focus on.
    pub focused: bool,
    /// The output the platform calls primary.
    pub primary: bool,
}

/// The screen the HUD appears on: the one
/// holding the centre of the focused `window`, else the one holding the
/// `pointer` (when the platform knows it), else the focused output, else the
/// primary one, else the first. `None` only when there is no screen at all. A
/// library reports the screens, the focused window's rect and the pointer;
/// it never picks the screen itself.
pub fn hud_screen(
    screens: &[HudScreen],
    window: Option<Rect>,
    pointer: Option<Point>,
) -> Option<Rect> {
    let holding = |point: Point| {
        screens
            .iter()
            .map(|s| s.rect)
            .find(|rect| rect.contains_point(point))
    };
    window
        .and_then(|window| {
            holding(Point::new(
                window.x().saturating_add_unsigned(window.width() / 2),
                window.y().saturating_add_unsigned(window.height() / 2),
            ))
        })
        .or_else(|| pointer.and_then(holding))
        .or_else(|| screens.iter().find(|s| s.focused).map(|s| s.rect))
        .or_else(|| screens.iter().find(|s| s.primary).map(|s| s.rect))
        .or_else(|| screens.first().map(|s| s.rect))
}
