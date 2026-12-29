// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use std::time::{Duration, Instant};
use tessera_ui::preview::artwork::{
    PictureAction, PictureBudget, PictureBudgetRequest, PictureBudgetWait, PictureCancellation,
    PictureContext, PictureEvent, PicturePlayer, PictureQueue, PictureReservation, PictureSource,
    PictureSpec, Playback, picture_preparation_bytes,
};
use tessera_ui::toolkit::factory::ResolvedNode;
use windows_reactor::{Component, ComponentContext, ComponentTimer};

pub(super) fn reduced_motion() -> bool {
    windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.AnimationsEnabled())
        .map_or(true, |enabled| !enabled)
}

#[derive(Clone)]
pub(super) struct PictureInput {
    pub node: TreeNode,
    pub resolved: Rc<ResolvedNode>,
    pub context: PictureContext,
    pub name: String,
    pub reduced: bool,
}

impl PartialEq for PictureInput {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
            && self.resolved.drawn == other.resolved.drawn
            && self.resolved.compact == other.resolved.compact
            && self.context == other.context
            && self.name == other.name
            && self.reduced == other.reduced
    }
}

pub(super) struct Prepared {
    image: EncodedImage,
    reservation: PictureReservation,
    duration_ms: u32,
    loop_ms: u32,
    frame_ms: u32,
}

struct Slot {
    image: EncodedImage,
    reservation: Option<PictureReservation>,
}

pub(super) enum PictureMessage {
    Ready(u64, PictureCancellation, Option<Prepared>),
    Failed(u64),
    Opened(u64),
    BudgetAvailable(u64),
    Motion(bool),
    Visibility(bool),
    Occlusion(bool),
    Scale,
    Wake,
}

pub(super) struct Picture {
    player: PicturePlayer,
    clock: Instant,
    sources: [Option<Slot>; 2],
    shown: usize,
    loading: Option<(usize, u64, u32, u32, u32)>,
    timer: Option<ComponentTimer>,
    budget_wait: Option<(u64, PictureBudgetWait)>,
    motion: Option<(windows::UI::ViewManagement::UISettings, i64)>,
    window: Option<WindowEvents>,
}

struct WindowEvents {
    hwnd: windows::Win32::Foundation::HWND,
    sender: Box<windows_reactor::ComponentCompletion<PictureMessage>>,
}

impl WindowEvents {
    fn new(
        hwnd: windows::Win32::Foundation::HWND,
        context: &ComponentContext<Picture>,
    ) -> Option<Self> {
        use windows::Win32::UI::Shell::SetWindowSubclass;
        let sender = Box::new(context.completion());
        let id = (&*sender as *const windows_reactor::ComponentCompletion<PictureMessage>) as usize;
        // SAFETY: the box remains at this address until the subclass is removed.
        unsafe {
            SetWindowSubclass(hwnd, Some(picture_window_proc), id, id)
                .ok()
                .ok()?;
        }
        Some(Self { hwnd, sender })
    }
}

impl Drop for WindowEvents {
    fn drop(&mut self) {
        let id =
            (&*self.sender as *const windows_reactor::ComponentCompletion<PictureMessage>) as usize;
        // SAFETY: the subclass belongs to this window and is removed before its sender is freed.
        unsafe {
            let _ = windows::Win32::UI::Shell::RemoveWindowSubclass(
                self.hwnd,
                Some(picture_window_proc),
                id,
            );
        }
    }
}

unsafe extern "system" fn picture_window_proc(
    hwnd: windows::Win32::Foundation::HWND,
    message: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    id: usize,
    data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        SIZE_MINIMIZED, WM_DPICHANGED, WM_NCDESTROY, WM_SHOWWINDOW, WM_SIZE,
    };
    // SAFETY: the subclass is registered with the stable address of this sender.
    let sender = unsafe { &*(data as *const windows_reactor::ComponentCompletion<PictureMessage>) };
    match message {
        WM_SHOWWINDOW => {
            let _ = sender
                .clone()
                .complete(PictureMessage::Visibility(wparam.0 != 0));
        }
        WM_SIZE => {
            let _ = sender.clone().complete(PictureMessage::Occlusion(
                wparam.0 != SIZE_MINIMIZED as usize,
            ));
        }
        WM_DPICHANGED => {
            let _ = sender.clone().complete(PictureMessage::Scale);
        }
        WM_NCDESTROY => {
            // SAFETY: the window is being destroyed and this subclass is still installed.
            unsafe {
                let _ = windows::Win32::UI::Shell::RemoveWindowSubclass(
                    hwnd,
                    Some(picture_window_proc),
                    id,
                );
            }
        }
        _ => {}
    }
    // SAFETY: forward the original message to the next subclass.
    unsafe { windows::Win32::UI::Shell::DefSubclassProc(hwnd, message, wparam, lparam) }
}

