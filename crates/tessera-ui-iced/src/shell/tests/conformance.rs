// SPDX-License-Identifier: GPL-3.0-or-later
//! The card window of the shell keeps the shared rules of a HUD.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::Headless as _;
use tessera_ui::toolkit::component::{Symbol, Tree};
use tessera_ui_test_support::conformance::hud::DrawnBadge;
use tessera_ui_test_support::conformance::{RealizedHud, assert_hud_conforms};

use super::*;
use crate::hud_draw::{CARD, MARK, PICTURE, Parts, SIGN};

struct Realized {
    runtime: crate::IcedRuntime,
    surface: Box<dyn tessera_ui::HudSurface>,
    renderer: iced::Renderer,
    state: State,
    parts: Parts,
}

impl Realized {
    fn slot(&self) -> &Slot {
        self.state.slots.values().next().expect("a card shows")
    }
}

impl RealizedHud for Realized {
    fn show(&mut self, tree: &Tree) {
        self.surface.show(tree);
        let _ = update(&mut self.state, Message::Tick, &self.runtime.shared);
        self.parts = Parts::default();
        let (_, size) = card_window::frame(self.slot()).expect("the card fits");
        let window = self.slot().window.expect("the card has a window");
        let mut view = view(&self.state, window);
        let mut tree = iced::advanced::widget::Tree::new(&view);
        let limits = layout::Limits::new(iced::Size::ZERO, size);
        let node = view
            .as_widget_mut()
            .layout(&mut tree, &self.renderer, &limits);
        let layout = Layout::new(&node);
        view.as_widget_mut()
            .operate(&mut tree, layout, &self.renderer, &mut self.parts);
    }
    fn drawn_texts(&self) -> Vec<String> {
        let texts = self.parts.texts.iter();
        texts.map(|(text, _)| text.clone()).collect()
    }
    fn accessible_text(&self) -> String {
        let tree = self.slot().view.accessibility(None);
        tree.nodes[0].1.label().unwrap_or_default().to_owned()
    }
    fn drawn_symbols(&self) -> Vec<(Symbol, u32)> {
        let level = self.slot().view.sign.map(Symbol::Level);
        [(MARK, Some(Symbol::BrandMark)), (SIGN, level)]
            .into_iter()
            .filter_map(|(name, symbol)| Some((symbol?, self.parts.of(name)?.width())))
            .collect()
    }
    fn drawn_badge(&self) -> DrawnBadge {
        let parts = &self.parts;
        let (_, size) = card_window::frame(self.slot()).expect("the card fits");
        let tops = parts.texts.iter().map(|(_, at)| at.y as i32);
        let named = [SIGN, PICTURE].into_iter().filter_map(|n| parts.of(n));
        let (width, height) = (size.width as u32, size.height as u32);
        DrawnBadge {
            window: Rect::new(0, 0, width, height).expect("a window"),
            card: parts.of(CARD).expect("the card"),
            badge: parts.of(MARK).expect("the badge"),
            content_top: tops.chain(named.map(Rect::y)).min().expect("content"),
        }
    }
}

#[test]
fn the_card_window_conforms() {
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display");
    let mut hud = Realized {
        runtime,
        surface,
        renderer,
        state: State::default(),
        parts: Parts::default(),
    };
    assert_hud_conforms(&mut hud, &tessera_i18n::Localizer::with_locale("en"));
}

/// The room of the window lies outside the card: the card stands where the core fits it.
#[test]
fn the_card_keeps_its_place_on_the_screen() {
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    surface.show(&Hud::tree(&HudNotice::from("Work".to_owned())));
    let mut state = State::default();
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    let slot = state.slots.values().next().expect("one card");
    let (origin, size) = card_window::frame(slot).expect("fits");
    let own = card_window::own_rect(slot).expect("fits");
    let fitted = hud_draw::card_geometry(&slot.view, slot.area.expect("an area")).expect("fits");
    let place = |at: f32, own: i32| at as i32 + own;
    assert_eq!(
        (place(origin.x, own.x()), place(origin.y, own.y())),
        (fitted.x(), fitted.y())
    );
    assert_eq!(
        (own.width(), own.height()),
        (fitted.width(), fitted.height())
    );
    // The shadow reaches its blur to each side, less its way down at the top.
    let right = size.width as i32 - own.x() - own.width() as i32;
    let bottom = size.height as i32 - own.y() - own.height() as i32;
    assert_eq!((own.x(), own.y(), right, bottom), (40, 26, 40, 54));
}

/// The thumbnail draws the windows of its layout wherever the card stands in its window.
#[test]
fn the_thumbnail_draws_its_layout_inside_the_window_of_the_card() {
    use tessera_ui::hud::{Hud, HudNotice};
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let layout = tessera_core::layout::LayoutId::Tall;
    let notice = HudNotice::layout_card(layout, Some("Desk"), Some(3), &localizer);
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    let mut hud = Realized {
        runtime,
        surface,
        renderer: iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("tiny-skia draws without a display"),
        state: State::default(),
        parts: Parts::default(),
    };
    hud.show(&Hud::tree(&notice));
    let slot = hud.state.slots.values_mut().next().expect("a card");
    // Past the fade.
    slot.shown = Instant::now()
        .checked_sub(Duration::from_secs(5))
        .expect("an earlier time");
    let (_, size) = card_window::frame(slot).expect("fits");
    let mut view = view(&hud.state, slot_window(&hud.state));
    let mut tree = iced::advanced::widget::Tree::new(&view);
    let limits = layout::Limits::new(iced::Size::ZERO, size);
    let node = view
        .as_widget_mut()
        .layout(&mut tree, &hud.renderer, &limits);
    let layout = Layout::new(&node);
    let style = iced::advanced::renderer::Style {
        text_color: iced::Color::WHITE,
    };
    view.as_widget().draw(
        &tree,
        &mut hud.renderer,
        &iced::Theme::Dark,
        &style,
        layout,
        iced::mouse::Cursor::Unavailable,
        &layout.bounds(),
    );
    let (width, height) = (size.width as u32, size.height as u32);
    let pixels = hud.renderer.screenshot(
        iced::Size::new(width, height),
        1.0,
        iced::Color::TRANSPARENT,
    );
    let picture = hud.parts.of(PICTURE).expect("the thumbnail");
    let pixel = |x: u32, y: u32| {
        let at = 4 * ((picture.y() as u32 + y) * width + picture.x() as u32 + x) as usize;
        <[u8; 4]>::try_from(&pixels[at..at + 4]).expect("a pixel")
    };
    // The main window takes the left part; the space at the corner stays the ground.
    let (ground, main) = (pixel(0, 0), pixel(20, picture.height() / 2));
    assert_ne!(ground, main, "the main window stands out from the ground");
}

fn slot_window(state: &State) -> window::Id {
    let slot = state.slots.values().next().expect("a card");
    slot.window.expect("the card has a window")
}
