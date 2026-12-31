// SPDX-License-Identifier: GPL-3.0-or-later
//! The Win32 offer card under the neutral playback contract, read off the screen. Each capture
//! is taken over a black and over a white card face, which gives the pictures' own alpha.

use std::sync::Arc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::{AppLifecycle, HudHost, HudSurface};
use tessera_ui_platform_windows::hud::{ComparisonPin, pin_comparison, retained_comparisons};
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::RECT;

/// The time the card takes to draw what it was told.
const SETTLE: Duration = Duration::from_millis(500);

struct Card {
    adapter: Win32RuntimeAdapter,
    hud: Option<Box<dyn HudSurface>>,
    names: [String; 2],
    pin: ComparisonPin,
    size: (u32, u32),
    shown: Option<OfferCardCase>,
}

impl Card {
    fn settle(&self, ground: u8) {
        pin_comparison(Some(ComparisonPin { ground, ..self.pin }));
        std::thread::sleep(SETTLE);
    }

    fn bounds(&self) -> [RECT; 2] {
        let window = crate::hud_area::find_hud();
        crate::common::uia::wait_until(Duration::from_secs(10), || {
            // SAFETY: the automation objects and the window live through the queries.
            crate::common::uia::with_uia(window, |automation, root| unsafe {
                Ok([
                    crate::common::uia::largest_live_named(automation, root, &self.names[0])?
                        .CurrentBoundingRectangle()?,
                    crate::common::uia::largest_live_named(automation, root, &self.names[1])?
                        .CurrentBoundingRectangle()?,
                ])
            })
        })
        .expect("both comparison images are accessible")
    }

    /// The screen pixels of the two pictures over a card face of grey `ground`, as RGB.
    fn screen(&self, ground: u8) -> [Vec<[u8; 3]>; 2] {
        self.settle(ground);
        let started = std::time::Instant::now();
        let (width, height) = (self.size.0 as i32, self.size.1 as i32);
        let pixels = self.bounds().map(|at| {
            assert!(
                (at.right - at.left - width).abs() <= 1 && (at.bottom - at.top - height).abs() <= 1,
                "the picture is drawn at {width}x{height}: {at:?}"
            );
            // One copy of the screen: reading it pixel by pixel outlasts the card.
            crate::artwork_conformance::screen(RECT {
                left: at.left,
                top: at.top,
                right: at.left + width,
                bottom: at.top + height,
            })
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[b, g, r, _]| [r, g, b])
            .collect()
        });
        eprintln!("ground {ground}: captured in {:?}", started.elapsed());
        pixels
    }
}

/// Difference matting: over black a pixel is its colour times alpha; white adds `255 - alpha`.
fn matte(black: &[[u8; 3]], white: &[[u8; 3]]) -> Vec<u8> {
    black
        .iter()
        .zip(white)
        .flat_map(|(black, white)| {
            let alpha = 255 - u32::from(white[1].saturating_sub(black[1]));
            let straight = |c: u8| {
                (u32::from(c) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .map_or(0, |v| v.min(255) as u8)
            };
            [
                straight(black[0]),
                straight(black[1]),
                straight(black[2]),
                alpha as u8,
            ]
        })
        .collect()
}

impl RealizedOfferCard for Card {
    fn show(&mut self, case: &OfferCardCase) {
        self.size = (case.size.0 * case.scale, case.size.1 * case.scale);
        self.pin = ComparisonPin {
            width: self.size.0,
            elapsed: Duration::ZERO,
            reduced: case.motion != ArtworkMotion::Normal,
            ground: 0,
        };
        pin_comparison(Some(self.pin));
        let en = Arc::new(Localizer::with_locale("en"));
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(case.before.layout),
            HudPictureSource::BuiltIn(case.after.layout),
        ));
        let tree = Hud::tree(&notice);
        let parts = HudParts::of(&tree)
            .and_then(|parts| parts.comparison)
            .expect("an offer");
        self.names = [parts.now, parts.suggested].map(|part| {
            part.accessible_name
                .as_ref()
                .expect("a named picture")
                .resolve(&en)
        });
        // The palette is given to a card when it is made: a new appearance is a new card, and
        // the same appearance replaces the offer on the card that shows.
        let same = self
            .shown
            .as_ref()
            .is_some_and(|old| old.drawn == case.drawn);
        if !same {
            if let Some(old) = self.hud.take() {
                old.destroy();
                crate::hud_area::wait_for_hud(false);
            }
            let hud =
                self.adapter
                    .create_hud(Duration::from_secs(120), Arc::clone(&en), case.drawn);
            hud.place_within(crate::common::work_area::primary_work_area());
            self.hud = Some(hud);
        }
        self.shown = Some(case.clone());
        self.hud.as_ref().expect("a card").show(&tree);
        let failures = self.adapter.take_failures();
        assert!(failures.is_empty(), "the card was shown: {failures:?}");
        std::thread::sleep(SETTLE);
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.pin.elapsed = Duration::from_millis(u64::from(elapsed_ms));
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        let black = self.screen(0);
        let white = self.screen(255);
        [0, 1].map(|index| Thumbnail {
            width: self.size.0 as usize,
            height: self.size.1 as usize,
            rgba: matte(&black[index], &white[index]),
        })
    }

    /// The product has no replay control; the offer plays again only when it is delivered
    /// again, so that is what this drives.
    fn replay(&mut self) {
        let case = self.shown.clone().expect("an offer is shown");
        self.show(&case);
    }

    fn preparation_work(&self) -> OfferPreparationWork {
        let count = tessera_ui::preview::artwork::rasterizations();
        OfferPreparationWork {
            parses: count,
            rasters: count,
        }
    }

    fn retained_preparations(&self) -> usize {
        retained_comparisons()
    }

    fn close(&mut self) {
        if let Some(hud) = self.hud.take() {
            hud.destroy();
            crate::hud_area::wait_for_hud(false);
            std::thread::sleep(SETTLE);
        }
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn swap_offer_card_plays_the_prepared_frames() {
    let _live = crate::common::uia::live_window();
    let mut card = Card {
        adapter: Win32RuntimeAdapter::new(),
        hud: None,
        names: Default::default(),
        pin: ComparisonPin {
            width: 0,
            elapsed: Duration::ZERO,
            reduced: false,
            ground: 0,
        },
        size: (0, 0),
        shown: None,
    };
    assert_offer_card_conforms(&mut card);
    pin_comparison(None);
}
