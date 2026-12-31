// SPDX-License-Identifier: GPL-3.0-or-later
//! The real GTK offer card under the neutral playback contract, for GTK and libadwaita.

use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudPictureSource, HudSurface};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::hud::{ComparisonPin, GtkHud};
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};

struct Card {
    hud: GtkHud,
    size: (i32, i32),
    shown: Option<OfferCardCase>,
}

impl Card {
    fn pictures(&self) -> [gtk4::cairo::ImageSurface; 2] {
        let surfaces = [(); 2].map(|()| {
            gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, self.size.0, self.size.1)
                .expect("a picture surface")
        });
        let [left, right] = surfaces
            .each_ref()
            .map(|surface| gtk4::cairo::Context::new(surface).expect("a context"));
        self.hud.paint_comparison([&left, &right], self.size);
        surfaces
    }
}

/// Cairo's premultiplied native-endian ARGB as straight RGBA.
fn read(mut surface: gtk4::cairo::ImageSurface) -> Thumbnail {
    let (width, height) = (surface.width() as usize, surface.height() as usize);
    surface.flush();
    let mut rgba = surface.data().expect("picture pixels").to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [b, g, r, a] = u32::from_ne_bytes(*pixel).to_le_bytes();
        let straight = |c: u8| match u32::from(a) {
            0 => 0,
            a => ((u32::from(c) * 255 + a / 2) / a).min(255) as u8,
        };
        *pixel = [straight(r), straight(g), straight(b), a];
    }
    Thumbnail {
        width,
        height,
        rgba,
    }
}

impl RealizedOfferCard for Card {
    fn show(&mut self, case: &OfferCardCase) {
        self.shown = Some(case.clone());
        gtk4::Settings::default()
            .expect("settings")
            .set_gtk_enable_animations(case.motion == ArtworkMotion::Normal);
        self.size = (
            (case.size.0 * case.scale) as i32,
            (case.size.1 * case.scale) as i32,
        );
        // A light desktop: the HUD is dark whatever the desktop is, so this is the regression.
        gtk4::Settings::default()
            .expect("settings")
            .set_gtk_application_prefer_dark_theme(false);
        self.hud.pin_comparison(ComparisonPin {
            size: case.size,
            scale: case.scale,
            drawn: case.drawn,
        });
        let mut notice = HudNotice::told(Level::Info, "swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(case.before.layout),
            HudPictureSource::BuiltIn(case.after.layout),
        ));
        self.hud.show(&Hud::tree(&notice));
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.hud.retained_comparisons() == 0 {
            assert!(Instant::now() < deadline, "the comparison was not prepared");
            self.pictures();
            gtk4::glib::MainContext::default().iteration(false);
        }
        self.hud.advance_comparison(Duration::ZERO);
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.hud
            .advance_comparison(Duration::from_millis(u64::from(elapsed_ms)));
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        self.pictures().map(read)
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
        self.hud.retained_comparisons()
    }

    fn close(&mut self) {
        self.hud.destroy();
    }
}

/// Runs the playback contract on the real card, placed within `work_area`.
pub fn assert_hud_plays_swap_offer(app_id: &str, work_area: tessera_core::geometry::Rect) {
    let app = gtk4::Application::builder().application_id(app_id).build();
    let hud = GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    );
    hud.place_within(work_area);
    assert_offer_card_conforms(&mut Card {
        hud,
        size: (0, 0),
        shown: None,
    });
}
