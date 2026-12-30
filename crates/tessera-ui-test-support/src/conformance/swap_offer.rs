// SPDX-License-Identifier: GPL-3.0-or-later
//! Playback contract for the two pictures of an offer card.

use tessera_core::layout::LayoutId;
use tessera_ui::preview::artwork::{PASS_MS, PreparedSwap};
use tessera_ui::preview::{PreviewColor, miniature_cells, thumbnail_plan};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Miniature;
use tessera_ui::toolkit::drawn::DrawnValues;

use super::artwork::{ArtworkMotion, assert_artwork_pixels};

/// The neutral content and appearance handed to a realized offer card.
#[derive(Clone, Debug)]
pub struct OfferCardCase {
    pub before: Miniature,
    pub after: Miniature,
    pub drawn: DrawnValues,
    pub size: (u32, u32),
    pub scale: u32,
    pub dark: bool,
    pub motion: ArtworkMotion,
}

impl OfferCardCase {
    /// The independently prepared reference, not the provider's displayed pixels.
    pub fn prepared(&self) -> PreparedSwap {
        let plan = |mini: &Miniature| {
            thumbnail_plan(
                &miniature_cells(mini),
                mini.hidden,
                &self.drawn,
                f64::from(self.size.0),
                f64::from(self.size.1),
                mini.picture_aspect,
            )
            .expect("the offer miniature has a plan")
        };
        let palette = if self.dark {
            &self.drawn.dark.preview
        } else {
            &self.drawn.light.preview
        };
        PreparedSwap::new(
            &plan(&self.before),
            &plan(&self.after),
            palette,
            (self.size.0 * self.scale, self.size.1 * self.scale),
            self.motion != ArtworkMotion::Normal,
        )
        .expect("the offer frames prepare")
    }
}

/// Counts work actually performed by the provider, including its worker threads.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OfferPreparationWork {
    pub parses: u64,
    pub rasters: u64,
}

/// Drives an actual offer card. Capture reads the two displayed pictures, not their inputs.
pub trait RealizedOfferCard {
    /// Open or replace the card with the supplied offer and appearance.
    fn show(&mut self, case: &OfferCardCase);
    /// Advance from the most recent show or explicit replay.
    fn advance(&mut self, elapsed_ms: u32);
    /// Capture the current and suggested pictures in physical pixels.
    fn capture(&mut self) -> [Thumbnail; 2];
    /// Trigger the product's explicit replay action.
    fn replay(&mut self);
    /// Read actual parser and rasterizer work; never infer it from a frame count.
    fn preparation_work(&self) -> OfferPreparationWork;
    /// Count prepared frame sets still retained by this card after queued work settles.
    fn retained_preparations(&self) -> usize;
    fn close(&mut self);
}

fn case(
    before: LayoutId,
    after: LayoutId,
    dark: bool,
    scale: u32,
    motion: ArtworkMotion,
) -> OfferCardCase {
    let mut drawn = DrawnValues::DEFAULT;
    let accent = if dark {
        PreviewColor(122, 53, 190)
    } else {
        PreviewColor(30, 170, 70)
    };
    drawn.light.preview = drawn.light.preview.with_accent(accent);
    drawn.dark.preview = drawn.dark.preview.with_accent(accent);
    OfferCardCase {
        before: tessera_ui::preview::tiles::thumbnail_miniature(before, 4),
        after: tessera_ui::preview::tiles::thumbnail_miniature(after, 4),
        drawn,
        size: (48, 30),
        scale,
        dark,
        motion,
    }
}

fn check(surface: &mut impl RealizedOfferCard, expected: &PreparedSwap, elapsed: u32) {
    let before = surface.preparation_work();
    surface.advance(elapsed);
    let actual = surface.capture();
    assert_eq!(
        surface.preparation_work(),
        before,
        "a frame parsed or rasterized artwork"
    );
    let expected = expected.at(elapsed);
    for (actual, expected) in actual.iter().zip(expected) {
        assert_artwork_pixels(actual, &expected.pixels);
    }
}

/// Check two passes, final hold, reduced motion, replay, replacement, theme and scale.
pub fn assert_offer_card_conforms(surface: &mut impl RealizedOfferCard) {
    let first = case(
        LayoutId::Tall,
        LayoutId::Grid,
        false,
        1,
        ArtworkMotion::Normal,
    );
    let reference = first.prepared();
    surface.show(&first);
    for elapsed in [0, 600, PASS_MS + 600, 2 * PASS_MS, 2 * PASS_MS + 1000] {
        check(surface, &reference, elapsed);
    }
    surface.replay();
    check(surface, &reference, 600);

    let reduced = case(
        LayoutId::Tall,
        LayoutId::Grid,
        false,
        1,
        ArtworkMotion::Reduced,
    );
    let reference = reduced.prepared();
    surface.show(&reduced);
    for elapsed in [0, 600, PASS_MS + 600] {
        check(surface, &reference, elapsed);
    }

    let replacement = case(
        LayoutId::Grid,
        LayoutId::Wide,
        false,
        1,
        ArtworkMotion::Normal,
    );
    let reference = replacement.prepared();
    surface.show(&replacement);
    assert_eq!(
        surface.retained_preparations(),
        1,
        "replacement retained old frames"
    );
    check(surface, &reference, 600);

    let theme = case(
        LayoutId::Grid,
        LayoutId::Wide,
        true,
        1,
        ArtworkMotion::Normal,
    );
    let reference = theme.prepared();
    surface.show(&theme);
    assert_eq!(
        surface.retained_preparations(),
        1,
        "theme change retained old frames"
    );
    check(surface, &reference, 600);

    let scale = case(
        LayoutId::Grid,
        LayoutId::Wide,
        true,
        2,
        ArtworkMotion::Normal,
    );
    let reference = scale.prepared();
    surface.show(&scale);
    assert_eq!(
        surface.retained_preparations(),
        1,
        "scale change retained old frames"
    );
    check(surface, &reference, 600);
    surface.close();
    assert_eq!(
        surface.retained_preparations(),
        0,
        "closed card retained frames"
    );
}
