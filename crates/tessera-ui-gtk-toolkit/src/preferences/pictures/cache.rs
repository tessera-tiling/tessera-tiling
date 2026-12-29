// SPDX-License-Identifier: GPL-3.0-or-later
//! Prepares picture pixels off the GTK thread and keeps Cairo surfaces for repainting.

use std::cell::RefCell;
use std::rc::Weak;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::{cairo, glib, prelude::*};
use tessera_ui::preview::artwork::{
    PaintedFrame, PictureBudget, PictureCancellation, PictureContext, PictureQueue,
    PictureReservation, PictureSource, Playback, PreparedAnimation,
};
use tessera_ui::toolkit::factory::ResolvedNode;

#[cfg(test)]
thread_local! {
    pub(super) static TEST_GATE: RefCell<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>> = const { RefCell::new(None) };
}

struct Key {
    node: ResolvedNode,
    context: PictureContext,
    size: (u32, u32),
    animated: bool,
}

struct Pixels {
    bytes: Vec<u8>,
    size: (u32, u32),
}

impl Pixels {
    fn from_frame(frame: &PaintedFrame) -> Self {
        let mut bytes = Vec::with_capacity(frame.pixels.rgba.len());
        for [r, g, b, a] in frame.pixels.rgba.as_chunks::<4>().0 {
            let component = |v: u8| (u32::from(v) * u32::from(*a) + 127) / 255;
            bytes.extend_from_slice(
                &((u32::from(*a) << 24)
                    | (component(*r) << 16)
                    | (component(*g) << 8)
                    | component(*b))
                .to_ne_bytes(),
            );
        }
        Self {
            bytes,
            size: (frame.pixels.width as u32, frame.pixels.height as u32),
        }
    }

    fn surface(self) -> Option<cairo::ImageSurface> {
        cairo::ImageSurface::create_for_data(
            self.bytes,
            cairo::Format::ARgb32,
            self.size.0 as i32,
            self.size.1 as i32,
            (self.size.0 * 4) as i32,
        )
        .ok()
    }
}

enum Message {
    Still(Option<(Pixels, PictureReservation)>),
    Animation(Option<AnimationPixels>),
}

struct AnimationPixels {
    frames: Vec<Pixels>,
    duration_ms: u32,
    loop_ms: u32,
    frame_ms: u32,
    reservation: PictureReservation,
}

enum Frames {
    Pending,
    Still {
        frame: cairo::ImageSurface,
        _reservation: PictureReservation,
    },
    Animated {
        frames: Vec<cairo::ImageSurface>,
        duration_ms: u32,
        loop_ms: u32,
        frame_ms: u32,
        _reservation: PictureReservation,
    },
    Failed,
}

pub(super) struct PreviewCache {
    key: Key,
    frames: Frames,
    cancelled: PictureCancellation,
    fallback: bool,
}

impl Drop for PreviewCache {
    fn drop(&mut self) {
        self.cancelled.cancel();
    }
}

impl PreviewCache {
    pub fn is_animation_fallback(&self) -> bool {
        self.fallback
    }

    pub fn is_preparing_animation(&self) -> bool {
        self.key.animated && !self.fallback && !matches!(self.frames, Frames::Animated { .. })
    }

    pub fn matches(
        &self,
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
    ) -> bool {
        self.matches_node(node, compact)
            && self.key.context == context
            && self.key.size == size
            && self.key.animated == animated
    }

    pub fn matches_node(&self, node: &ResolvedNode, compact: bool) -> bool {
        let old = &self.key.node;
        old.id == node.id
            && old.preview == node.preview
            && old.miniature == node.miniature
            && old.diagram == node.diagram
            && old.monitor_topology == node.monitor_topology
            && old.compact == compact
            && *old.drawn == *node.drawn
    }

    fn key(
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
    ) -> Key {
        let mut node = node.clone();
        node.compact = compact;
        Key {
            node,
            context,
            size,
            animated,
        }
    }

