// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit offer card under the neutral playback contract, drawn into bitmaps: no window is
//! ever shown.
#![allow(unsafe_code)]

use objc2::AllocAnyThread;
use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSImageView};
use objc2_foundation::NSSize;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_macos::ComparisonProbe;
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};

struct Card {
    probe: ComparisonProbe,
    size: (u32, u32),
    scale: u32,
    shown: Option<OfferCardCase>,
}

/// The picture the card's view holds, drawn by AppKit at `size` points and `scale` pixels
/// per point. The card's layout owns the size of its view, so a second view of the same
/// image and scaling draws it at the pixels the contract fixes.
fn read(card: &NSImageView, size: (u32, u32), scale: u32) -> Thumbnail {
    let points = NSSize::new(f64::from(size.0), f64::from(size.1));
    let mtm = objc2::MainThreadMarker::new().expect("the main thread");
    let view = NSImageView::new(mtm);
    view.setImage(card.image().as_deref());
    view.setImageScaling(card.imageScaling());
    view.setFrameSize(points);
    let (width, height) = ((size.0 * scale) as usize, (size.1 * scale) as usize);
    // SAFETY: null planes ask AppKit for a buffer it owns, in a constant color space.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), width as isize, height as isize, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
    }
    .expect("a bitmap");
    bitmap.setSize(points);
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
    let stride = bitmap.bytesPerRow() as usize;
    // SAFETY: AppKit owns bytesPerRow * height bytes for as long as the bitmap lives.
    let pixels = unsafe { std::slice::from_raw_parts(bitmap.bitmapData(), stride * height) };
    let mut rgba: Vec<u8> = pixels
        .chunks_exact(stride)
        .flat_map(|row| &row[..width * 4])
        .copied()
        .collect();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for c in &mut pixel[..3] {
            if let Some(straight) = (u32::from(*c) * 255 + alpha / 2).checked_div(alpha) {
                *c = straight.min(255) as u8;
            }
        }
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
        self.size = case.size;
        self.scale = case.scale;
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(case.before.layout),
            HudPictureSource::BuiltIn(case.after.layout),
        ));
        assert!(self.probe.offer(
            &Hud::tree(&notice),
            &case.drawn,
            case.size.0,
            f64::from(case.scale),
            case.motion != ArtworkMotion::Normal,
        ));
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.probe.advance(elapsed_ms);
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        self.probe
            .views()
            .expect("an offer is shown")
            .map(|view| read(&view, self.size, self.scale))
    }

    /// The product has no replay control; the offer plays again only when it is
    /// delivered again, so that is what this drives.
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
        self.probe.retained()
    }

    fn close(&mut self) {
        self.probe.close();
    }
}

pub fn run() {
    let probe = ComparisonProbe::new(&Localizer::with_locale("en"), DrawnValues::DEFAULT)
        .expect("the main thread");
    assert_offer_card_conforms(&mut Card {
        probe,
        size: (0, 0),
        scale: 1,
        shown: None,
    });
}
