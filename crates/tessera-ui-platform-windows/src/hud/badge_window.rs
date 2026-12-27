// SPDX-License-Identifier: GPL-3.0-or-later
//! What stands around the card or the panel on screen, in a window of its own that takes no click:
//! the badge, and the shadow of the card.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_ui::hud::{BADGE, BADGE_RAISE_MS};
use windows_reactor::{
    Component, ComponentContext, ComponentTimer, Grid, KeyedView, StackPanel, View, ViewContext,
    WindowBackdrop, WindowVisuals,
};

use super::badge::{badge_images, card_shadow};
use super::window::{HudInput, Message, expiry};

/// The clear edge of the window of the panel's badge around its image, for the shadow, in logical pixels.
pub(super) const EDGE: u32 = BADGE.shadow_blur;
/// The side of that window.
pub(super) const WINDOW: u32 = BADGE.image + 2 * EDGE;
/// Finds the badge's window. Invisible, so a screen reader has no second object to name.
pub(super) const TITLE: &str = "\u{2060}";
/// The same for the badge of the shortcuts panel, which a card can appear beside.
const PANEL_TITLE: &str = "\u{2060}\u{2060}";

/// The window of the badge and the shadow of the card on screen: the system gives a window the mouse as a
/// whole, so the room around the card is a window that takes none and never the focus.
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
        if input.0.as_ref().is_none_or(|show| show.around.is_none()) {
            let _ = context.close_window();
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Present => {
                if let Some(show) = &self.input.0 {
                    let alpha = show.alpha.load(Ordering::SeqCst);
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
        let shown = self.input.0.as_ref();
        let Some((show, around)) = shown.and_then(|show| Some((show, show.around.as_ref()?)))
        else {
            return StackPanel::new().into();
        };
        let mut images: Vec<_> = card_shadow(&show.card, around.card).into_iter().collect();
        images.extend(around.badge.into_iter().flat_map(badge_images));
        clear_view(TITLE, around.bounds, images, context)
    }
}

/// The clear window at `bounds` with `images` in it.
fn clear_view<C: Component>(
    title: &str,
    bounds: (i32, i32, i32, i32),
    images: Vec<KeyedView>,
    context: &mut ViewContext<C>,
) -> View {
    context.window_title(title.to_owned());
    context.window_visuals(
        WindowVisuals::new()
            .backdrop(WindowBackdrop::Clear)
            .overlay(bounds.0, bounds.1, bounds.2, bounds.3)
            .always_on_top(true)
            .minimizable(false),
    );
    Grid::new().keyed_children(images).into()
}

/// Where the badge of the shortcuts panel stands, and the answer of that panel.
#[derive(Clone)]
pub struct PanelBadgeInput {
    /// The window on the desktop: left, top, width, height in device pixels.
    pub bounds: (i32, i32, i32, i32),
    /// Not 0 once the panel closes: the badge goes with it.
    pub ended: Arc<AtomicU8>,
}

impl PartialEq for PanelBadgeInput {
    fn eq(&self, other: &Self) -> bool {
        self.bounds == other.bounds && Arc::ptr_eq(&self.ended, &other.ended)
    }
}

/// The window of the badge of the shortcuts panel. The panel takes the front, so the badge looks
/// again and again whether it still stands above it.
pub struct PanelBadge {
    ended: Arc<AtomicU8>,
    ready: bool,
    timer: ComponentTimer,
}

impl Component for PanelBadge {
    type Input = PanelBadgeInput;
    type Message = ();

    fn create(input: &PanelBadgeInput, context: &ComponentContext<Self>) -> Self {
        Self {
            ended: Arc::clone(&input.ended),
            ready: false,
            timer: context.set_timeout(Duration::ZERO, ()),
        }
    }

    fn input_changed(&mut self, input: &PanelBadgeInput, _: &ComponentContext<Self>) {
        self.ended = Arc::clone(&input.ended);
    }

    fn update(&mut self, (): (), context: &ComponentContext<Self>) {
        if self.ended.load(Ordering::Acquire) != 0 {
            let _ = context.close_window();
            return;
        }
        if self.ready {
            super::overlay::keep_above(PANEL_TITLE);
        } else {
            self.ready = super::overlay::pass_through(PANEL_TITLE);
            // Windows passes the clicks through a layered window only.
            super::overlay::set_opacity(PANEL_TITLE, 1.0);
        }
        let again = Duration::from_millis(BADGE_RAISE_MS.into());
        self.timer = context.set_timeout(again, ());
    }

    fn view(&self, input: &PanelBadgeInput, context: &mut ViewContext<Self>) -> View {
        let images = Rect::new(EDGE as i32, EDGE as i32, BADGE.image, BADGE.image)
            .into_iter()
            .flat_map(badge_images)
            .collect();
        clear_view(PANEL_TITLE, input.bounds, images, context)
    }
}
