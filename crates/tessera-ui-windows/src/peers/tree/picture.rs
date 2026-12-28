// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::time::{Duration, Instant};
use tessera_ui::preview::artwork::{PictureContext, Playback};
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
    pub initial: Vec<u8>,
    pub duration_ms: u32,
    pub frame_ms: u32,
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
    FrameOpened,
    FrameFailed,
    Tick,
}

pub(super) struct Picture {
    started: Option<Instant>,
    still: EncodedImage,
    frame: Option<EncodedImage>,
    frame_ready: bool,
    finished: bool,
    timer: Option<ComponentTimer>,
    window: Option<windows::Win32::Foundation::HWND>,
}

impl Picture {
    fn restart(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        let loaded = self.started.is_some() && self.still.as_bytes() == input.initial;
        self.started = loaded.then(Instant::now);
        if !loaded {
            self.still = EncodedImage::new(input.initial.clone());
        }
        self.frame = None;
        self.frame_ready = false;
        self.finished = input.duration_ms == 0;
        self.timer = (loaded && !self.finished).then(|| {
            context.set_timeout(
                Duration::from_millis(u64::from(input.frame_ms.max(1))),
                PictureMessage::Tick,
            )
        });
        self.window = None;
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = PictureMessage;

    fn create(input: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self {
            started: None,
            still: EncodedImage::new(input.initial.clone()),
            frame: None,
            frame_ready: false,
            finished: input.duration_ms == 0,
            timer: None,
            window: None,
        }
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<Self>) {
        self.restart(input, context);
    }

    fn update(&mut self, message: PictureMessage, context: &ComponentContext<Self>) {
        let input = context.input();
        match message {
            PictureMessage::StillOpened if self.started.is_none() => {
                self.started = Some(Instant::now());
            }
            PictureMessage::FrameOpened => self.frame_ready = true,
            PictureMessage::FrameFailed => {
                self.finished = true;
                self.frame_ready = false;
            }
            PictureMessage::Tick => {
                let Some(started) = self.started else { return };
                let elapsed = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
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
                self.finished = elapsed >= input.duration_ms || hidden || reduced_motion();
                if self.finished {
                    self.frame_ready = false;
                    self.frame = None;
                    return;
                }
                let mut sample = input.context;
                sample.playback = Playback::At(elapsed);
                if let Some(pixels) = input.resolved.picture_artwork(sample).and_then(|frame| {
                    crate::preferences::svg::artwork_png(&frame, sample.size.0, sample.size.1)
                }) {
                    self.frame = Some(EncodedImage::new(pixels));
                    self.frame_ready = false;
                } else {
                    self.finished = true;
                }
                return;
            }
            _ => return,
        }
        if !self.finished {
            self.timer = Some(context.set_timeout(
                Duration::from_millis(u64::from(input.frame_ms.max(1))),
                PictureMessage::Tick,
            ));
        }
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        let still = Image::new()
            .source_data(self.still.clone())
            .max_width(input.context.size.0)
            .stretch(Stretch::Uniform)
            .opacity(if self.frame_ready { 0.0 } else { 1.0 })
            .on_opened(context.message(PictureMessage::StillOpened));
        let frame = Image::new()
            .max_width(input.context.size.0)
            .stretch(Stretch::Uniform)
            .opacity(if self.frame_ready { 1.0 } else { 0.0 });
        let frame = if let Some(source) = &self.frame {
            frame
                .source_data(source.clone())
                .on_opened(context.message(PictureMessage::FrameOpened))
                .on_failed(context.message(PictureMessage::FrameFailed))
        } else {
            frame
        };
        let picture = Grid::new().children((still, frame));
        if input.name.is_empty() {
            picture.into()
        } else {
            picture.automation_name(&input.name).into()
        }
    }
}
