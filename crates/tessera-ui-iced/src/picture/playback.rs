// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use tessera_ui::preview::artwork::{
    PictureAction, PictureBudget, PictureBudgetRequest, PictureBudgetWait, PictureContext,
    PictureEvent, PicturePlayer, PictureQueue, PictureReservation, PictureSource, PictureSpec,
    Playback, picture_preparation_bytes,
};

use crate::shell::LoopWaker;

type Image = iced::widget::image::Handle;

struct PreparedImage {
    image: Image,
    reservation: PictureReservation,
}

impl PreparedImage {
    fn show(self) -> Image {
        let Self { image, reservation } = self;
        drop(reservation);
        image
    }
}

enum Delivery {
    Ready {
        ticket: u64,
        image: Option<(PreparedImage, u32, u32, u32, bool)>,
    },
    BudgetAvailable(u64),
}

struct State {
    player: PicturePlayer,
    sender: mpsc::Sender<Delivery>,
    receiver: mpsc::Receiver<Delivery>,
    wait: Option<(u64, PictureBudgetWait)>,
    image: Option<Image>,
    pending: Option<u64>,
    wake: Option<u128>,
    started: Instant,
    closed: bool,
    /// Starts a turn of the loop when a worker delivers.
    waker: LoopWaker,
}

impl Default for State {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            player: PicturePlayer::default(),
            sender,
            receiver,
            wait: None,
            image: None,
            pending: None,
            wake: None,
            started: Instant::now(),
            closed: false,
            waker: LoopWaker::default(),
        }
    }
}

impl State {
    fn event(&mut self, now: u128, event: PictureEvent) {
        let action = self.player.event(now, event);
        self.apply(now, action);
    }

    fn apply(&mut self, now: u128, mut action: PictureAction) {
        loop {
            if action.drop {
                self.wait = None;
                self.pending = None;
                self.wake = None;
            }
            if action.discard_non_visible {
                while self.receiver.try_recv().is_ok() {}
            }
            if action.clear {
                self.image = None;
            }
            if let Some(delay) = action.wake_ms {
                self.wake = Some(now.saturating_add(u128::from(delay)));
            }
            let Some((ticket, playback)) = action.prepare else {
                break;
            };
            let Some(spec) = self.player.spec().cloned() else {
                break;
            };
            let bytes = match playback {
                Playback::Still => spec.still_bytes,
                Playback::At(_) => spec.frame_bytes,
            };
            let Some(bytes) = bytes else {
                action = self.player.event(now, PictureEvent::Failed { ticket });
                continue;
            };
            let sender = self.sender.clone();
            let waker = self.waker.clone();
            let request = PictureBudget::shared().reserve_or_wait(bytes, move || {
                let _ = sender.send(Delivery::BudgetAvailable(ticket));
                waker.wake();
            });
            match request {
                None => {
                    action = self.player.event(now, PictureEvent::Failed { ticket });
                }
                Some(PictureBudgetRequest::Waiting(wait)) => {
                    self.wait = Some((ticket, wait));
                    action = self
                        .player
                        .event(now, PictureEvent::BudgetBlocked { ticket });
                }
                Some(PictureBudgetRequest::Reserved(reservation)) => {
                    self.wait = None;
                    let sender = self.sender.clone();
                    let waker = self.waker.clone();
                    let cancellation = self.player.cancellation();
                    let submitted = PictureQueue::shared().submit(
                        cancellation,
                        move || render(spec, playback, reservation),
                        move |image| {
                            let _ = sender.send(Delivery::Ready {
                                ticket,
                                image: image.flatten(),
                            });
                            waker.wake();
                        },
                    );
                    if submitted.is_ok() {
                        self.pending = Some(ticket);
                        action = self.player.event(now, PictureEvent::Queued { ticket });
                    } else {
                        action = self.player.event(now, PictureEvent::Busy { ticket });
                    }
                }
            }
        }
    }

    fn receive(&mut self, now: u128) {
        while let Ok(delivery) = self.receiver.try_recv() {
            self.deliver(now, delivery);
        }
    }

    fn deliver(&mut self, now: u128, delivery: Delivery) {
        match delivery {
            Delivery::BudgetAvailable(ticket)
                if self
                    .wait
                    .as_ref()
                    .is_some_and(|(waiting, _)| *waiting == ticket) =>
            {
                self.wait = None;
                self.event(now, PictureEvent::BudgetAvailable { ticket });
            }
            Delivery::BudgetAvailable(_) => {}
            Delivery::Ready { ticket, image } => {
                if self.pending != Some(ticket) {
                    return;
                }
                self.pending = None;
                let Some((image, duration_ms, loop_ms, frame_ms, letters_pending)) = image else {
                    self.event(now, PictureEvent::Failed { ticket });
                    return;
                };
                let action = self.player.event(
                    now,
                    PictureEvent::Prepared {
                        ticket,
                        duration_ms,
                        loop_ms,
                        frame_ms,
                        letters_pending,
                    },
                );
                if action.show.is_some() {
                    self.image = Some(image.show());
                } else {
                    drop(image);
                }
                self.apply(now, action);
            }
        }
    }
}

