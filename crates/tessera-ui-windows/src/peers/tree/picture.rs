// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::time::Duration;
use tessera_ui::preview::artwork::{PictureContext, Playback};
use tessera_ui::toolkit::factory::ResolvedNode;
use windows_reactor::{Component, ComponentContext, ComponentTask, ComponentTimer};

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
    pub initial: Vec<u8>,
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

#[derive(Clone)]
pub(super) enum PictureMessage {
    StillOpened,
    Prepared(Option<Vec<EncodedImage>>),
    FrameOpened,
    FrameFailed,
    Tick,
}

pub(super) struct Picture {
    still: EncodedImage,
    sources: [Option<EncodedImage>; 2],
    decoded: [bool; 2],
    shown: usize,
    loading: Option<usize>,
    frames: Vec<EncodedImage>,
    next: usize,
    finished: bool,
    task: Option<ComponentTask>,
    timer: Option<ComponentTimer>,
    window: Option<windows::Win32::Foundation::HWND>,
}

impl Picture {
    fn restart(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
        self.timer = None;
        let same_still = self.decoded[0]
            && self.sources[0]
                .as_ref()
                .is_some_and(|source| source.as_bytes() == input.initial);
        self.still = EncodedImage::new(input.initial.clone());
        self.sources = [Some(self.still.clone()), None];
        self.decoded = [same_still, false];
        self.shown = 0;
        self.loading = None;
        self.frames.clear();
        self.next = 0;
        self.finished = input.duration_ms == 0;
        self.window = None;
        self.task = (!self.finished).then(|| {
            let source = tessera_ui::preview::artwork::PictureSource::of(&input.resolved);
            let sample = input.context;
            let duration = input.duration_ms;
            let interval = input.frame_ms.max(1);
            let still = self.still.clone();
            context.spawn_background(move |cancel| {
                let prepare = || -> Option<Vec<EncodedImage>> {
                    let count = usize::try_from(duration.div_ceil(interval))
                        .ok()?
                        .checked_add(1)?;
                    let width = (sample.size.0 * 2.0).round() as usize;
                    let height = (sample.size.1 * 2.0).round() as usize;
                    if width
                        .checked_mul(height)?
                        .checked_mul(4)?
                        .checked_mul(count)?
                        > tessera_ui::preview::artwork::PREPARED_BYTES_LIMIT
                    {
                        return None;
                    }
                    let mut frames = Vec::with_capacity(count);
                    for elapsed in (0..duration).step_by(interval as usize) {
                        if cancel.is_cancelled() {
                            return None;
                        }
                        let frame = source.artwork(PictureContext {
                            playback: Playback::At(elapsed),
                            ..sample
                        })?;
                        frames.push(EncodedImage::new(crate::preferences::svg::artwork_png(
                            &frame,
                            sample.size.0,
                            sample.size.1,
                        )?));
                    }
                    frames.push(still);
                    Some(frames)
                };
                PictureMessage::Prepared(prepare())
            })
        });
    }

