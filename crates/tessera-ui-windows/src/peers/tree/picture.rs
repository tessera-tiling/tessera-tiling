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

    window: Option<WindowEvents>,
}

thread_local! {
    static WINDOW_PICTURES: std::cell::RefCell<Vec<(usize, usize, windows_reactor::ComponentCompletion<PictureMessage>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct WindowEvents {
    sender: Box<windows_reactor::ComponentCompletion<PictureMessage>>,
}

impl WindowEvents {
    fn new(
        hwnd: windows::Win32::Foundation::HWND,
        secondary: bool,
        context: &ComponentContext<Picture>,
    ) -> Option<Self> {
        if !crate::platform::window::observe_picture_window(hwnd, secondary) {
            return None;
        }
        let sender = Box::new(context.completion());
        let id = (&*sender as *const windows_reactor::ComponentCompletion<PictureMessage>) as usize;
        WINDOW_PICTURES
            .with_borrow_mut(|pictures| pictures.push((hwnd.0 as usize, id, (*sender).clone())));
        Some(Self { sender })
    }
}

impl Drop for WindowEvents {
    fn drop(&mut self) {
        let id =
            (&*self.sender as *const windows_reactor::ComponentCompletion<PictureMessage>) as usize;
        WINDOW_PICTURES
            .with_borrow_mut(|pictures| pictures.retain(|(_, current, _)| *current != id));
    }
}

#[derive(Clone, Copy)]
enum WindowSignal {
    Motion(bool),
    Visibility(bool),
    Occlusion(bool),
    Scale,
    #[cfg(debug_assertions)]
    TestWake,
}

pub(crate) fn picture_window_message(
    hwnd: windows::Win32::Foundation::HWND,
    message: u32,
    value: usize,
) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SIZE_MINIMIZED, WM_DPICHANGED, WM_SETTINGCHANGE, WM_SHOWWINDOW, WM_SIZE,
    };
    let signal = match message {
        WM_SETTINGCHANGE => WindowSignal::Motion(reduced_motion()),
        WM_SHOWWINDOW => WindowSignal::Visibility(value != 0),
        WM_SIZE => WindowSignal::Occlusion(value != SIZE_MINIMIZED as usize),
        WM_DPICHANGED => WindowSignal::Scale,
        #[cfg(debug_assertions)]
        crate::platform::PICTURE_TEST_WAKE => WindowSignal::TestWake,
        _ => return,
    };
    let senders: Vec<_> = WINDOW_PICTURES.with_borrow(|pictures| {
        pictures
            .iter()
            .filter(|(window, _, _)| *window == hwnd.0 as usize)
            .map(|(_, _, sender)| sender.clone())
            .collect()
    });
    for sender in senders {
        let message = match signal {
            WindowSignal::Motion(value) => PictureMessage::Motion(value),
            WindowSignal::Visibility(value) => PictureMessage::Visibility(value),
            WindowSignal::Occlusion(value) => PictureMessage::Occlusion(value),
            WindowSignal::Scale => PictureMessage::Scale,
            #[cfg(debug_assertions)]
            WindowSignal::TestWake => PictureMessage::Wake,
        };
        let _ = sender.complete(message);
    }
}