fn render(
    mut spec: PictureSpec,
    playback: Playback,
    reservation: PictureReservation,
) -> Option<(PreparedImage, u32, u32, u32, bool)> {
    spec.context.playback = playback;
    let frame = spec.source.artwork(spec.context)?;
    let timing = (frame.duration_ms, frame.loop_ms, frame.frame_ms);
    let pixels = frame.raster(spec.pixels.0, spec.pixels.1)?;
    Some((
        PreparedImage {
            image: iced::widget::image::Handle::from_rgba(
                pixels.width as u32,
                pixels.height as u32,
                pixels.rgba,
            ),
            reservation,
        },
        timing.0,
        timing.1,
        timing.2,
        frame.letters_pending,
    ))
}

#[derive(Clone)]
pub(crate) struct Picture {
    pub(crate) source: PictureSource,
    reduced_motion: bool,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Picture")
            .field("source", &self.source)
            .field("reduced_motion", &self.reduced_motion)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && self.reduced_motion == other.reduced_motion
    }
}

impl Picture {
    pub(crate) fn new(node: &tessera_ui::toolkit::factory::ResolvedNode) -> Self {
        Self {
            source: PictureSource::of(node),
            reduced_motion: true,
            state: Arc::new(Mutex::new(State::default())),
        }
    }

    pub(crate) fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub(crate) fn reuse(&mut self, previous: &Self) {
        self.state = Arc::clone(&previous.state);
    }

