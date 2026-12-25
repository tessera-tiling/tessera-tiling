// SPDX-License-Identifier: GPL-3.0-or-later
//! The badge of the card on screen, in a window of its own that takes no click.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_ui::hud::BADGE;
use windows_reactor::{
    Component, ComponentContext, ComponentTimer, Grid, StackPanel, View, ViewContext,
    WindowBackdrop, WindowVisuals,
};

use super::badge::badge_images;
use super::window::{HudInput, Message, expiry};

/// The clear edge of the badge's window around its image, for the shadow, in logical pixels.
pub(super) const EDGE: u32 = BADGE.shadow_blur;
/// The side of that window.
pub(super) const WINDOW: u32 = BADGE.image + 2 * EDGE;
/// Finds the badge's window. Invisible, so a screen reader has no second object to name.
pub(super) const TITLE: &str = "\u{2060}";

/// The window of the badge of the card on screen: the system gives a window the mouse as a
/// whole, so the room above the card is a window that takes none and never the focus.
pub(crate) struct BadgeWindow {
    input: HudInput,
    _timer: Option<ComponentTimer>,
    _present: ComponentTimer,
}

impl Component for BadgeWindow {
    type Input = HudInput;
    type Message = Message;

    fn create(input: &HudInput, context: &ComponentContext<Self>) -> Self {
        Self {
            input: input.clone(),
            _timer: expiry(input, context),
            _present: context.set_timeout(Duration::ZERO, Message::Present),
        }
    }

    fn input_changed(&mut self, input: &HudInput, context: &ComponentContext<Self>) {
        self.input = input.clone();
        self._timer = expiry(input, context);
        self._present = context.set_timeout(Duration::ZERO, Message::Present);
        if input.0.as_ref().is_none_or(|show| show.badge.is_none()) {
            let _ = context.close_window();
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Present => {
                if let Some(show) = &self.input.0 {
                    let alpha = show.alpha.load(std::sync::atomic::Ordering::SeqCst);
                    super::overlay::pass_through(TITLE);
                    super::overlay::set_opacity(TITLE, f64::from(alpha) / 255.0);
                }
            }
            _ => {
                let _ = context.close_window();
            }
        }
    }

    fn view(&self, _input: &HudInput, context: &mut ViewContext<Self>) -> View {
        let Some(bounds) = self.input.0.as_ref().and_then(|show| show.badge) else {
            return StackPanel::new().into();
        };
        context.window_title(TITLE.to_owned());
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(WindowBackdrop::Clear)
                .overlay(bounds.0, bounds.1, bounds.2, bounds.3)
                .always_on_top(true)
                .minimizable(false),
        );
        let images = Rect::new(EDGE as i32, EDGE as i32, BADGE.image, BADGE.image)
            .into_iter()
            .flat_map(badge_images);
        Grid::new().keyed_children(images).into()
    }
}
