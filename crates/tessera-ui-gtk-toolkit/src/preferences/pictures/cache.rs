// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK execution of the neutral picture player's actions.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gtk4::{cairo, glib, prelude::*};
use tessera_ui::preview::artwork::{
    PaintedFrame, PictureAction, PictureBudget, PictureBudgetRequest, PictureBudgetWait,
    PictureEvent, PicturePlayer, PictureQueue, PictureReservation, PictureSpec,
};

#[cfg(test)]
thread_local! {
    pub(super) static TEST_GATE: RefCell<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>> = const { RefCell::new(None) };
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

struct Prepared {
    ticket: u64,
    frame: Option<(Pixels, PictureReservation, u32, u32, u32, bool)>,
}

pub(super) struct Driver {
    player: PicturePlayer,
    started: Instant,
    test_now: Option<u128>,
    timer: Option<glib::SourceId>,
    receiver: Option<(u64, mpsc::Receiver<Prepared>)>,
    wait: Option<(u64, PictureBudgetWait)>,
    budget_tx: mpsc::Sender<u64>,
    budget_rx: mpsc::Receiver<u64>,
    surface: Option<cairo::ImageSurface>,
}

impl Default for Driver {
    fn default() -> Self {
        let (budget_tx, budget_rx) = mpsc::channel();
        Self {
            player: PicturePlayer::default(),
            started: Instant::now(),
            test_now: None,
            timer: None,
            receiver: None,
            wait: None,
            budget_tx,
            budget_rx,
            surface: None,
        }
    }
}

impl Driver {
    fn now(&self) -> u128 {
        if let Some(now) = self.test_now {
            return now;
        }
        self.started.elapsed().as_millis()
    }

    pub fn surface(&self) -> Option<&cairo::ImageSurface> {
        self.surface.as_ref()
    }

    #[cfg(test)]
    pub fn has_armed_timer(&self) -> bool {
        self.timer.is_some()
    }
}

pub(super) fn event(driver: &Rc<RefCell<Driver>>, area: &gtk4::DrawingArea, event: PictureEvent) {
    let action = {
        let mut driver = driver.borrow_mut();
        let now = driver.now();
        driver.player.event(now, event)
    };
    apply(driver, area, action);
}

pub(super) fn set_test_time(driver: &Rc<RefCell<Driver>>, area: &gtk4::DrawingArea, now: u64) {
    driver.borrow_mut().test_now = Some(u128::from(now));
    event(driver, area, PictureEvent::Wake);
}

pub(super) fn input(driver: &Rc<RefCell<Driver>>, area: &gtk4::DrawingArea, spec: PictureSpec) {
    loop {
        let ticket = driver.borrow().budget_rx.try_recv().ok();
        let Some(ticket) = ticket else {
            break;
        };
        if driver
            .borrow()
            .wait
            .as_ref()
            .is_some_and(|(waiting, _)| *waiting == ticket)
        {
            driver.borrow_mut().wait.take();
        }
        event(driver, area, PictureEvent::BudgetAvailable { ticket });
    }
    event(driver, area, PictureEvent::Input(Box::new(spec)));
}

fn apply(driver: &Rc<RefCell<Driver>>, area: &gtk4::DrawingArea, action: PictureAction) {
    if action.discard_non_visible {
        driver.borrow_mut().receiver.take();
    }
    if action.drop {
        let mut state = driver.borrow_mut();
        if let Some(timer) = state.timer.take() {
            timer.remove();
        }
        state.receiver.take();
        state.wait.take();
    }
    if action.clear {
        driver.borrow_mut().surface.take();
        area.queue_draw();
    }
    if let Some((ticket, playback)) = action.prepare {
        let (spec, cancellation, budget_tx) = {
            let state = driver.borrow();
            (
                state.player.spec().expect("picture input").clone(),
                state.player.cancellation(),
                state.budget_tx.clone(),
            )
        };
        let bytes = match playback {
            tessera_ui::preview::artwork::Playback::Still => spec.still_bytes,
            tessera_ui::preview::artwork::Playback::At(_) => spec.frame_bytes,
        }
        .expect("picture player checked its size");
        let weak_area: glib::SendWeakRef<gtk4::DrawingArea> = area.downgrade().into();
        let request = PictureBudget::shared().reserve_or_wait(bytes, move || {
            let _ = budget_tx.send(ticket);
            glib::idle_add_once(move || {
                if let Some(area) = weak_area.upgrade() {
                    area.queue_draw();
                }
            });
        });
        let reservation = match request {
            Some(PictureBudgetRequest::Reserved(reservation)) => reservation,
            Some(PictureBudgetRequest::Waiting(wait)) => {
                driver.borrow_mut().wait = Some((ticket, wait));
                event(driver, area, PictureEvent::BudgetBlocked { ticket });
                return;
            }
            None => {
                event(driver, area, PictureEvent::Failed { ticket });
                return;
            }
        };
        let (send, receive) = mpsc::channel();
        driver.borrow_mut().receiver = Some((ticket, receive));
        let worker_cancel = cancellation.clone();
        #[cfg(test)]
        let gate = TEST_GATE.with_borrow_mut(Option::take);
        let submitted = PictureQueue::shared()
            .submit(
                cancellation,
                move || {
                    let frame = (|| {
                        let frame =
                            spec.source
                                .artwork(tessera_ui::preview::artwork::PictureContext {
                                    playback,
                                    ..spec.context
                                })?;
                        if worker_cancel.is_cancelled() {
                            return None;
                        }
                        let pixels =
                            Pixels::from_frame(&frame.paint(spec.pixels.0, spec.pixels.1)?);
                        Some((
                            pixels,
                            reservation,
                            frame.duration_ms,
                            frame.loop_ms,
                            frame.frame_ms,
                            frame.letters_pending,
                        ))
                    })();
                    #[cfg(test)]
                    if let Some((started, release)) = gate {
                        let _ = started.send(());
                        let _ = release.recv();
                    }
                    Prepared { ticket, frame }
                },
                move |result| {
                    let _ = send.send(result.unwrap_or(Prepared {
                        ticket,
                        frame: None,
                    }));
                },
            )
            .is_ok();
        if !submitted {
            driver.borrow_mut().receiver.take();
        }
        event(
            driver,
            area,
            if submitted {
                PictureEvent::Queued { ticket }
            } else {
                PictureEvent::Busy { ticket }
            },
        );
    }
    if let Some(delay) = action.wake_ms {
        if let Some(timer) = driver.borrow_mut().timer.take() {
            timer.remove();
        }
        let weak = Rc::downgrade(driver);
        let weak_area = area.downgrade();
        let timer = glib::timeout_add_local_once(Duration::from_millis(delay), move || {
            let (Some(driver), Some(area)) = (weak.upgrade(), weak_area.upgrade()) else {
                return;
            };
            let prepared = {
                let mut state = driver.borrow_mut();
                state.timer.take();
                state
                    .receiver
                    .as_ref()
                    .and_then(|(ticket, receiver)| match receiver.try_recv() {
                        Ok(prepared) => Some(prepared),
                        Err(mpsc::TryRecvError::Disconnected) => Some(Prepared {
                            ticket: *ticket,
                            frame: None,
                        }),
                        Err(mpsc::TryRecvError::Empty) => None,
                    })
            };
            if let Some(prepared) = prepared {
                driver.borrow_mut().receiver.take();
                let rendered = prepared.frame.and_then(
                    |(pixels, reservation, duration_ms, loop_ms, frame_ms, letters_pending)| {
                        Some((
                            pixels.surface()?,
                            reservation,
                            duration_ms,
                            loop_ms,
                            frame_ms,
                            letters_pending,
                        ))
                    },
                );
                let next = match &rendered {
                    Some((_, _, duration_ms, loop_ms, frame_ms, letters_pending)) => {
                        PictureEvent::Prepared {
                            ticket: prepared.ticket,
                            duration_ms: *duration_ms,
                            loop_ms: *loop_ms,
                            frame_ms: *frame_ms,
                            letters_pending: *letters_pending,
                        }
                    }
                    None => PictureEvent::Failed {
                        ticket: prepared.ticket,
                    },
                };
                let action = {
                    let mut state = driver.borrow_mut();
                    let now = state.now();
                    state.player.event(now, next)
                };
                if let Some((surface, reservation, _, _, _, _)) = rendered
                    && action.show.is_some()
                {
                    drop(reservation);
                    driver.borrow_mut().surface = Some(surface);
                    area.queue_draw();
                }
                apply(&driver, &area, action);
            } else {
                event(&driver, &area, PictureEvent::Wake);
            }
        });
        driver.borrow_mut().timer = Some(timer);
    }
}
