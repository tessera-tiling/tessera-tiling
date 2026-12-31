// SPDX-License-Identifier: GPL-3.0-or-later
//! The real Qt offer card under the neutral playback contract.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Level;
use tessera_ui_qt::hud::{HUD_URL, card_content};
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};

use crate::support;

pub const TESTS: &[(&str, fn())] = &[(
    "hud_swap_playback::swap_offer_card_plays_the_prepared_frames",
    swap_offer_card_plays_the_prepared_frames,
)];

const PICTURES: [&str; 2] = ["comparison-now", "comparison-suggested"];

struct Card {
    root: Root,
    size: (u32, u32),
    shown: Option<OfferCardCase>,
}

impl Card {
    fn wait_for_pictures(&self) {
        support::wait_for("the comparison pictures", || {
            PICTURES
                .iter()
                .all(|name| self.root.text_of(name, "imageReady").as_deref() == Some("true"))
                .then_some(())
        });
        support::settle();
    }
}

impl RealizedOfferCard for Card {
    fn show(&mut self, case: &OfferCardCase) {
        self.shown = Some(case.clone());
        self.size = (case.size.0 * case.scale, case.size.1 * case.scale);
        tessera_ui_qt::hud::pin_comparison_size(self.size);
        let reduced = case.motion != ArtworkMotion::Normal;
        assert!(
            self.root
                .set_text("hud", "lessMotion", &reduced.to_string())
        );
        let mut notice = HudNotice::told(Level::Info, "swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(case.before.layout),
            HudPictureSource::BuiltIn(case.after.layout),
        ));
        let content = card_content(
            &Hud::tree(&notice),
            &Localizer::with_locale("en"),
            &case.drawn,
        );
        support::show_card(
            self.root,
            &content,
            &case.drawn,
            TextDirection::Ltr,
            Some(Rect::new(0, 0, 1120, 900).expect("a work area")),
            60_000,
        );
        support::wait_for("the prepared comparison", || {
            tessera_ui_qt::hud::advance_comparison(Duration::ZERO).then_some(())
        });
        // The column follows the card's room; the contract fixes the picture's pixels instead.
        let scale = self.root.item_scale(PICTURES[0]);
        for name in PICTURES {
            let width = f64::from(self.size.0) / scale;
            assert!(self.root.set_text(name, "width", &width.to_string()));
        }
        self.wait_for_pictures();
    }

    fn advance(&mut self, elapsed_ms: u32) {
        assert!(tessera_ui_qt::hud::advance_comparison(
            Duration::from_millis(u64::from(elapsed_ms))
        ));
        self.wait_for_pictures();
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        let (width, height) = self.size;
        PICTURES.map(|name| Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba: self
                .root
                .item_rgba(name, width, height)
                .unwrap_or_else(|| panic!("{name} is not drawn at {width}x{height}")),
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
        self.root.swap_sets()
    }

    fn close(&mut self) {
        assert!(self.root.invoke("dismiss"));
        support::settle();
    }
}

fn swap_offer_card_plays_the_prepared_frames() {
    let root = support::load(HUD_URL).expect("the HUD window");
    assert_offer_card_conforms(&mut Card {
        root,
        size: (0, 0),
        shown: None,
    });
}