    fn load_next(&mut self, context: &ComponentContext<Self>) {
        let Some(frame) = self.frames.get(self.next).cloned() else {
            self.finished = true;
            return;
        };
        let slot = 1 - self.shown;
        let ready = self.decoded[slot] && self.sources[slot].as_ref() == Some(&frame);
        self.sources[slot] = Some(frame);
        self.decoded[slot] = ready;
        self.loading = Some(slot);
        if ready {
            let _ = context.sender().send(PictureMessage::FrameOpened);
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = PictureMessage;

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let still = EncodedImage::new(input.initial.clone());
        let mut picture = Self {
            still: still.clone(),
            sources: [Some(still), None],
            decoded: [false; 2],
            shown: 0,
            loading: None,
            frames: Vec::new(),
            next: 0,
            finished: false,
            task: None,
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
            PictureMessage::StillOpened => {
                self.decoded[0] = true;
                if !self.frames.is_empty() && self.loading.is_none() && !self.finished {
                    self.load_next(context);
                }
            }
            PictureMessage::Prepared(frames) => {
                self.task = None;
                if (input.reduced_motion)() {
                    self.finished = true;
                } else if let Some(frames) = frames {
                    self.frames = frames;
                    if self.decoded[0] {
                        self.load_next(context);
                    }
                } else {
                    self.finished = true;
                }
            }
            PictureMessage::FrameOpened => {
                let Some(slot) = self.loading.take() else {
                    return;
                };
                self.decoded[slot] = true;
                self.shown = slot;
                self.next += 1;
                if self.next < self.frames.len() && !self.finished {
                    self.timer = Some(context.set_timeout(
                        Duration::from_millis(u64::from(input.frame_ms.max(1))),
                        PictureMessage::Tick,
                    ));
                } else {
                    self.finished = true;
                    self.frames.clear();
                }
            }
            PictureMessage::FrameFailed => {
                self.loading = None;
                self.finished = true;
                self.frames.clear();
            }
            PictureMessage::Tick => {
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
                if hidden || (input.reduced_motion)() {
                    self.next = self.frames.len().saturating_sub(1);
                }
                self.load_next(context);
            }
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
            if self.loading == Some(slot) {
                image
                    .on_opened(context.message(PictureMessage::FrameOpened))
                    .on_failed(context.message(PictureMessage::FrameFailed))
            } else if slot == 0 && !self.decoded[0] {
                image.on_opened(context.message(PictureMessage::StillOpened))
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
    }
    struct Timer;
    impl ComponentTimerRegistration for Timer {
        fn cancel(&self) {}
    }
    impl ComponentServices for Services {
        fn spawn_background(&self, work: Box<dyn FnOnce() + Send>) {
            self.work.lock().unwrap().push(work);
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

    #[test]
    fn playback_waits_for_slow_preparation() {
        check_playback(false);
    }

    #[test]
    fn reduced_motion_keeps_the_still_without_a_timer() {
        check_playback(true);
    }

    fn check_playback(reduced: bool) {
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
        let input = PictureInput {
            node,
            resolved: Rc::new(resolved),
            context: PictureContext {
                dark: false,
                high_contrast: false,
                size: (32.0, 20.0),
                playback: Playback::At(0),
            },
            name: String::new(),
            initial: vec![1],
            duration_ms: 4900,
            frame_ms: 40,
            reduced_motion: if reduced { || true } else { || false },
        };
        let services = Arc::new(Services::default());
        let mut host = ComponentHost::mount_with_services(
            RecordingAdapter::default(),
            services.clone(),
            [component::<Picture>("picture", input)],
        );
        let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
        let _ = sender.send(PictureMessage::StillOpened);
        host.drain(64);
        let still = host.test_adapter_mut().clone();
        assert_eq!(
            services.timers.load(Ordering::SeqCst),
            0,
            "reduced_motion={reduced}; last action=StillOpened"
        );
        let work = services
            .work
            .lock()
            .unwrap()
            .pop()
            .expect("frame preparation starts");
        work();
        let prepared = host.drain(64);
        let _ = sender.send(PictureMessage::FrameOpened);
        let opened = host.drain(64);
        if reduced {
            assert_eq!(
                services.timers.load(Ordering::SeqCst),
                0,
                "reduced_motion={reduced}; last action=FrameOpened; prepared={prepared:?}; opened={opened:?}"
            );
            assert_eq!(
                *host.test_adapter_mut(),
                still,
                "reduced_motion={reduced}; last action=FrameOpened; prepared={prepared:?}; opened={opened:?}"
            );
        } else {
            assert!(
                services.timers.load(Ordering::SeqCst) > 0,
                "reduced_motion={reduced}; last action=FrameOpened; prepared={prepared:?}; opened={opened:?}"
            );
        }
    }
}
