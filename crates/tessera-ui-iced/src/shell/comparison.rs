// SPDX-License-Identifier: GPL-3.0-or-later
//! Preparation of the two pictures of a swap offer.

use std::sync::Arc;

use tessera_core::geometry::Rect;
use tessera_ui::hud::HudCard;
use tessera_ui::toolkit::component::Miniature;

use super::LoopWaker;

type PreparedFrames = tessera_ui::preview::artwork::PreparedSwap<iced::widget::image::Handle>;
type FrameReceiver = std::sync::mpsc::Receiver<Option<PreparedFrames>>;

#[derive(Clone, Debug)]
pub(crate) struct HudComparison {
    pub(crate) frames: Option<Arc<PreparedFrames>>,
    pub(crate) captions: [String; 2],
    pub(crate) names: [String; 2],
    pub(crate) descriptions: [String; 2],
    pub(crate) source: Option<SwapSource>,
}

#[derive(Clone, Debug)]
pub(crate) struct SwapSource {
    pub(crate) pictures: [Miniature; 2],
    pub(crate) drawn: tessera_ui::toolkit::drawn::DrawnValues,
    pub(crate) reduced_motion: bool,
    pub(crate) pending: Arc<std::sync::Mutex<Option<FrameReceiver>>>,
    /// Starts a turn of the loop when the pictures are ready.
    pub(crate) waker: LoopWaker,
}

#[cfg(test)]
thread_local! {
    /// The logical picture width a playback test fixes in place of the room of the card.
    pub(crate) static PINNED_PICTURE: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn pinned_picture() -> Option<u32> {
    PINNED_PICTURE.get()
}

impl SwapSource {
    fn request(&self, width: u32, scale: f32) {
        let source = self.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        *self.pending.lock().expect("preview receiver") = Some(receiver);
        std::thread::spawn(move || {
            let width = (width as f32 * scale).round() as u32;
            let height = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
            let frames = tessera_ui::preview::artwork::PreparedSwap::for_hud(
                &source.pictures[0],
                &source.pictures[1],
                &source.drawn,
                (width, height),
                tessera_ui::hud::HUD_SCHEME.is_dark(),
                source.reduced_motion,
            )
            .and_then(|frames| {
                frames.map(|frame| {
                    let image = frame.pixels;
                    Some(iced::widget::image::Handle::from_rgba(
                        image.width.try_into().ok()?,
                        image.height.try_into().ok()?,
                        image.rgba,
                    ))
                })
            });
            let _ = sender.send(frames);
            source.waker.wake();
        });
    }
}

impl HudComparison {
    pub(crate) fn request(&self, card: &HudCard, area: Rect, scale: f32) {
        if let Some(source) = &self.source {
            let room = tessera_ui::hud::fit_swap_card(card, area, None).text_room;
            let width = tessera_ui::hud::swap_picture_width(room);
            #[cfg(test)]
            let width = pinned_picture().or(width);
            if let Some(width) = width {
                source.request(width, scale);
            }
        }
    }

    pub(crate) fn poll(&mut self) {
        let Some(source) = &self.source else { return };
        let mut pending = source.pending.lock().expect("preview receiver");
        if let Some(result) = pending
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            if let Some(frames) = result {
                self.frames = Some(Arc::new(frames));
            }
            *pending = None;
        }
    }
}
