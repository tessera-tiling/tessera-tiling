// SPDX-License-Identifier: GPL-3.0-or-later
//! The real iced offer card under the neutral playback contract, painted by tiny-skia.

use std::sync::{Arc, Weak};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::Headless as _;
use tessera_ui::preview::artwork::PreparedSwap;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Level;
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};

use super::*;
use crate::hud_draw::{Parts, SWAP_PICTURES};

type Frames = PreparedSwap<iced::widget::image::Handle>;

struct Card {
    runtime: crate::IcedRuntime,
    surface: Box<dyn tessera_ui::HudSurface>,
    renderer: iced::Renderer,
    state: State,
    elapsed: Duration,
    scale: u32,
    shown: Option<OfferCardCase>,
    /// Every frame set the card was seen to hold.
    seen: Vec<Weak<Frames>>,
}

impl Card {
    fn tick(&mut self) {
        let _ = update(
            &mut self.state,
            Message::Tick(Instant::now()),
            &self.runtime.shared,
        );
    }

    /// Waits for the worker of the card and lets the next tick take its frames.
    fn finish(&mut self) {
        let pending = self
            .state
            .slots
            .values()
            .next()
            .and_then(|slot| slot.view.comparison.as_ref())
            .and_then(|comparison| comparison.source.as_ref())
            .and_then(|source| source.pending.lock().unwrap().take().map(|r| (r, source)));
        if let Some((receiver, source)) = pending {
            let result = receiver
                .recv_timeout(Duration::from_secs(5))
                .expect("preview worker finished");
            let (sender, receiver) = std::sync::mpsc::channel();
            sender.send(result).unwrap();
            *source.pending.lock().unwrap() = Some(receiver);
        }
        self.tick();
    }
}

impl RealizedOfferCard for Card {
    fn show(&mut self, case: &OfferCardCase) {
        use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
        PINNED_PICTURE.set(Some(case.size.0));
        self.shown = Some(case.clone());
        self.scale = case.scale;
        self.elapsed = Duration::ZERO;
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(case.before.layout),
            HudPictureSource::BuiltIn(case.after.layout),
        ));
        self.surface.show(&Hud::tree(&notice));
        self.tick();
        self.finish();
        // The appearance, motion and scale of the case, as the desktop would report them.
        let slot = self.state.slots.values_mut().next().expect("a card shows");
        let reduced = case.motion != ArtworkMotion::Normal;
        slot.scale = case.scale as f32;
        slot.view.reduced_motion = reduced;
        let card = slot.view.card;
        let comparison = slot.view.comparison.as_mut().expect("an offer");
        comparison.frames = None;
        let source = comparison.source.as_mut().expect("the pictures");
        source.drawn = case.drawn;
        source.reduced_motion = reduced;
        comparison.request(
            &card,
            Rect::new(0, 0, 1120, 900).expect("a work area"),
            case.scale as f32,
        );
        self.finish();
        let slot = self.state.slots.values().next().expect("a card shows");
        let frames = slot
            .view
            .comparison
            .as_ref()
            .expect("an offer")
            .frames
            .as_ref();
        self.seen
            .push(Arc::downgrade(frames.expect("prepared frames")));
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.elapsed = Duration::from_millis(u64::from(elapsed_ms));
        self.tick();
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        let slot = self.state.slots.values().next().expect("a card shows");
        let size = iced::Size::new(400.0, 600.0);
        // The pictures stand on the face of the card; a clear face reads them alone.
        let mut card = slot.view.clone();
        card.card.background.alpha = 0;
        card.card.shadow.alpha_percent = 0;
        let mut view = crate::hud_draw::card_element_at(&card, self.elapsed, 1.0, |index| index);
        let mut tree = iced::advanced::widget::Tree::new(&view);
        let limits = layout::Limits::new(iced::Size::ZERO, size);
        let node = view
            .as_widget_mut()
            .layout(&mut tree, &self.renderer, &limits);
        let layout = Layout::new(&node);
        let mut parts = Parts::default();
        view.as_widget_mut()
            .operate(&mut tree, layout, &self.renderer, &mut parts);
        iced::advanced::Renderer::reset(&mut self.renderer, layout.bounds());
        view.as_widget().draw(
            &tree,
            &mut self.renderer,
            &iced::Theme::Dark,
            &iced::advanced::renderer::Style {
                text_color: iced::Color::WHITE,
            },
            layout,
            iced::mouse::Cursor::Unavailable,
            &layout.bounds(),
        );
        let scale = self.scale;
        let width = size.width as u32 * scale;
        let pixels = self.renderer.screenshot(
            iced::Size::new(width, size.height as u32 * scale),
            scale as f32,
            iced::Color::TRANSPARENT,
        );
        SWAP_PICTURES.map(|id| {
            let at = parts.of(id).unwrap_or_else(|| panic!("{id} is not drawn"));
            let (x, y) = (at.x() as u32 * scale, at.y() as u32 * scale);
            let (w, h) = (at.width() * scale, at.height() * scale);
            let rgba = (y..y + h)
                .flat_map(|row| {
                    let start = ((row * width + x) * 4) as usize;
                    pixels[start..start + (w * 4) as usize].iter().copied()
                })
                .collect::<Vec<u8>>();
            let mut rgba = rgba;
            // tiny-skia holds premultiplied colour; the reference is straight.
            for pixel in rgba.as_chunks_mut::<4>().0 {
                let a = u32::from(pixel[3]);
                for c in &mut pixel[..3] {
                    if let Some(straight) = (u32::from(*c) * 255 + a / 2).checked_div(a) {
                        *c = straight.min(255) as u8;
                    }
                }
            }
            Thumbnail {
                width: w as usize,
                height: h as usize,
                rgba,
            }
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
        self.seen
            .iter()
            .filter(|frames| frames.strong_count() > 0)
            .count()
    }

    fn close(&mut self) {
        self.surface.destroy();
        self.tick();
    }
}

#[test]
fn swap_offer_card_plays_the_prepared_frames() {
    let (runtime, surface) = super::hud_of_the_shell(Duration::from_secs(60));
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia paints without a display");
    assert_offer_card_conforms(&mut Card {
        runtime,
        surface,
        renderer,
        state: State::default(),
        elapsed: Duration::ZERO,
        scale: 1,
        shown: None,
        seen: Vec::new(),
    });
    PINNED_PICTURE.set(None);
}
