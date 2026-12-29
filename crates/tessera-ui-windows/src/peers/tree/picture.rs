// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::time::{Duration, Instant};
use tessera_ui::preview::artwork::{
    Frame, PREPARED_BYTES_LIMIT, PictureCancellation, PictureContext, PictureQueue, Playback,
};
use tessera_ui::toolkit::factory::ResolvedNode;
use windows_reactor::{Component, ComponentContext, ComponentTimer};
#[cfg(test)]
thread_local! {
    static TEST_GATE: std::cell::RefCell<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>> = const { std::cell::RefCell::new(None) };
}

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
    pub initial: Frame,
    pub duration_ms: u32,
    pub frame_ms: u32,
    pub reduced_motion: fn() -> bool,
}

impl PartialEq for PictureInput {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
            && self.resolved.drawn == other.resolved.drawn
            && self.resolved.compact == other.resolved.compact
            && self.context == other.context
            && self.name == other.name
    }
}

#[derive(Clone, Copy)]
pub(super) enum Render {
    Initial,
    Frame(u32),
    Final,
}

#[derive(Clone)]
pub(super) enum PictureMessage {
    Ready(u64, Render, Option<EncodedImage>),
    Opened(u64),
    Failed(u64),
    Retry(u64, Render),
    Tick(u64),
}

pub(super) struct Picture {
    generation: u64,
    cancel: PictureCancellation,
    sources: [Option<EncodedImage>; 2],
    shown: usize,
    loading: Option<(usize, Render)>,
    started: Option<Instant>,
    finished: bool,
    timer: Option<ComponentTimer>,
    window: Option<windows::Win32::Foundation::HWND>,
}

impl Picture {
    fn restart(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        self.cancel.cancel();
        self.cancel = PictureCancellation::default();
        self.timer = None;
        self.generation = self.generation.wrapping_add(1);
        self.loading = None;
        self.sources[1 - self.shown] = None;
        self.started = None;
        self.finished = false;
        self.window = None;
        self.prepare(Render::Initial, input, context);
    }

