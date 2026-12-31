// SPDX-License-Identifier: GPL-3.0-or-later
//! Carries the neutral picture player's actions to a Qt picture item.
#![allow(unsafe_code)]
#![expect(
    clippy::too_many_arguments,
    reason = "the method exposed to Qt takes the item's properties one by one"
)]

use std::pin::Pin;
use std::time::Instant;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QString};
use tessera_ui::preview::artwork::{
    PictureAction, PictureBudget, PictureBudgetRequest, PictureBudgetWait, PictureContext,
    PictureEvent, PicturePlayer, PictureQueue, PictureReservation, PictureSource, PictureSpec,
    Playback, picture_preparation_bytes,
};

use crate::preferences::pictures::sources::{PictureKey, lookup};

/// The clock of every player and the frame last shown, for tests that compare one frame at a
/// time: a wall clock would let the picture run ahead of the frame asked for.
#[cfg(feature = "probe")]
pub mod test_clock {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    use tessera_ui::preview::artwork::Playback;

    pub(super) static NOW: AtomicU64 = AtomicU64::new(u64::MAX);
    pub(super) static SHOWN: Mutex<Option<Playback>> = Mutex::new(None);

    pub fn set(now_ms: u64) {
        NOW.store(now_ms, Ordering::Relaxed);
    }

    /// Gives the players the wall clock back: the clock is one for the whole process.
    pub fn release() {
        NOW.store(u64::MAX, Ordering::Relaxed);
    }

    pub fn shown() -> Option<Playback> {
        *SHOWN.lock().expect("shown frame")
    }
}

fn now_ms(started: Instant) -> u128 {
    #[cfg(feature = "probe")]
    {
        let set = test_clock::NOW.load(std::sync::atomic::Ordering::Relaxed);
        if set != u64::MAX {
            return set.into();
        }
    }
    started.elapsed().as_millis()
}

struct Prepared {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    duration_ms: u32,
    loop_ms: u32,
    frame_ms: u32,
    letters_pending: bool,
    reservation: PictureReservation,
}

pub struct ArtworkPlayerRust {
    player: PicturePlayer,
    started: Instant,
    key: String,
    source: Option<PictureSource>,
    wait: Option<(u64, PictureBudgetWait)>,
    last_bad_key: String,
}

impl Default for ArtworkPlayerRust {
    fn default() -> Self {
        Self {
            player: PicturePlayer::default(),
            started: Instant::now(),
            key: String::new(),
            source: None,
            wait: None,
            last_bad_key: String::new(),
        }
    }
}

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ArtworkPlayer = super::ArtworkPlayerRust;

        #[qinvokable]
        fn configure(
            self: Pin<&mut ArtworkPlayer>,
            key: &QString,
            width: f64,
            height: f64,
            scale: f64,
            dark: bool,
            contrast: bool,
            reduced: bool,
            visible: bool,
            exposed: bool,
        );
        #[qinvokable]
        fn wake(self: Pin<&mut ArtworkPlayer>);
        #[qsignal]
        #[cxx_name = "frameReady"]
        fn frame_ready(self: Pin<&mut ArtworkPlayer>, pixels: &QByteArray, width: i32, height: i32);
        #[qsignal]
        #[cxx_name = "clearFrame"]
        fn clear_frame(self: Pin<&mut ArtworkPlayer>);
        #[qsignal]
        #[cxx_name = "scheduleWake"]
        fn schedule_wake(self: Pin<&mut ArtworkPlayer>, delay: i32);
        #[qsignal]
        #[cxx_name = "cancelWake"]
        fn cancel_wake(self: Pin<&mut ArtworkPlayer>);
    }

    impl cxx_qt::Threading for ArtworkPlayer {}
}

impl qobject::ArtworkPlayer {
    fn configure(
        mut self: Pin<&mut Self>,
        key: &QString,
        width: f64,
        height: f64,
        scale: f64,
        dark: bool,
        contrast: bool,
        reduced: bool,
        visible: bool,
        exposed: bool,
    ) {
        let key = key.to_string();
        if key.is_empty() {
            {
                let mut state = self.as_mut().rust_mut();
                state.key.clear();
                state.source = None;
            }
            self.event(PictureEvent::Empty);
            return;
        }
        if self.rust().key != key {
            let source = serde_json::from_str::<PictureKey>(&key)
                .ok()
                .and_then(|key| lookup(&key));
            let Some(source) = source else {
                if self.rust().last_bad_key != key {
                    eprintln!("Qt artwork source key is missing or stale: {key}");
                    self.as_mut().rust_mut().last_bad_key = key;
                }
                {
                    let mut state = self.as_mut().rust_mut();
                    state.key.clear();
                    state.source = None;
                }
                self.event(PictureEvent::Empty);
                return;
            };
            let mut state = self.as_mut().rust_mut();
            state.key = key;
            state.source = Some(source);
            state.last_bad_key.clear();
        }
        if width <= 0.0 || height <= 0.0 || scale <= 0.0 {
            self.event(PictureEvent::Visibility {
                visible: false,
                attached: false,
            });
            return;
        }
        let pixels = (
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        );
        let bytes = picture_preparation_bytes(pixels.0, pixels.1, false);
        let source = self
            .rust()
            .source
            .as_ref()
            .expect("resolved picture source")
            .clone();
        self.as_mut()
            .event(PictureEvent::Occlusion { visible: exposed });
        self.as_mut()
            .event(PictureEvent::Input(Box::new(PictureSpec {
                source,
                context: PictureContext {
                    dark,
                    high_contrast: contrast,
                    size: (width, height),
                    playback: Playback::Still,
                },
                pixels,
                reduced_motion: reduced,
                still_bytes: bytes,
                frame_bytes: bytes,
            })));
        self.event(PictureEvent::Visibility {
            visible,
            attached: visible,
        });
    }

