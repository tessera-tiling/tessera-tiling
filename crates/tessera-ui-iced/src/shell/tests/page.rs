// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window as the loop drives it, over iced's software renderer: no display.

use std::cell::RefCell;
use std::rc::Rc;

use iced::advanced::renderer::Headless as _;
use iced::advanced::{Layout, clipboard, layout, mouse};
use iced::event::Status;
use iced_runtime::user_interface::{Cache, UserInterface};
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::{ActionBus, ChangeFailure, PreferencesHost};

use super::*;
use crate::hud_draw::Parts;
use crate::runtime::PREFERENCES_PANE;

mod main_pane_slider;
mod nav_badge;

/// An open preferences window.
struct Page {
    runtime: crate::IcedRuntime,
    state: State,
    id: window::Id,
    size: iced::Size,
    renderer: iced::Renderer,
    cache: Cache,
}

impl Page {
    fn open(
        model: &Rc<RefCell<PreferencesModel>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
        section: SectionId,
        size: iced::Size,
    ) -> Self {
        let runtime = crate::IcedRuntime::new(
            crate::runtime::IcedRenderer::Software,
            tessera_ui::hud::HudPlacement::Unsupported,
        );
        let read = Rc::clone(model);
        runtime.configure_preferences(
            model.borrow().clone(),
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            on_change,
        );
        runtime.activate_action(&preferences_page_action(section));
        let mut state = State::default();
        turns::run_posts(&mut state, &runtime.shared);
        let id = state.panes.scenes[&PREFERENCES_PANE]
            .window
            .expect("the window opens");
        let mut page = Self {
            runtime,
            state,
            id,
            size,
            renderer: conformance::software(),
            cache: Cache::new(),
        };
        let _ = page.tell(Message::Resized(id, size));
        page
    }

    /// Hands `message` to the loop and runs the turns it starts.
    fn tell(&mut self, message: Message) -> Task<Message> {
        let task = update(&mut self.state, message, &self.runtime.shared);
        turns::run_posts(&mut self.state, &self.runtime.shared);
        task
    }

    fn focus(&mut self, id: NodeId) {
        let shared = &self.runtime.shared;
        shared.send_pane(PaneCommand::Focus(PREFERENCES_PANE, id));
        turns::run_posts(&mut self.state, shared);
    }

    /// Hands `event` to the widgets, and what they answer to the loop.
    fn send(&mut self, event: iced::Event, pointer: iced::Point) -> Status {
        let mut messages = Vec::new();
        let mut shown = UserInterface::build(
            view(&self.state, self.id),
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let (_, status) = shown.update(
            &[event],
            mouse::Cursor::Available(pointer),
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = shown.into_cache();
        for message in messages {
            let _ = self.tell(message);
        }
        status[0]
    }

    fn scene(&self) -> &Scene {
        &self.state.panes.scenes[&PREFERENCES_PANE]
    }

    /// Where iced lays out the first part of the item `index`, inside every box around it.
    fn first_part(&self, index: usize) -> iced::Rectangle {
        let mut shown = view(&self.state, self.id);
        let mut tree = iced::advanced::widget::Tree::new(&shown);
        let limits = layout::Limits::new(iced::Size::ZERO, self.size);
        let node = shown
            .as_widget_mut()
            .layout(&mut tree, &self.renderer, &limits);
        // The window holds the scroller, which holds one place for each item.
        let mut part = Layout::new(&node).child(0).child(0).child(index);
        while let Some(first) = part.children().next() {
            part = first;
        }
        part.bounds()
    }

    /// The texts of the page, each where it stands.
    fn texts(&mut self) -> Vec<(String, iced::Rectangle)> {
        let mut shown = UserInterface::build(
            view(&self.state, self.id),
            self.size,
            Cache::new(),
            &mut self.renderer,
        );
        let mut parts = Parts::default();
        shown.operate(&self.renderer, &mut parts);
        parts.texts
    }

    /// Paints the page with `scale` pixels to the point.
    fn paint(&mut self, scale: f32) -> Painted {
        let theme = surface_draw::theme(self.scene().dark);
        let mut shown = UserInterface::build(
            view(&self.state, self.id),
            self.size,
            Cache::new(),
            &mut self.renderer,
        );
        let style = iced::advanced::renderer::Style {
            text_color: theme.palette().text,
        };
        shown.draw(
            &mut self.renderer,
            &theme,
            &style,
            mouse::Cursor::Unavailable,
        );
        let size = iced::Size::new(
            (self.size.width * scale) as u32,
            (self.size.height * scale) as u32,
        );
        let pixels = self
            .renderer
            .screenshot(size, scale, theme.palette().background);
        Painted {
            pixels,
            width: size.width as usize,
            scale,
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        a11y::adapter::detach(self.id);
    }
}

struct Painted {
    pixels: Vec<u8>,
    width: usize,
    scale: f32,
}

impl Painted {
    /// The colour at a point of the window.
    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let (x, y) = ((x * self.scale) as usize, (y * self.scale) as usize);
        let [r, g, b, _] = self.pixels.as_chunks::<4>().0[y * self.width + x];
        [r, g, b]
    }
}

/// Whether two painted colours are one, but for the rounding of the renderer.
fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}