    pub(crate) fn shares_work_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }

    pub(crate) fn cancel(&self) {
        let mut state = self.state.lock().unwrap();
        let now = state.started.elapsed().as_millis();
        state.closed = true;
        state.event(
            now,
            PictureEvent::Visibility {
                visible: false,
                attached: false,
            },
        );
    }

    /// Follows what the window shows now, and wakes the loop through `waker` when a worker has
    /// something for the next turn.
    pub(crate) fn prepare(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        scale: f32,
        waker: &LoopWaker,
    ) {
        let now = {
            let mut state = self.state.lock().unwrap();
            state.waker = waker.clone();
            state.started.elapsed()
        };
        self.prepare_at(dark, width, height, scale, now);
    }

    /// Tells the player whether the window of the picture is minimized.
    pub(crate) fn occlude(&self, minimized: bool) {
        let mut state = self.state.lock().unwrap();
        let now = state.started.elapsed().as_millis();
        let visible = !minimized;
        state.event(now, PictureEvent::Occlusion { visible });
    }

    /// When the player asked to be called again.
    pub(crate) fn due(&self) -> Option<Instant> {
        let state = self.state.lock().unwrap();
        let wake = state.wake.filter(|_| !state.closed)?;
        let wake = Duration::from_millis(u64::try_from(wake).ok()?);
        state.started.checked_add(wake)
    }

    fn prepare_at(&self, dark: bool, width: u32, height: u32, scale: f32, elapsed: Duration) {
        let now = elapsed.as_millis();
        let mut state = self.state.lock().unwrap();
        if state.closed {
            return;
        }
        let pixels = (
            (width as f32 * scale).ceil() as u32,
            (height as f32 * scale).ceil() as u32,
        );
        let bytes = picture_preparation_bytes(pixels.0, pixels.1, false);
        state.event(
            now,
            PictureEvent::Input(Box::new(PictureSpec {
                source: self.source.clone(),
                context: PictureContext {
                    dark,
                    high_contrast: false,
                    size: (f64::from(width), f64::from(height)),
                    playback: Playback::Still,
                },
                pixels,
                reduced_motion: self.reduced_motion,
                still_bytes: bytes,
                frame_bytes: bytes,
            })),
        );
        state.event(
            now,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        );
        state.receive(now);
        if state.wake.is_some_and(|wake| now >= wake) {
            state.wake = None;
            state.event(now, PictureEvent::Wake);
        }
    }

    #[cfg(test)]
    pub(crate) fn prepare_for_snapshot(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        scale: f32,
        elapsed: Duration,
    ) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.prepare_at(dark, width, height, scale, elapsed);
            let mut state = self.state.lock().unwrap();
            if state.pending.is_none() {
                break;
            }
            let delivery = state
                .receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("picture preparation timed out");
            state.deliver(elapsed.as_millis(), delivery);
        }
    }

    pub(crate) fn image(&self, _dark: bool, _width: u32, _height: u32) -> Option<Image> {
        self.state.lock().unwrap().image.clone()
    }

    #[cfg(test)]
    pub(crate) fn image_at(
        &self,
        dark: bool,
        width: u32,
        height: u32,
        _elapsed: Duration,
    ) -> Option<Image> {
        self.image(dark, width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_picture_does_not_restart_or_schedule_another_wake() {
        use std::rc::Rc;
        use tessera_ui::toolkit::component::{NodeKind, PreviewFrame, TreeNode};
        use tessera_ui::toolkit::drawn::DrawnValues;
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::Rect;

        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("empty-picture"),
            NodeKind::Preview,
        )
        .with_preview(PreviewFrame::monitor_topology(0.6));
        let node = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 72,
                height: 48,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let store = crate::mirror::MirrorStore::new();
        let _peer = crate::mirror::IcedPeer::new(&node, &store);
        let items = crate::surface_draw::plan(&store, Surface::Preferences);
        let crate::surface_draw::Widget::Picture(picture) = &items[0].widget else {
            panic!("the empty preview must use the picture control");
        };
        picture.prepare_at(false, 72, 48, 1.0, Duration::ZERO);
        let cancellation = picture.state.lock().unwrap().player.cancellation();
        for elapsed in 1..=3 {
            picture.prepare_at(false, 72, 48, 1.0, Duration::from_millis(elapsed));
            let state = picture.state.lock().unwrap();
            assert!(
                state.player.cancellation().shares_with(&cancellation),
                "unchanged input must not restart"
            );
            assert!(state.image.is_none());
            assert!(state.pending.is_none());
            assert!(state.wake.is_none());
        }
    }

    #[test]
    fn showing_a_frame_releases_its_preparation_budget() {
        let budget = PictureBudget::new(8);
        let frame = PreparedImage {
            image: Image::from_rgba(1, 1, vec![1, 2, 3, 255]),
            reservation: budget.reserve(8).unwrap(),
        };
        assert!(budget.reserve(1).is_none());
        let image = frame.show();
        let retained = image.clone();
        assert!(budget.reserve(8).is_some());
        assert!(matches!(retained, Image::Rgba { .. }));
        assert!(matches!(
            image,
            Image::Rgba {
                width: 1,
                height: 1,
                ..
            }
        ));
    }

    #[test]
    fn visible_clones_share_pixels_and_do_not_hold_the_preparation_budget() {
        let budget = PictureBudget::new(8);
        let mut visible = Vec::new();
        for _ in 0..32 {
            let frame = PreparedImage {
                image: Image::from_rgba(1, 1, vec![1, 2, 3, 255]),
                reservation: budget.reserve(8).unwrap(),
            };
            assert!(budget.reserve(1).is_none());
            let image = frame.show();
            let clone = image.clone();
            let (
                Image::Rgba {
                    pixels: original, ..
                },
                Image::Rgba { pixels: cloned, .. },
            ) = (&image, &clone)
            else {
                panic!("RGBA image")
            };
            assert_eq!(
                original.as_ptr(),
                cloned.as_ptr(),
                "clones share pixel bytes"
            );
            visible.push((image, clone));
        }
        assert!(
            budget.reserve(8).is_some(),
            "visible pictures do not use the preparation budget"
        );
        assert_eq!(visible.len(), 32);
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn replacing_the_visible_frame_releases_the_old_frame() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Pixels {
            data: [u8; 4],
            drops: Arc<AtomicUsize>,
        }
        impl AsRef<[u8]> for Pixels {
            fn as_ref(&self) -> &[u8] {
                &self.data
            }
        }
        impl Drop for Pixels {
            fn drop(&mut self) {
                self.drops.fetch_add(1, Ordering::SeqCst);
            }
        }
        let drops = Arc::new(AtomicUsize::new(0));
        let bytes = iced::advanced::graphics::core::Bytes::from_owner(Pixels {
            data: [1, 2, 3, 255],
            drops: Arc::clone(&drops),
        });
        let first = Image::from_rgba(1, 1, bytes);
        let retained = first.clone();
        let mut state = State {
            image: Some(first),
            ..State::default()
        };
        state.image = Some(Image::from_rgba(1, 1, vec![4, 5, 6, 255]));
        assert_eq!(
            drops.load(Ordering::SeqCst),
            0,
            "an external clone still owns the old bytes"
        );
        drop(retained);
        assert_eq!(
            drops.load(Ordering::SeqCst),
            1,
            "the adapter released its old frame"
        );
    }

    #[test]
    fn discarding_future_frames_keeps_the_visible_image() {
        let budget = PictureBudget::new(8);
        let mut state = State::default();
        let visible = Image::from_rgba(1, 1, vec![1, 2, 3, 255]);
        state.image = Some(visible.clone());
        assert!(
            state
                .sender
                .send(Delivery::Ready {
                    ticket: 1,
                    image: Some((
                        PreparedImage {
                            image: Image::from_rgba(1, 1, vec![4, 5, 6, 255]),
                            reservation: budget.reserve(8).unwrap(),
                        },
                        0,
                        0,
                        0,
                        false,
                    )),
                })
                .is_ok()
        );
        state.apply(
            0,
            PictureAction {
                discard_non_visible: true,
                ..PictureAction::default()
            },
        );
        assert!(budget.reserve(8).is_some());
        assert_eq!(state.image, Some(visible));
    }
}