    fn wake(self: Pin<&mut Self>) {
        self.event(PictureEvent::Wake);
    }

    fn event(mut self: Pin<&mut Self>, event: PictureEvent) {
        let action = {
            let mut state = self.as_mut().rust_mut();
            let now = now_ms(state.started);
            state.player.event(now, event)
        };
        self.apply(action);
    }

    fn apply(mut self: Pin<&mut Self>, action: PictureAction) {
        if action.drop {
            self.as_mut().rust_mut().wait.take();
            self.as_mut().cancel_wake();
        }
        if action.clear {
            self.as_mut().clear_frame();
        }
        if let Some((ticket, playback)) = action.prepare {
            let (spec, cancellation) = {
                let state = self.rust();
                (
                    state.player.spec().expect("picture input").clone(),
                    state.player.cancellation(),
                )
            };
            let bytes = match playback {
                Playback::Still => spec.still_bytes,
                Playback::At(_) => spec.frame_bytes,
            }
            .expect("picture player checked the size");
            let thread = self.qt_thread();
            let request = PictureBudget::shared().reserve_or_wait(bytes, move || {
                let _ = thread.queue(move |player| player.budget_ready(ticket));
            });
            let reservation = match request {
                Some(PictureBudgetRequest::Reserved(reservation)) => reservation,
                Some(PictureBudgetRequest::Waiting(wait)) => {
                    self.as_mut().rust_mut().wait = Some((ticket, wait));
                    self.event(PictureEvent::BudgetBlocked { ticket });
                    return;
                }
                None => {
                    self.event(PictureEvent::Failed { ticket });
                    return;
                }
            };
            let thread = self.qt_thread();
            let submitted = PictureQueue::shared()
                .submit(
                    cancellation,
                    move || {
                        let frame = spec.source.artwork(PictureContext {
                            playback,
                            ..spec.context
                        })?;
                        let mut painted = frame.paint(spec.pixels.0, spec.pixels.1)?;
                        for [r, g, b, a] in painted.pixels.rgba.as_chunks_mut::<4>().0 {
                            for channel in [r, g, b] {
                                *channel =
                                    ((u16::from(*channel) * u16::from(*a) + 127) / 255) as u8;
                            }
                        }
                        Some(Prepared {
                            pixels: painted.pixels.rgba,
                            width: spec.pixels.0,
                            height: spec.pixels.1,
                            duration_ms: frame.duration_ms,
                            loop_ms: frame.loop_ms,
                            frame_ms: frame.frame_ms,
                            letters_pending: frame.letters_pending,
                            reservation,
                        })
                    },
                    move |prepared| {
                        let _ =
                            thread.queue(move |player| player.prepared(ticket, prepared.flatten()));
                    },
                )
                .is_ok();
            self.event(if submitted {
                PictureEvent::Queued { ticket }
            } else {
                PictureEvent::Busy { ticket }
            });
            return;
        }
        if let Some(delay) = action.wake_ms {
            self.as_mut()
                .schedule_wake(i32::try_from(delay).unwrap_or(i32::MAX));
        }
    }

    fn budget_ready(mut self: Pin<&mut Self>, ticket: u64) {
        if self
            .rust()
            .wait
            .as_ref()
            .is_some_and(|(current, _)| *current == ticket)
        {
            self.as_mut().rust_mut().wait.take();
        }
        self.event(PictureEvent::BudgetAvailable { ticket });
    }

    fn prepared(mut self: Pin<&mut Self>, ticket: u64, prepared: Option<Prepared>) {
        let event = match &prepared {
            Some(frame) => PictureEvent::Prepared {
                ticket,
                duration_ms: frame.duration_ms,
                loop_ms: frame.loop_ms,
                frame_ms: frame.frame_ms,
                letters_pending: frame.letters_pending,
            },
            None => PictureEvent::Failed { ticket },
        };
        let action = {
            let mut state = self.as_mut().rust_mut();
            let now = now_ms(state.started);
            state.player.event(now, event)
        };
        if action.show.is_some() || action.prepare.is_some() || action.clear {
            self.as_mut().cancel_wake();
        }
        if let Some(frame) = prepared
            && action.show.is_some()
        {
            let pixels = QByteArray::from(frame.pixels.as_slice());
            self.as_mut()
                .frame_ready(&pixels, frame.width as i32, frame.height as i32);
            #[cfg(feature = "probe")]
            {
                *test_clock::SHOWN.lock().expect("shown frame") = action.show;
            }
            drop(frame.reservation);
        }
        self.apply(action);
    }
}