impl Picture {
    fn event(&mut self, event: PictureEvent, context: &ComponentContext<Self>) {
        #[cfg(debug_assertions)]
        let now = crate::platform::picture_test_time()
            .map(u128::from)
            .unwrap_or_else(|| self.clock.elapsed().as_millis());
        #[cfg(not(debug_assertions))]
        let now = self.clock.elapsed().as_millis();
        let action = self.player.event(now, event);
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
        if action.show.is_some()
            && let Some((slot, _, _, _, _)) = self.loading.take()
        {
            self.shown = slot;
            if let Some(frame) = &mut self.sources[slot] {
                frame.reservation = None;
            }
            self.sources[1 - slot] = None;
        }
        if let Some((ticket, playback)) = action.prepare {
            self.sources[1 - self.shown] = None;
            self.loading = None;
            self.prepare(ticket, playback, context);
        }
        #[cfg(debug_assertions)]
        let schedule_timer = crate::platform::picture_test_time().is_none();
        #[cfg(not(debug_assertions))]
        let schedule_timer = true;
        if schedule_timer && let Some(delay) = action.wake_ms {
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
        let Some(window) = WindowEvents::new(hwnd, secondary, context) else {
            return;
        };
        // SAFETY: the handle identifies a live window of this process.
        let visible =
            unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() };
        // SAFETY: this is a query of the same live window.
        let unminimized =
            !unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd).as_bool() };
        self.window = Some(window);
        #[cfg(debug_assertions)]
        let reduced = if crate::platform::picture_test_time().is_some() {
            input.reduced
        } else {
            reduced_motion()
        };
        #[cfg(not(debug_assertions))]
        let reduced = reduced_motion();
        self.motion(reduced, context);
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

    fn motion(&mut self, reduced: bool, context: &ComponentContext<Self>) {
        if let Some(mut spec) = self.player.spec().cloned() {
            spec.reduced_motion = reduced;
            self.event(PictureEvent::Input(Box::new(spec)), context);
        }
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = PictureMessage;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let mut picture = Self {
            player: PicturePlayer::default(),
            clock: Instant::now(),
            sources: [None, None],
            shown: 0,
            loading: None,
            timer: None,
            budget_wait: None,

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
            PictureMessage::Motion(reduced) => self.motion(reduced, context),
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
                self.motion(reduced_motion(), context);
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
        // An image with no source has no size: this holds the place until the first frame opens,
        // and scales as the image does.
        let (width, height) = input.context.size;
        let place = windows_reactor::Viewbox::new()
            .stretch(Stretch::Uniform)
            .max_width(width)
            .content(windows_reactor::Canvas::new().width(width).height(height));
        let picture =
            Grid::new()
                .automation_raw(input.node.decorative)
                .children((place, image(0), image(1)));
        if input.name.is_empty() {
            picture.into()
        } else {
            picture.automation_name(&input.name).into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use windows_reactor::test::{
        ComponentHost, ComponentServices, ComponentTimerRegistration, RecordingAdapter,
    };
    use windows_reactor::{Key, component};

    #[derive(Default)]
    struct Services {
        timers: AtomicUsize,
    }

    struct Timer;
    impl ComponentTimerRegistration for Timer {
        fn cancel(&self) {}
    }

    impl ComponentServices for Services {
        fn spawn_background(&self, work: Box<dyn FnOnce() + Send>) {
            work();
        }

        fn set_timeout(
            &self,
            _: Duration,
            _: Box<dyn FnOnce() + Send>,
        ) -> Arc<dyn ComponentTimerRegistration> {
            self.timers.fetch_add(1, Ordering::SeqCst);
            Arc::new(Timer)
        }
    }

    fn input(reduced: bool) -> PictureInput {
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::Rect;
        let node = tessera_ui::preferences::pages::previews::sample_preview(
            &NodeId::root(Surface::Preferences),
            "animated",
            tessera_core::layout::LayoutId::Tall,
            &DrawnValues::DEFAULT,
            None,
            5,
            Some(tessera_core::layout::LayoutOptions::default()),
        );
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 32,
                height: 20,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        PictureInput {
            node,
            resolved: Rc::new(resolved),
            context: PictureContext {
                dark: false,
                high_contrast: false,
                size: (32.0, 20.0),
                playback: Playback::Still,
            },
            name: String::new(),
            reduced,
        }
    }

    fn finish_worker() {
        let (send, receive) = std::sync::mpsc::channel();
        assert!(
            PictureQueue::shared()
                .submit(
                    PictureCancellation::default(),
                    || (),
                    move |_| {
                        let _ = send.send(());
                    }
                )
                .is_ok(),
            "queue marker"
        );
        receive
            .recv_timeout(Duration::from_secs(20))
            .expect("worker marker");
    }

    fn check_playback(reduced: bool) {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input(reduced))],
        );
        let before_ready = services.timers.load(Ordering::SeqCst);
        finish_worker();
        host.drain(64);
        assert_eq!(
            services.timers.load(Ordering::SeqCst),
            before_ready,
            "preparation does not start playback"
        );
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        let after_open = services.timers.load(Ordering::SeqCst);
        assert_eq!(
            after_open - before_ready,
            usize::from(!reduced),
            "opening the first frame starts playback only with motion enabled"
        );
        let _ = sender.send(PictureMessage::Opened(2));
        host.drain(64);
        assert_eq!(
            services.timers.load(Ordering::SeqCst),
            after_open,
            "a stale ticket does not start playback"
        );
    }

    #[test]
    fn playback_waits_for_slow_preparation() {
        check_playback(false);
    }

    #[test]
    fn reduced_motion_keeps_the_still_without_a_timer() {
        check_playback(true);
    }
}