impl Picture {
    fn event(&mut self, event: PictureEvent, context: &ComponentContext<Self>) {
        let action = self.player.event(self.clock.elapsed().as_millis(), event);
        self.apply(action, context);
    }

    fn apply(&mut self, action: PictureAction, context: &ComponentContext<Self>) {
        if action.drop {
            self.timer = None;
            self.budget_wait = None;
            self.loading = None;
        }
        if action.discard_non_visible {
            self.sources[1 - self.shown] = None;
            self.loading = None;
        }
        if action.clear {
            self.timer = None;
            self.sources = [None, None];
            self.loading = None;
        }
        if action.show.is_some() {
            if let Some((slot, _, _, _, _)) = self.loading.take() {
                self.shown = slot;
                if let Some(frame) = &mut self.sources[slot] {
                    frame.reservation = None;
                }
                self.sources[1 - slot] = None;
            }
        }
        if let Some((ticket, playback)) = action.prepare {
            self.sources[1 - self.shown] = None;
            self.loading = None;
            self.prepare(ticket, playback, context);
        }
        if let Some(delay) = action.wake_ms {
            self.timer =
                Some(context.set_timeout(Duration::from_millis(delay), PictureMessage::Wake));
        }
    }

    fn prepare(&mut self, ticket: u64, playback: Playback, context: &ComponentContext<Self>) {
        let spec = self
            .player
            .spec()
            .expect("preparation requires a picture")
            .clone();
        let bytes = match playback {
            Playback::Still => spec.still_bytes,
            Playback::At(_) => spec.frame_bytes,
        };
        let Some(bytes) = bytes else {
            self.event(PictureEvent::Failed { ticket }, context);
            return;
        };
        let cancel = self.player.cancellation();
        let wake = context.completion();
        let reservation = match PictureBudget::shared().reserve_or_wait(bytes, move || {
            let _ = wake.complete(PictureMessage::BudgetAvailable(ticket));
        }) {
            Some(PictureBudgetRequest::Reserved(reservation)) => reservation,
            Some(PictureBudgetRequest::Waiting(wait)) => {
                self.budget_wait = Some((ticket, wait));
                self.event(PictureEvent::BudgetBlocked { ticket }, context);
                return;
            }
            None => {
                self.event(PictureEvent::Failed { ticket }, context);
                return;
            }
        };
        let work_cancel = cancel.clone();
        let completed_cancel = cancel.clone();
        let completion = context.completion();
        let submitted = PictureQueue::shared().submit(
            cancel,
            move || {
                let mut reservation = reservation;
                let frame = spec.source.artwork(PictureContext {
                    playback,
                    ..spec.context
                })?;
                if work_cancel.is_cancelled() {
                    return None;
                }
                let bytes =
                    crate::preferences::svg::artwork_png(&frame, spec.pixels.0, spec.pixels.1)?;
                let retained = (spec.pixels.0 as usize)
                    .checked_mul(spec.pixels.1 as usize)?
                    .checked_mul(4)?
                    .checked_add(bytes.len())?;
                if !reservation.shrink_to(retained) {
                    return None;
                }
                Some(Prepared {
                    image: EncodedImage::new(bytes),
                    reservation,
                    duration_ms: frame.duration_ms,
                    loop_ms: frame.loop_ms,
                    frame_ms: frame.frame_ms,
                })
            },
            move |prepared| {
                let _ = completion.complete(PictureMessage::Ready(
                    ticket,
                    completed_cancel,
                    prepared.flatten(),
                ));
            },
        );
        self.event(
            if submitted.is_ok() {
                PictureEvent::Queued { ticket }
            } else {
                PictureEvent::Busy { ticket }
            },
            context,
        );
    }