    pub fn prepare(
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
        area: &gtk4::DrawingArea,
        cache: Weak<RefCell<Option<Self>>>,
    ) -> Self {
        let key = Self::key(node, compact, context, size, animated);
        let cancelled = PictureCancellation::default();
        let (result, receiver) = mpsc::channel();
        let source = PictureSource::of(&key.node);
        let mut submitted = false;
        let weak_area = area.downgrade();
        let token = cancelled.clone();
        #[cfg(test)]
        let mut gate = TEST_GATE.with_borrow_mut(Option::take);
        glib::timeout_add_local(Duration::from_millis(10), move || {
            let (Some(cache), Some(area)) = (cache.upgrade(), weak_area.upgrade()) else {
                return glib::ControlFlow::Break;
            };
            if token.is_cancelled() {
                return glib::ControlFlow::Break;
            }
            if !submitted {
                let source = source.clone();
                let still_result = result.clone();
                let animation_result = result.clone();
                let worker_token = token.clone();
                #[cfg(test)]
                let gate = gate.take();
                submitted = PictureQueue::shared()
                    .submit(
                        token.clone(),
                        move || {
                            let frame = |playback| {
                                source.artwork(PictureContext {
                                    playback,
                                    ..context
                                })
                            };
                            let still = PictureBudget::shared()
                                .reserve_raster(size.0, size.1, 2)
                                .and_then(|reservation| {
                                    let pixels = Pixels::from_frame(
                                        &frame(Playback::Still)?.paint(size.0, size.1)?,
                                    );
                                    Some((pixels, reservation))
                                });
                            #[cfg(test)]
                            if let Some((started, release)) = gate {
                                let _ = started.send(());
                                let _ = release.recv();
                            }
                            if worker_token.is_cancelled()
                                || still_result.send(Message::Still(still)).is_err()
                                || !animated
                            {
                                return None;
                            }
                            let first = frame(Playback::At(0))?;
                            let frame_ms = first.frame_ms.max(1);
                            let count = 1usize
                                .checked_add(
                                    (first.duration_ms.max(first.loop_ms).saturating_sub(1)
                                        / frame_ms) as usize,
                                )?
                                .checked_add(usize::from(
                                    first.loop_ms == 0 && first.duration_ms > 0,
                                ))?;
                            let reservation = PictureBudget::shared().reserve_raster(
                                size.0,
                                size.1,
                                count.checked_mul(2)?,
                            )?;
                            let prepared = PreparedAnimation::new(size.0, size.1, |playback| {
                                if worker_token.is_cancelled() {
                                    None
                                } else {
                                    frame(playback)
                                }
                            })?;
                            let end = prepared.duration_ms.max(prepared.loop_ms);
                            let mut frames = Vec::with_capacity(count);
                            for ms in (0..end.max(1)).step_by(prepared.frame_ms as usize) {
                                if worker_token.is_cancelled() {
                                    return None;
                                }
                                frames.push(Pixels::from_frame(prepared.at(ms)));
                            }
                            if prepared.loop_ms == 0 && prepared.duration_ms > 0 {
                                frames.push(Pixels::from_frame(prepared.at(prepared.duration_ms)));
                            }
                            Some(AnimationPixels {
                                frames,
                                duration_ms: prepared.duration_ms,
                                loop_ms: prepared.loop_ms,
                                frame_ms: prepared.frame_ms,
                                reservation,
                            })
                        },
                        move |animation| {
                            let _ = animation_result.send(Message::Animation(animation.flatten()));
                        },
                    )
                    .is_ok();
            }
            while let Ok(message) = receiver.try_recv() {
                let mut cache = cache.borrow_mut();
                let Some(cache) = cache
                    .as_mut()
                    .filter(|cache| !token.is_cancelled() && cache.cancelled.shares_with(&token))
                else {
                    return glib::ControlFlow::Break;
                };
                match message {
                    Message::Still(frame) => {
                        cache.frames = frame
                            .and_then(|(frame, reservation)| {
                                frame.surface().map(|frame| (frame, reservation))
                            })
                            .map_or(Frames::Failed, |(frame, reservation)| Frames::Still {
                                frame,
                                _reservation: reservation,
                            });
                        area.queue_draw();
                        if !animated {
                            return glib::ControlFlow::Break;
                        }
                    }
                    Message::Animation(animation) => {
                        let surfaces = animation.and_then(|animation| {
                            Some((
                                animation
                                    .frames
                                    .into_iter()
                                    .map(Pixels::surface)
                                    .collect::<Option<Vec<_>>>()?,
                                animation.duration_ms,
                                animation.loop_ms,
                                animation.frame_ms,
                                animation.reservation,
                            ))
                        });
                        if let Some((frames, duration_ms, loop_ms, frame_ms, reservation)) =
                            surfaces
                        {
                            cache.frames = Frames::Animated {
                                frames,
                                duration_ms,
                                loop_ms,
                                frame_ms,
                                _reservation: reservation,
                            };
                        } else {
                            cache.fallback = true;
                        }
                        area.queue_draw();
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
        Self {
            key,
            frames: Frames::Pending,
            cancelled,
            fallback: false,
        }
    }

    pub fn at(&self, elapsed_ms: u32) -> Option<&cairo::ImageSurface> {
        match &self.frames {
            Frames::Still { frame, .. } => Some(frame),
            Frames::Animated {
                frames,
                duration_ms,
                loop_ms,
                frame_ms,
                ..
            } => {
                let index = if *loop_ms > 0 {
                    (elapsed_ms % loop_ms) / frame_ms
                } else if elapsed_ms >= *duration_ms {
                    return frames.last();
                } else {
                    elapsed_ms / frame_ms
                };
                frames.get(index as usize)
            }
            Frames::Pending | Frames::Failed => None,
        }
    }
}
