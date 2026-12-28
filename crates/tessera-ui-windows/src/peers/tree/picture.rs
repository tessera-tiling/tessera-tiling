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

pub(super) struct Picture {
    started: Instant,
    pixels: Vec<u8>,
    timer: Option<ComponentTimer>,
    window: Option<windows::Win32::Foundation::HWND>,
}

impl Picture {
    fn restart(&mut self, input: &PictureInput, context: &ComponentContext<Self>) {
        self.started = Instant::now();
        self.pixels.clone_from(&input.initial);
        self.window = None;
        self.timer = (input.duration_ms > 0).then(|| {
            context.set_timeout(Duration::from_millis(u64::from(input.frame_ms.max(1))), ())
        });
    }
}

impl Component for Picture {
    type Input = PictureInput;
    type Message = ();

    fn create(input: &Self::Input, context: &ComponentContext<Self>) -> Self {
        let mut picture = Self {
            started: Instant::now(),
            pixels: Vec::new(),
            timer: None,
            window: None,
        };
        picture.restart(input, context);
        picture
    }

    fn input_changed(&mut self, input: &Self::Input, context: &ComponentContext<Self>) {
        self.restart(input, context);
    }

    fn update(&mut self, (): (), context: &ComponentContext<Self>) {
        let input = context.input();
        let elapsed = u32::try_from(self.started.elapsed().as_millis()).unwrap_or(u32::MAX);
        if self.window.is_none() {
            let secondary = input.node.id.surface() == tessera_ui::toolkit::id::Surface::Secondary;
            self.window = crate::platform::window::surface_window(secondary).filter(|&hwnd| {
                // SAFETY: this only queries the process window returned by surface_window.
                unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() }
            });
        }
        let hidden = self.window.is_some_and(|hwnd| {
            // SAFETY: this only queries the previously observed process window.
            !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool() }
        });
        let finished = elapsed >= input.duration_ms || hidden || reduced_motion();
        let mut sample = input.context;
        sample.playback = if finished {
            Playback::Still
        } else {
            Playback::At(elapsed)
        };
        if let Some(pixels) = input.resolved.picture_artwork(sample).and_then(|frame| {
            crate::preferences::svg::artwork_png(&frame, sample.size.0, sample.size.1)
        }) {
            self.pixels = pixels;
        }
        self.timer = (!finished).then(|| {
            context.set_timeout(Duration::from_millis(u64::from(input.frame_ms.max(1))), ())
        });
    }

    fn view(&self, input: &Self::Input, _: &mut ViewContext<Self>) -> View {
        let image = Image::new()
            .source_data(EncodedImage::new(self.pixels.clone()))
            .max_width(input.context.size.0)
            .stretch(Stretch::Uniform);
        if input.name.is_empty() {
            image.into()
        } else {
            image.automation_name(&input.name).into()
        }
    }
}