    fn prepare(&mut self, render: Render, input: &PictureInput, context: &ComponentContext<Self>) {
        let sample = input.context;
        let source = tessera_ui::preview::artwork::PictureSource::of(&input.resolved);
        let initial = matches!(render, Render::Initial).then(|| input.initial.clone());
        let cancel = self.cancel.clone();
        let generation = self.generation;
        let completion = context.completion();
        #[cfg(test)]
        let gate = TEST_GATE.with_borrow_mut(Option::take);
        let submitted = PictureQueue::shared()
            .submit(
                cancel,
                move || {
                    // The limit covers one raster being prepared, not the native decoded images.
                    let bytes = ((sample.size.0 * 2.0).round() as usize)
                        .checked_mul((sample.size.1 * 2.0).round() as usize)
                        .and_then(|size| size.checked_mul(4));
                    let image = bytes
                        .filter(|&size| size <= PREPARED_BYTES_LIMIT)
                        .and_then(|_| {
                            let frame = match render {
                                Render::Initial => initial,
                                Render::Frame(elapsed) => source.artwork(PictureContext {
                                    playback: Playback::At(elapsed),
                                    ..sample
                                }),
                                Render::Final => source.artwork(PictureContext {
                                    playback: Playback::Still,
                                    ..sample
                                }),
                            }?;
                            crate::preferences::svg::artwork_png(
                                &frame,
                                sample.size.0,
                                sample.size.1,
                            )
                            .map(EncodedImage::new)
                        });
                    image
                },
                move |image| {
                    #[cfg(test)]
                    let completed = gate.map(|(started, release)| {
                        let _ = started.send(());
                        let _ = release.recv();
                        started
                    });
                    let _ = completion.complete(PictureMessage::Ready(
                        generation,
                        render,
                        image.flatten(),
                    ));
                    #[cfg(test)]
                    if let Some(completed) = completed {
                        let _ = completed.send(());
                    }
                },
            )
            .is_ok();
        if !submitted {
            self.timer = Some(context.set_timeout(
                Duration::from_millis(20),
                PictureMessage::Retry(generation, render),
            ));
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = PictureMessage;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let mut picture = Self {
            generation: 0,
            cancel: PictureCancellation::default(),
            sources: [None, None],
            shown: 0,
            loading: None,
            started: None,
            finished: false,
            timer: None,
            window: None,
        };
        picture.restart(input, context);
        picture
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<Self>) {
        self.restart(input, context);
    }

    fn update(&mut self, message: PictureMessage, context: &ComponentContext<Self>) {
        let input = context.input();
        match message {
            PictureMessage::Ready(generation, render, Some(image))
                if generation == self.generation && !self.cancel.is_cancelled() =>
            {
                if matches!(render, Render::Frame(_)) && (input.reduced_motion)() {
                    self.prepare(Render::Final, input, context);
                    return;
                }
                let slot = if self.sources[self.shown].is_none() {
                    self.shown
                } else {
                    1 - self.shown
                };
                self.sources[slot] = Some(image);
                self.loading = Some((slot, render));
            }
            PictureMessage::Ready(generation, _, None) | PictureMessage::Failed(generation)
                if generation == self.generation && !self.cancel.is_cancelled() =>
            {
                self.loading = None;
                self.sources[1 - self.shown] = None;
                self.finished = true;
            }
            PictureMessage::Opened(generation) if generation == self.generation => {
                let Some((slot, render)) = self.loading.take() else {
                    return;
                };
                self.shown = slot;
                self.sources[1 - slot] = None;
                match render {
                    Render::Initial if input.duration_ms > 0 && !(input.reduced_motion)() => {
                        self.started = Some(Instant::now());
                        self.prepare(Render::Frame(0), input, context);
                    }
                    Render::Frame(elapsed) => {
                        let deadline = Duration::from_millis(u64::from(
                            elapsed.saturating_add(input.frame_ms.max(1)),
                        ));
                        let delay = deadline.saturating_sub(self.started.unwrap().elapsed());
                        self.timer =
                            Some(context.set_timeout(delay, PictureMessage::Tick(generation)));
                    }
                    _ => self.finished = true,
                }
            }
            PictureMessage::Retry(generation, render) if generation == self.generation => {
                self.prepare(render, input, context);
            }
            PictureMessage::Tick(generation) if generation == self.generation && !self.finished => {
                if self.window.is_none() {
                    let secondary =
                        input.node.id.surface() == tessera_ui::toolkit::id::Surface::Secondary;
                    self.window =
                        crate::platform::window::surface_window(secondary).filter(|&hwnd| {
                            // SAFETY: this only queries the process window returned by surface_window.
                            unsafe {
                                windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd)
                                    .as_bool()
                            }
                        });
                }
                let hidden = self.window.is_some_and(|hwnd| {
                    // SAFETY: this only queries the previously observed process window.
                    !unsafe {
                        windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool()
                    }
                });
                let elapsed = self.started.unwrap().elapsed().as_millis();
                let render = if hidden
                    || (input.reduced_motion)()
                    || elapsed >= u128::from(input.duration_ms)
                {
                    Render::Final
                } else {
                    Render::Frame(elapsed as u32)
                };
                self.prepare(render, input, context);
            }
            _ => {}
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let image = |slot: usize| {
            let image = Image::new()
                .max_width(input.context.size.0)
                .stretch(Stretch::Uniform)
                .opacity(if self.shown == slot { 1.0 } else { 0.0 });
            let Some(source) = &self.sources[slot] else {
                return image;
            };
            let image = image.source_data(source.clone());
            if self.loading.is_some_and(|(loading, _)| loading == slot) {
                image
                    .on_opened(context.message(PictureMessage::Opened(self.generation)))
                    .on_failed(context.message(PictureMessage::Failed(self.generation)))
            } else {
                image
            }
        };
        let picture = Grid::new().children((image(0), image(1)));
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
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };
    use windows_reactor::test::{
        ComponentHost, ComponentServices, ComponentTimerRegistration, RecordingAdapter,
    };
    use windows_reactor::{Key, component};

    #[derive(Default)]
    struct Services {
        work: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
        timers: AtomicUsize,
        delays: Mutex<Vec<Duration>>,
        cancellations: Arc<AtomicUsize>,
    }
    struct Timer(Arc<AtomicUsize>);
    impl ComponentTimerRegistration for Timer {
        fn cancel(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    impl ComponentServices for Services {
        fn spawn_background(&self, work: Box<dyn FnOnce() + Send>) {
            self.work.lock().unwrap().push(work);
        }
        fn set_timeout(
            &self,
            delay: Duration,
            _: Box<dyn FnOnce() + Send>,
        ) -> Arc<dyn ComponentTimerRegistration> {
            self.timers.fetch_add(1, Ordering::SeqCst);
            self.delays.lock().unwrap().push(delay);
            Arc::new(Timer(self.cancellations.clone()))
        }
    }

    #[test]
    fn playback_waits_for_slow_preparation() {
        check_playback(false);
    }

    #[test]
    fn reduced_motion_keeps_the_still_without_a_timer() {
        check_playback(true);
    }

    fn input(duration_ms: u32) -> PictureInput {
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
        let initial = resolved
            .picture_artwork(PictureContext {
                dark: false,
                high_contrast: false,
                size: (32.0, 20.0),
                playback: Playback::Still,
            })
            .unwrap();
        PictureInput {
            node,
            resolved: Rc::new(resolved),
            context: PictureContext {
                dark: false,
                high_contrast: false,
                size: (32.0, 20.0),
                playback: Playback::At(0),
            },
            name: String::new(),
            initial,
            duration_ms,
            frame_ms: 40,
            reduced_motion: || false,
        }
    }

    fn check_playback(reduced: bool) {
        let mut sample = input(4900);
        sample.reduced_motion = if reduced { || true } else { || false };
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", sample)],
        );
        finish_worker();
        host.drain(64);
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        let still = host.test_adapter_mut().clone();
        assert_eq!(
            services.timers.load(Ordering::SeqCst),
            0,
            "the still starts no timer"
        );
        if reduced {
            finish_worker();
            host.drain(64);
            assert_eq!(
                services.timers.load(Ordering::SeqCst),
                0,
                "reduced motion starts no timer"
            );
            assert_eq!(
                *host.test_adapter_mut(),
                still,
                "reduced motion keeps the still"
            );
        } else {
            finish_worker();
            host.drain(64);
            let _ = sender.send(PictureMessage::Opened(1));
            host.drain(64);
            assert!(
                services.timers.load(Ordering::SeqCst) > 0,
                "opened animation starts its timer"
            );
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
                .is_ok()
        );
        receive.recv_timeout(Duration::from_secs(20)).unwrap();
    }

    #[test]
    fn unopened_picture_does_not_block_another_still() {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [
                component::<Picture>("unopened", input(4900)),
                component::<Picture>("visible", input(0)),
            ],
        );
        finish_worker();
        assert_eq!(host.drain(64).dispatched, 2, "both stills become available");
        assert!(
            services.work.lock().unwrap().is_empty(),
            "shared pool is not occupied"
        );
        assert_eq!(services.timers.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn still_is_prepared_off_thread_when_motion_is_disabled() {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input(0))],
        );
        finish_worker();
        assert_eq!(host.drain(64).dispatched, 1);
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        assert_eq!(services.timers.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn playback_waits_for_frame_to_open() {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input(4900))],
        );
        finish_worker();
        host.drain(64);
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        finish_worker();
        host.drain(64);
        assert_eq!(services.timers.load(Ordering::SeqCst), 0);
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        assert_eq!(services.timers.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn delayed_frame_does_not_add_another_frame_interval() {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input(4900))],
        );
        finish_worker();
        host.drain(64);
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        finish_worker();
        host.drain(64);
        std::thread::sleep(Duration::from_millis(100));
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        let still = host.test_adapter_mut().clone();
        assert_eq!(
            services.delays.lock().unwrap().last(),
            Some(&Duration::ZERO)
        );
    }

    #[test]
    fn replacing_running_picture_discards_late_result() {
        let (signal, signals) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel();
        TEST_GATE.with_borrow_mut(|gate| *gate = Some((signal, released)));
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            Arc::new(Services::default()),
            [component::<Picture>("picture", input(0))],
        );
        signals
            .recv_timeout(Duration::from_secs(20))
            .expect("old job did not reach delivery");
        let mut replacement = input(0);
        replacement.name = "replacement".into();
        host.update_input::<Picture>(&Key::from("picture"), replacement);
        release.send(()).unwrap();
        signals
            .recv_timeout(Duration::from_secs(20))
            .expect("old job did not deliver");
        assert_eq!(host.drain(1).mutations, 0, "old picture changed the view");
        finish_worker();
        assert!(
            host.drain(64).mutations > 0,
            "replacement picture was not displayed"
        );
    }

    #[test]
    fn restart_rejects_old_results_and_cancels_timer() {
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input(4900))],
        );
        finish_worker();
        host.drain(64);
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        finish_worker();
        host.drain(64);
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        assert_eq!(services.timers.load(Ordering::SeqCst), 1);
        let mut replacement = input(4900);
        replacement.name = "replacement".into();
        host.update_input::<Picture>(&Key::from("picture"), replacement);
        assert_eq!(services.cancellations.load(Ordering::SeqCst), 1);
        let _ = sender.send(PictureMessage::Opened(1));
        host.drain(64);
        assert_eq!(services.timers.load(Ordering::SeqCst), 1);
        drop(host);
        finish_worker();
    }
}