    fn observe_window(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        if self.window.is_some() {
            return;
        }
        let secondary = input.node.id.surface() == tessera_ui::toolkit::id::Surface::Secondary;
        let Some(hwnd) = crate::platform::window::surface_window(secondary) else {
            return;
        };
        let Some(window) = WindowEvents::new(hwnd, context) else {
            return;
        };
        // SAFETY: the handle identifies a live window of this process.
        let visible =
            unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() };
        // SAFETY: this is a query of the same live window.
        let unminimized =
            !unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd).as_bool() };
        self.window = Some(window);
        self.event(
            PictureEvent::Occlusion {
                visible: unminimized,
            },
            context,
        );
        self.event(
            PictureEvent::Visibility {
                visible,
                attached: true,
            },
            context,
        );
    }

    fn input(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        let secondary = input.node.id.surface() == tessera_ui::toolkit::id::Surface::Secondary;
        let dpi = crate::platform::window::surface_window(secondary)
            .map(|window| {
                // SAFETY: this is a live window from this process.
                unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) }
            })
            .unwrap_or_else(|| {
                // SAFETY: this only queries the system DPI.
                unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }
            })
            .max(96);
        let pixels = (
            (input.context.size.0 * f64::from(dpi) / 96.0).round() as u32,
            (input.context.size.1 * f64::from(dpi) / 96.0).round() as u32,
        );
        let bytes = picture_preparation_bytes(pixels.0, pixels.1, true);
        self.event(
            PictureEvent::Input(Box::new(PictureSpec {
                source: PictureSource::of(&input.resolved),
                context: input.context,
                pixels,
                reduced_motion: input.reduced,
                still_bytes: bytes,
                frame_bytes: bytes,
            })),
            context,
        );
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        if let Some((settings, token)) = self.motion.take() {
            let _ = settings.RemoveAnimationsEnabledChanged(token);
        }
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = PictureMessage;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        use windows::Foundation::TypedEventHandler;
        use windows::UI::ViewManagement::{
            UISettings, UISettingsAnimationsEnabledChangedEventArgs,
        };
        let completion = context.completion();
        let motion = UISettings::new().ok().and_then(|settings| {
            let handler = TypedEventHandler::<
                UISettings,
                UISettingsAnimationsEnabledChangedEventArgs,
            >::new(move |sender, _| {
                let reduced = sender
                    .as_ref()
                    .and_then(|settings| settings.AnimationsEnabled().ok())
                    .map_or(true, |enabled| !enabled);
                let _ = completion.clone().complete(PictureMessage::Motion(reduced));
                Ok(())
            });
            let token = settings.AnimationsEnabledChanged(&handler).ok()?;
            Some((settings, token))
        });
        let mut picture = Self {
            player: PicturePlayer::default(),
            clock: Instant::now(),
            sources: [None, None],
            shown: 0,
            loading: None,
            timer: None,
            budget_wait: None,
            motion,
            window: None,
        };
        picture.event(
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
            context,
        );
        picture.input(input, context);
        picture.observe_window(input, context);
        picture
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<Self>) {
        self.input(input, context);
    }

    fn update(&mut self, message: PictureMessage, context: &ComponentContext<Self>) {
        match message {
            PictureMessage::Ready(ticket, cancel, prepared) => {
                self.observe_window(context.input(), context);
                if !cancel.shares_with(&self.player.cancellation()) {
                    return;
                }
                let Some(prepared) = prepared else {
                    self.event(PictureEvent::Failed { ticket }, context);
                    return;
                };
                let slot = 1 - self.shown;
                self.sources[slot] = Some(Slot {
                    image: prepared.image,
                    reservation: Some(prepared.reservation),
                });
                self.loading = Some((
                    slot,
                    ticket,
                    prepared.duration_ms,
                    prepared.loop_ms,
                    prepared.frame_ms,
                ));
            }
            PictureMessage::Opened(ticket) => {
                let Some((_, current, duration_ms, loop_ms, frame_ms)) = self.loading else {
                    return;
                };
                if ticket != current {
                    return;
                }
                self.timer = None;
                self.event(
                    PictureEvent::Prepared {
                        ticket,
                        duration_ms,
                        loop_ms,
                        frame_ms,
                    },
                    context,
                );
            }
            PictureMessage::Failed(ticket) => {
                self.event(PictureEvent::Failed { ticket }, context);
            }
            PictureMessage::BudgetAvailable(ticket) => {
                if self
                    .budget_wait
                    .as_ref()
                    .is_some_and(|(current, _)| *current == ticket)
                {
                    self.budget_wait = None;
                }
                self.event(PictureEvent::BudgetAvailable { ticket }, context);
            }
            PictureMessage::Motion(reduced) => {
                self.event(PictureEvent::MotionChanged(reduced), context)
            }
            PictureMessage::Visibility(visible) => {
                self.event(
                    PictureEvent::Visibility {
                        visible,
                        attached: true,
                    },
                    context,
                );
            }
            PictureMessage::Occlusion(visible) => {
                self.event(PictureEvent::Occlusion { visible }, context);
            }
            PictureMessage::Scale => {
                self.input(context.input(), context);
                self.event(PictureEvent::MotionChanged(reduced_motion()), context);
            }
            PictureMessage::Wake => {
                self.timer = None;
                self.observe_window(context.input(), context);
                self.event(PictureEvent::Wake, context);
            }
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let image = |slot: usize| {
            let image = Image::new()
                .max_width(input.context.size.0)
                .automation_raw(input.node.decorative)
                .stretch(Stretch::Uniform)
                .opacity(if self.shown == slot { 1.0 } else { 0.0 });
            let Some(source) = &self.sources[slot] else {
                return image;
            };
            let image = image.source_data(source.image.clone());
            if let Some((loading, ticket, _, _, _)) = self.loading
                && loading == slot
            {
                image
                    .on_opened(context.callback(move |_| PictureMessage::Opened(ticket)))
                    .on_failed(context.callback(move |_| PictureMessage::Failed(ticket)))
            } else {
                image
            }
        };
        let picture = Grid::new()
            .automation_raw(input.node.decorative)
            .children((image(0), image(1)));
        if input.name.is_empty() {
            picture.into()
        } else {
            picture.automation_name(&input.name).into()
        }
    }
}
