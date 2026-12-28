// SPDX-License-Identifier: GPL-3.0-or-later
//! The card window of the shell keeps the shared rules of a HUD.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::Headless as _;
use tessera_ui::toolkit::component::{Level, Symbol, Tree};
use tessera_ui_test_support::conformance::hud::DrawnBadge;
use tessera_ui_test_support::conformance::{RealizedHud, assert_hud_conforms};

use super::*;
use crate::hud_draw::{CARD, MARK, PICTURE, Parts, SIGN};

/// Whether the cards of [`hud_of_the_shell`] have a clear room. On Linux their session is not X11,
/// so no compositor is asked for.
fn clear() -> bool {
    cfg!(target_os = "linux") || platform::clear_window()
}

struct Realized {
    runtime: crate::IcedRuntime,
    surface: Box<dyn tessera_ui::HudSurface>,
    renderer: iced::Renderer,
    state: State,
    parts: Parts,
    /// The parts of the window that shows the badge, and its size.
    around: (Parts, iced::Size),
}

/// The parts that `window` lays out in `size`.
fn parts(state: &State, window: window::Id, renderer: &iced::Renderer, size: iced::Size) -> Parts {
    let mut parts = Parts::default();
    let mut view = view(state, window);
    let mut tree = iced::advanced::widget::Tree::new(&view);
    let limits = layout::Limits::new(iced::Size::ZERO, size);
    let node = view.as_widget_mut().layout(&mut tree, renderer, &limits);
    let layout = Layout::new(&node);
    view.as_widget_mut()
        .operate(&mut tree, layout, renderer, &mut parts);
    parts
}

/// The parts of the window that shows the badge of `slot`, and its size.
fn around(state: &State, slot: &Slot, renderer: &iced::Renderer) -> (Parts, iced::Size) {
    let (_, size) = card_window::frame(slot).expect("the card fits");
    let own = slot.window.expect("the card has a window");
    let (window, size) = slot.badge.map_or((own, size), |badge| {
        (badge, size.expand(hud_draw::room(&slot.view.card)))
    });
    (parts(state, window, renderer, size), size)
}

fn software() -> iced::Renderer {
    iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display")
}

impl Realized {
    fn slot(&self) -> &Slot {
        self.state.slots.values().next().expect("a card shows")
    }
}

impl RealizedHud for Realized {
    fn look(&self) -> HudCard {
        if clear() {
            tessera_ui::hud::HUD_CARD
        } else {
            tessera_ui::hud::HUD_CARD.without_clear_window(platform::HERE)
        }
    }
    fn show(&mut self, tree: &Tree) {
        self.surface.show(tree);
        let _ = update(
            &mut self.state,
            Message::Tick(std::time::Instant::now()),
            &self.runtime.shared,
        );
        let (_, size) = card_window::frame(self.slot()).expect("the card fits");
        let window = self.slot().window.expect("the card has a window");
        self.parts = parts(&self.state, window, &self.renderer, size);
        self.around = around(&self.state, self.slot(), &self.renderer);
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
        let mark = (&self.around.0, MARK, Some(Symbol::BrandMark));
        [mark, (&self.parts, SIGN, level)]
            .into_iter()
            .filter_map(|(parts, name, symbol)| Some((symbol?, parts.of(name)?.width())))
            .collect()
    }
    fn drawn_badge(&self) -> DrawnBadge {
        let parts = &self.parts;
        let (around, size) = &self.around;
        let card = around.of(CARD).expect("the card");
        let own = parts.of(CARD).expect("the card in its own window");
        assert_eq!((card.width(), card.height()), (own.width(), own.height()));
        let tops = parts.texts.iter().map(|(_, at)| at.y as i32);
        let named = [SIGN, PICTURE].into_iter().filter_map(|n| parts.of(n));
        let (width, height) = (size.width as u32, size.height as u32);
        DrawnBadge {
            window: Rect::new(0, 0, width, height).expect("a window"),
            card,
            badge: around.of(MARK).expect("the badge"),
            content_top: tops.chain(named.map(Rect::y)).min().expect("content") - own.y()
                + card.y(),
        }
    }
}

