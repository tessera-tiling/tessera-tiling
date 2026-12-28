// SPDX-License-Identifier: GPL-3.0-or-later
//! Prepares picture pixels off the GTK thread and keeps Cairo surfaces for repainting.

use std::cell::RefCell;
use std::rc::Weak;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, mpsc};
use std::time::Duration;

use gtk4::{cairo, glib, prelude::*};
use tessera_ui::preview::artwork::{
    PREPARED_BYTES_LIMIT, PaintedFrame, PictureContext, PictureSource, Playback, PreparedAnimation,
};
use tessera_ui::toolkit::factory::ResolvedNode;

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
    Still(Option<Pixels>),
    Animation(Option<AnimationPixels>),
}

struct AnimationPixels {
    frames: Vec<Pixels>,
    duration_ms: u32,
    loop_ms: u32,
    frame_ms: u32,
}

struct Job {
    source: PictureSource,
    context: PictureContext,
    size: (u32, u32),
    animated: bool,
    cancelled: Arc<AtomicBool>,
    result: mpsc::Sender<Message>,
}

static WORKER: LazyLock<mpsc::SyncSender<Job>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::sync_channel::<Job>(1);
    std::thread::Builder::new()
        .name("picture-raster".into())
        .spawn(move || {
            while let Ok(job) = receiver.recv() {
                if job.cancelled.load(Ordering::Relaxed) {
                    continue;
                }
                let frame = |playback| {
                    job.source.artwork(PictureContext {
                        playback,
                        ..job.context
                    })
                };
                let allowed = (job.size.0 as usize)
                    .checked_mul(job.size.1 as usize)
                    .and_then(|n| n.checked_mul(4))
                    .is_some_and(|n| n <= PREPARED_BYTES_LIMIT);
                let still = allowed
                    .then(|| frame(Playback::Still)?.paint(job.size.0, job.size.1))
                    .flatten()
                    .map(|frame| Pixels::from_frame(&frame));
                if job.cancelled.load(Ordering::Relaxed) {
                    continue;
                }
                if job.result.send(Message::Still(still)).is_err() || !job.animated {
                    continue;
                }
                let animation = PreparedAnimation::new(job.size.0, job.size.1, |playback| {
                    if job.cancelled.load(Ordering::Relaxed) {
                        None
                    } else {
                        frame(playback)
                    }
                })
                .and_then(|prepared| {
                    let end = prepared.duration_ms.max(prepared.loop_ms);
                    let mut frames = Vec::new();
                    for ms in (0..end.max(1)).step_by(prepared.frame_ms as usize) {
                        if job.cancelled.load(Ordering::Relaxed) {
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
                    })
                });
                if !job.cancelled.load(Ordering::Relaxed) {
                    let _ = job.result.send(Message::Animation(animation));
                }
            }
        })
        .expect("picture raster worker");
    sender
});

enum Frames {
    Pending,
    Still(cairo::ImageSurface),
    Animated {
        frames: Vec<cairo::ImageSurface>,
        duration_ms: u32,
        loop_ms: u32,
        frame_ms: u32,
    },
    Failed,
}

pub(super) struct PreviewCache {
    key: Key,
    frames: Frames,
    cancelled: Arc<AtomicBool>,
    fallback: bool,
}

impl Drop for PreviewCache {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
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
        let cancelled = Arc::new(AtomicBool::new(false));
        let (result, receiver) = mpsc::channel();
        let mut job = Some(Job {
            source: PictureSource::of(&key.node),
            context,
            size,
            animated,
            cancelled: Arc::clone(&cancelled),
            result,
        });
        let weak_area = area.downgrade();
        let token = Arc::clone(&cancelled);
        glib::timeout_add_local(Duration::from_millis(10), move || {
            let (Some(cache), Some(area)) = (cache.upgrade(), weak_area.upgrade()) else {
                return glib::ControlFlow::Break;
            };
            if token.load(Ordering::Relaxed) {
                return glib::ControlFlow::Break;
            }
            if let Some(pending) = job.take() {
                match WORKER.try_send(pending) {
                    Ok(()) => {}
                    Err(mpsc::TrySendError::Full(pending)) => job = Some(pending),
                    Err(mpsc::TrySendError::Disconnected(_)) => return glib::ControlFlow::Break,
                }
            }
            while let Ok(message) = receiver.try_recv() {
                let mut cache = cache.borrow_mut();
                let Some(cache) = cache
                    .as_mut()
                    .filter(|cache| Arc::ptr_eq(&cache.cancelled, &token))
                else {
                    return glib::ControlFlow::Break;
                };
                match message {
                    Message::Still(frame) => {
                        cache.frames = frame
                            .and_then(Pixels::surface)
                            .map_or(Frames::Failed, Frames::Still);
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
                            ))
                        });
                        if let Some((frames, duration_ms, loop_ms, frame_ms)) = surfaces {
                            cache.frames = Frames::Animated {
                                frames,
                                duration_ms,
                                loop_ms,
                                frame_ms,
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
            Frames::Still(frame) => Some(frame),
            Frames::Animated {
                frames,
                duration_ms,
                loop_ms,
                frame_ms,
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
