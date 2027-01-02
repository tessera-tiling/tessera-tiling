// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus ring of a row of the sidebar, the list of the window whose rows take the keyboard.

use super::*;

mod cycle;
use crate::input::IcedInput;
use crate::preferences::{snapshot::render_focus, tests::host};
use crate::surface_draw::Widget;
use iced::keyboard::key::Named;
use std::{cell::RefCell, rc::Rc};
use tessera_ui_test_support::conformance::{RowRing, assert_row_ring_conforms};

const PANE: u64 = 1;
const SIZE: (u32, u32) = (1120, 1200);

struct Sidebar {
    state: State,
    shared: Arc<Shared>,
    window: window::Id,
    dark: bool,
    pixels: Vec<u8>,
}

impl Sidebar {
    fn scene(&self) -> &Scene {
        &self.state.panes.scenes[&PANE]
    }

    /// The rows from the top of the sidebar to its foot.
    fn tabs(&self) -> Vec<&Item> {
        let items = self.scene().items.iter();
        let mut tabs: Vec<_> = items
            .filter(|item| matches!(item.widget, Widget::Tab { .. }) && a11y::focusable(item))
            .collect();
        tabs.sort_by_key(|item| item.frame.1);
        tabs
    }

    fn send(&mut self, message: Message) {
        let _ = update(&mut self.state, message, &self.shared);
        let scene = self.scene();
        self.pixels = render_focus(&scene.items, SIZE, self.dark, scene.focus.as_ref());
    }
}

impl RowRing for Sidebar {
    fn show(&mut self, dark: bool) {
        let items = Rc::new(RefCell::new(Vec::new()));
        let mut host = host(Rc::clone(&items));
        host.set_dark(dark);
        host.resized(SIZE.0, SIZE.1);
        host.open(tessera_ui::SectionId::Application);
        let size = size(SIZE.0 as f32, SIZE.1 as f32);
        self.dark = dark;
        self.state.panes.show(PANE, None, size, dark, items.take());
        self.state.panes.opened(PANE, self.window);
    }

    fn rows(&self) -> usize {
        self.tabs().len()
    }

    fn click(&mut self, row: usize) {
        let id = self.tabs()[row].id.clone();
        self.send(Message::Control(self.window, Msg(id, IcedInput::Press)));
    }

    fn key(&mut self, row: usize) {
        let (from, key) = if row == 0 {
            (1, Named::ArrowUp)
        } else {
            (row - 1, Named::ArrowDown)
        };
        let from = self.tabs()[from].id.clone();
        self.shared.send_pane(PaneCommand::Focus(PANE, from));
        self.send(Message::Sink);
        self.send(Message::PaneKey(self.window, key, false));
        assert_eq!(
            self.scene().focus.as_ref(),
            Some(&self.tabs()[row].id),
            "{key:?} gives row {row} the keyboard"
        );
    }

    fn size(&self, row: usize) -> (f64, f64) {
        let (_, _, width, height) = self.tabs()[row].frame;
        (f64::from(width), f64::from(height))
    }

    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let (left, top, ..) = self.tabs()[row].frame;
        let at = ((top + y as u32) * SIZE.0 + left + x as u32) as usize * 4;
        [self.pixels[at], self.pixels[at + 1], self.pixels[at + 2]]
    }
}

#[test]
fn the_ring_of_a_sidebar_row_is_whole_and_only_the_keyboard_shows_it() {
    assert_row_ring_conforms(&mut Sidebar {
        state: State::default(),
        shared: Shared::new(),
        window: pane_window(),
        dark: false,
        pixels: Vec::new(),
    });
}