#[test]
fn the_card_window_conforms() {
    let (runtime, surface) = super::hud_of_the_shell_in(Duration::from_secs(8), "de");
    let mut hud = Realized {
        runtime,
        surface,
        renderer: software(),
        state: State::default(),
        parts: Parts::default(),
        around: Default::default(),
    };
    assert_hud_conforms(&mut hud, &tessera_i18n::Localizer::with_locale("de"));
}
#[test]
fn swap_pictures_change_when_the_work_area_narrows() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};

    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    surface.show(&Hud::tree(&notice));
    let mut state = State::default();
    let _ = update(&mut state, Message::Tick(Instant::now()), &runtime.shared);
    let before = state
        .slots
        .values()
        .next()
        .unwrap()
        .view
        .comparison
        .as_ref()
        .unwrap()
        .frames
        .as_ref()
        .unwrap()
        .at(0)[0]
        .clone();
    surface.place_within(Rect::new(0, 0, 430, 900).unwrap());
    let _ = update(&mut state, Message::Tick(Instant::now()), &runtime.shared);
    let source = state
        .slots
        .values()
        .next()
        .unwrap()
        .view
        .comparison
        .as_ref()
        .unwrap()
        .source
        .as_ref()
        .unwrap();
    let mut pending = source.pending.lock().unwrap();
    let receiver = pending.take().unwrap();
    drop(pending);
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("preview worker finished");
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(result).unwrap();
    *source.pending.lock().unwrap() = Some(receiver);
    let _ = update(&mut state, Message::Tick(Instant::now()), &runtime.shared);
    let after = &state
        .slots
        .values()
        .next()
        .unwrap()
        .view
        .comparison
        .as_ref()
        .unwrap()
        .frames
        .as_ref()
        .unwrap()
        .at(0)[0];
    assert_ne!(
        &before, after,
        "the picture must be regenerated for the narrower card"
    );
}
/// The room of the window lies outside the card: the card stands where the core fits it.
#[test]
fn the_card_keeps_its_place_on_the_screen() {
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    surface.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    let _ = update(
        &mut state,
        Message::Tick(std::time::Instant::now()),
        &runtime.shared,
    );
    let slot = state.slots.values().next().expect("one card");
    let (origin, _) = card_window::frame(slot).expect("fits");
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
    let (around, size) = around(&state, slot, &software());
    let card = around.of(CARD).expect("the card");
    let right = size.width as i32 - card.x() - card.width() as i32;
    let bottom = size.height as i32 - card.y() - card.height() as i32;
    // The shadow reaches its blur to each side, less its way down at the top. A window without a
    // clear part is the card alone.
    let clear = clear();
    let reach = if clear {
        (40, 26, 40, 54)
    } else {
        (0, 0, 0, 0)
    };
    assert_eq!((card.x(), card.y(), right, bottom), reach);
}

/// The badge stands where reading starts, and its window goes with the card.
#[test]
fn the_badge_follows_the_direction_and_the_end_of_its_card() {
    use iced::futures::StreamExt;
    use tessera_i18n::TextDirection;
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    surface.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    let _ = update(
        &mut state,
        Message::Tick(std::time::Instant::now()),
        &runtime.shared,
    );
    let slot = state.slots.values_mut().next().expect("one card");
    slot.view.direction = TextDirection::Rtl;
    let slot = state.slots.values().next().expect("one card");
    let has_room = hud_draw::room(&slot.view.card) != iced::Padding::ZERO;
    assert_eq!(slot.badge.is_some(), platform::OWN_BADGE && has_room);
    let (around, _) = around(&state, slot, &software());
    let card = around.of(CARD).expect("the card");
    let mirrored = slot.view.card.badge(card, TextDirection::Rtl);
    assert_eq!(around.of(MARK), mirrored);

    let open: Vec<_> = slot.badge.into_iter().chain(slot.window).collect();
    surface.destroy();
    let task = update(
        &mut state,
        Message::Tick(std::time::Instant::now()),
        &runtime.shared,
    );
    let actions = iced_runtime::task::into_stream(task).expect("a task");
    let closed = actions.filter_map(async |action| match action {
        iced_runtime::Action::Window(iced_runtime::window::Action::Close(id)) => Some(id),
        _ => None,
    });
    let closed: Vec<_> = iced::futures::executor::block_on(closed.collect());
    assert_eq!(closed, open, "the badge closes first");
}

