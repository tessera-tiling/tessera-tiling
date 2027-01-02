// SPDX-License-Identifier: GPL-3.0-or-later
//! The mark of Tessera on the top edge of a card window, drawn at the rectangle the core gives.

use tessera_core::geometry::Rect;
use tessera_ui::hud::{BADGE, HudCard};
use windows_reactor::{
    EncodedImage, HorizontalAlignment, Image, KeyedView, Stretch, Thickness, VerticalAlignment,
};

use crate::render::badge_shadow_svg;

/// The shadow of `card`, `size` large, for a `Grid` that fills a window with the room of the core
/// around the card.
pub(super) fn card_shadow(card: &HudCard, size: (u32, u32)) -> Option<KeyedView> {
    let shadow = tessera_ui::hud::card_shadow(card, size)?;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, shadow.width, shadow.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&shadow.pixels)
        .ok()?;
    let picture = Image::new()
        .source_data(EncodedImage::new(bytes))
        .width(f64::from(shadow.width))
        .height(f64::from(shadow.height))
        .stretch(Stretch::Uniform)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Top);
    Some(KeyedView::new("card-shadow", picture))
}

/// The shadow of the badge and its image over it, for a `Grid` that fills the window. `place` is
/// the core's rectangle in that window, in logical pixels.
pub(super) fn badge_images(place: Rect) -> Vec<KeyedView> {
    let at = |image: Image, x: f64, y: f64, side: u32| {
        image
            .width(f64::from(side))
            .height(f64::from(side))
            .stretch(Stretch::Uniform)
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Top)
            .margin(Thickness::new(x, y, 0.0, 0.0))
    };
    let (x, y) = (f64::from(place.x()), f64::from(place.y()));
    let shadow_side = BADGE.side + 2 * BADGE.shadow_blur;
    let beside = (f64::from(BADGE.image) - f64::from(shadow_side)) / 2.0;
    let shadow = at(
        Image::new().source_svg(EncodedImage::new(badge_shadow_svg().into_bytes())),
        x + beside,
        y + beside + f64::from(BADGE.shadow_offset_y),
        shadow_side,
    );
    let mut images = vec![KeyedView::new("badge-shadow", shadow)];
    // Twice the side, so that the picture stays sharp at 200 %.
    if let Some(frame) = crate::app_icon::frame_for(2 * BADGE.image) {
        let mark = Image::new()
            .automation_id("BrandMark")
            .source_data(EncodedImage::from_static(frame));
        images.push(KeyedView::new("badge", at(mark, x, y, BADGE.image)));
    }
    images
}