fn paint_notice(
    tree: &Tree,
    scheme: tessera_ui::ColorScheme,
    locale: &str,
) -> (Vec<u8>, Parts, u32) {
    let (runtime, surface) = super::hud_of_the_shell_in(Duration::from_secs(8), locale);
    surface.input().expect("card input").bind(Arc::new(|_| {}));
    let mut hud = Realized {
        runtime,
        surface,
        renderer: software(),
        state: State::default(),
        parts: Parts::default(),
        around: Default::default(),
    };
    hud.show(tree);
    let slot = hud.state.slots.values_mut().next().expect("a card");
    slot.shown = Instant::now()
        .checked_sub(Duration::from_secs(5))
        .expect("past the fade");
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
    let (theme, ground) = if scheme.is_dark() {
        (iced::Theme::Dark, iced::Color::BLACK)
    } else {
        (iced::Theme::Light, iced::Color::WHITE)
    };
    view.as_widget().draw(
        &tree,
        &mut hud.renderer,
        &theme,
        &style,
        layout,
        iced::mouse::Cursor::Unavailable,
        &layout.bounds(),
    );
    let (width, height) = (size.width as u32, size.height as u32);
    let pixels = hud
        .renderer
        .screenshot(iced::Size::new(width, height), 1.0, ground);
    (pixels, hud.parts, width)
}

pub(crate) fn assert_next_card_accent(face: [u8; 3]) {
    use tessera_ui::hud::{Hud, HudNotice};
    let en = tessera_i18n::Localizer::with_locale("en");
    let notice = HudNotice::layout_card(tessera_core::layout::LayoutId::Tall, None, None, &en);
    let (pixels, parts, width) =
        paint_notice(&Hud::tree(&notice), tessera_ui::hud::HUD_SCHEME, "en");
    let picture = parts.of(PICTURE).expect("layout thumbnail");
    let pixels = pixels.as_chunks::<4>().0;
    let x = picture.x() as usize;
    let y = picture.y() as usize;
    let mut sample = (y..y + picture.height() as usize).flat_map(|y| {
        (x..x + picture.width() as usize).map(move |x| pixels[y * width as usize + x])
    });
    assert!(
        sample.any(|pixel| pixel[..3].iter().zip(face).all(|(a, b)| a.abs_diff(b) <= 2)),
        "the next layout thumbnail must paint {face:?}"
    );
}
/// The thumbnail draws the windows of its layout wherever the card stands in its window.
#[test]
fn the_thumbnail_draws_its_layout_inside_the_window_of_the_card() {
    use tessera_ui::hud::{Hud, HudNotice, NoticeAction};
    use tessera_ui::toolkit::component::TextRef;
    use tessera_ui::tray::TrayAction;
    use tessera_ui_test_support::conformance::hud::{
        PaintedHudContrast, assert_painted_hud_contrast, painted_label_pair,
    };
    let localizer = tessera_i18n::Localizer::with_locale("de");
    let layout = tessera_core::layout::LayoutId::Tall;
    let notice = HudNotice::layout_card(layout, Some("Arbeitsbereich"), Some(3), &localizer)
        .with_actions(
            NoticeAction {
                label: TextRef::verbatim("Öffnen"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &localizer,
        );
    let tree = Hud::tree(&notice);
    assert_painted_hud_contrast(|scheme, accent| {
        tessera_ui::plugin::notify_accent(Some(accent));
        let (pixels, parts, width) = paint_notice(&tree, scheme, "de");
        let picture = parts.of(PICTURE).expect("the thumbnail");
        let at = |x: usize, y: usize| {
            let i = 4 * (y * width as usize + x);
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let label = parts
            .texts
            .iter()
            .find(|(label, _)| label == "Öffnen")
            .expect("the drawn action")
            .1;
        let label = painted_label_pair(
            (label.y as usize..(label.y + label.height) as usize).flat_map(|y| {
                (label.x as usize..(label.x + label.width) as usize).map(move |x| at(x, y))
            }),
        );
        let x = picture.x() as usize;
        let y = (picture.y() as u32 + picture.height() / 2) as usize;
        let drawing = [at(x + picture.width() as usize / 4, y), at(x + 1, y)];
        PaintedHudContrast { label, drawing }
    });
    tessera_ui::plugin::notify_accent(None);
}

fn slot_window(state: &State) -> window::Id {
    let slot = state.slots.values().next().expect("a card");
    slot.window.expect("the card has a window")
}
