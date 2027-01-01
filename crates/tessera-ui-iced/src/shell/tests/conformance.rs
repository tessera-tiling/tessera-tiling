// SPDX-License-Identifier: GPL-3.0-or-later
//! The card window of the shell keeps the shared rules of a HUD.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::Headless as _;
use tessera_ui::toolkit::component::{Level, Symbol, Tree};
use tessera_ui_test_support::conformance::hud::{DrawnBadge, painted_label_pair};
use tessera_ui_test_support::conformance::{
    RealizedHud, RealizedOffer, assert_hud_conforms, assert_swap_offer_conforms,
};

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
pub(super) fn parts(
    state: &State,
    window: window::Id,
    renderer: &iced::Renderer,
    size: iced::Size,
) -> Parts {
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

pub(super) fn software() -> iced::Renderer {
    iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display")
}

impl Realized {
    fn new(locale: &str) -> Self {
        let (runtime, surface) = super::hud_of_the_shell_in(Duration::from_secs(8), locale);
        Self {
            runtime,
            surface,
            renderer: software(),
            state: State::default(),
            parts: Parts::default(),
            around: Default::default(),
        }
    }

    fn slot(&self) -> &Slot {
        self.state.slots.values().next().expect("a card shows")
    }

    /// The pixels of the whole card over a desktop of `scheme`, and their width.
    fn paint(&mut self, scheme: tessera_ui::ColorScheme) -> (Vec<u8>, u32) {
        let slot = self.state.slots.values_mut().next().expect("a card");
        slot.shown = Instant::now()
            .checked_sub(Duration::from_secs(5))
            .expect("past the fade");
        let (_, size) = card_window::frame(slot).expect("fits");
        let mut view = view(&self.state, slot_window(&self.state));
        let mut tree = iced::advanced::widget::Tree::new(&view);
        let limits = layout::Limits::new(iced::Size::ZERO, size);
        let node = view
            .as_widget_mut()
            .layout(&mut tree, &self.renderer, &limits);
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
            &mut self.renderer,
            &theme,
            &style,
            layout,
            iced::mouse::Cursor::Unavailable,
            &layout.bounds(),
        );
        let (width, height) = (size.width as u32, size.height as u32);
        let pixels = self
            .renderer
            .screenshot(iced::Size::new(width, height), 1.0, ground);
        (pixels, width)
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
        let _ = update(&mut self.state, Message::Tick, &self.runtime.shared);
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

impl RealizedOffer for Realized {
    fn show_in(&mut self, area: Rect, tree: &Tree) {
        self.surface.place_within(area);
        RealizedHud::show(self, tree);
    }
    fn whole_texts(&self) -> Vec<String> {
        let card = self.parts.of(CARD).expect("the card in its own window");
        let (right, bottom) = (
            card.x() as f32 + card.width() as f32,
            card.y() as f32 + card.height() as f32,
        );
        let texts = self.parts.texts.iter();
        texts
            .filter(|(_, at)| at.x + at.width <= right && at.y + at.height <= bottom)
            .map(|(text, _)| text.clone())
            .collect()
    }
    fn spoken(&self) -> String {
        self.accessible_text()
    }
    fn picture_names(&self) -> Vec<String> {
        let nodes = self.slot().view.accessibility(None).nodes;
        nodes
            .iter()
            .filter(|(_, node)| node.role() == accesskit::Role::Image)
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect()
    }
    fn card_and_button(&self, label: &str) -> (Rect, Rect) {
        let card = self.parts.of(CARD).expect("the card in its own window");
        let (_, at) = self
            .parts
            .texts
            .iter()
            .find(|(text, _)| text == label)
            .expect("the label of the button");
        // The label fills the height of its button and stands between its side paddings.
        let padding = tessera_ui::hud::HUD_BUTTON.padding;
        let button = Rect::new(
            at.x as i32 - padding as i32,
            at.y as i32,
            at.width as u32 + 2 * padding,
            at.height as u32,
        );
        (card, button.expect("a button has a size"))
    }
    fn painted(&mut self, desktop: tessera_ui::ColorScheme, texts: &[String]) -> Vec<[[u8; 3]; 2]> {
        let (pixels, width) = self.paint(desktop);
        let pixels = pixels.as_chunks::<4>().0;
        let sample = |text: &String| {
            let drawn = self.parts.texts.iter().find(|(drawn, _)| drawn == text);
            let at = drawn.expect("the drawn text").1;
            painted_label_pair((at.y as usize..(at.y + at.height) as usize).flat_map(|y| {
                (at.x as usize..(at.x + at.width) as usize).map(move |x| {
                    let [r, g, b, _] = pixels[y * width as usize + x];
                    [r, g, b]
                })
            }))
        };
        texts.iter().map(sample).collect()
    }
    fn close(&mut self) {
        self.surface.destroy();
    }
}

#[test]
fn the_card_window_conforms() {
    assert_hud_conforms(
        &mut Realized::new("de"),
        &tessera_i18n::Localizer::with_locale("de"),
    );
}

#[test]
fn swap_offer_provider_shows_the_whole_offer_in_every_language() {
    assert_swap_offer_conforms(Realized::new);
}

/// Waits for the pictures the worker of the card prepares and hands them back for the next tick.
/// Tells whether any were asked for.
fn finish_pictures(state: &State) -> bool {
    let slot = state.slots.values().next().expect("a card shows");
    let comparison = slot.view.comparison.as_ref().expect("an offer");
    let source = comparison.source.as_ref().expect("the pictures");
    let taken = source.pending.lock().unwrap().take();
    let Some(receiver) = taken else {
        return false;
    };
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("preview worker finished");
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(result).unwrap();
    *source.pending.lock().unwrap() = Some(receiver);
    true
}

/// The card plays the two passes from the frames it holds: no tick prepares a picture again, and
/// the same offer shown anew retires them.
#[test]
fn swap_offer_provider_plays_prepared_frames_and_replays() {
    let mut hud = Realized::new("en");
    let tree = {
        use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(tessera_core::layout::LayoutId::Tall),
            HudPictureSource::BuiltIn(tessera_core::layout::LayoutId::Grid),
        ));
        Hud::tree(&notice)
    };
    fn pending(hud: &Realized) -> bool {
        let comparison = hud.slot().view.comparison.as_ref().expect("an offer");
        let source = comparison.source.as_ref().expect("the pictures");
        source.pending.lock().unwrap().is_some()
    }
    // The window tells its scale after it opened, which prepares the pictures once more.
    let shown = |hud: &mut Realized| {
        RealizedHud::show(hud, &tree);
        let deadline = Instant::now() + Duration::from_secs(5);
        while finish_pictures(&hud.state) {
            assert!(Instant::now() < deadline, "the pictures never arrived");
            let _ = update(&mut hud.state, Message::Tick, &hud.runtime.shared);
        }
    };
    let held = |hud: &Realized| {
        let comparison = hud.slot().view.comparison.as_ref().expect("an offer");
        Arc::clone(comparison.frames.as_ref().expect("prepared frames"))
    };
    shown(&mut hud);
    let first = held(&hud);
    for elapsed in [600, 2_450, 3_050, 4_900, 6_000] {
        let _ = update(&mut hud.state, Message::Tick, &hud.runtime.shared);
        assert!(
            !pending(&hud),
            "the tick at {elapsed} ms asked for pictures"
        );
        assert!(Arc::ptr_eq(&first, &held(&hud)), "frames at {elapsed} ms");
    }
    shown(&mut hud);
    assert!(
        !Arc::ptr_eq(&first, &held(&hud)),
        "the old frames are retired"
    );
}

/// The card of a swap offer, after the turn that shows it.
fn shown_swap() -> (crate::IcedRuntime, Box<dyn tessera_ui::HudSurface>, State) {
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
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    (runtime, surface, state)
}

/// The width and the pixels of the first picture the card shows. Every preparation gives its
/// handles new ids, so two handles differ even when their pictures do not.
fn first_picture(state: &State) -> (u32, Vec<u8>) {
    let slot = state.slots.values().next().expect("a card shows");
    let comparison = slot.view.comparison.as_ref().expect("an offer");
    let frames = comparison.frames.as_ref().expect("prepared frames");
    let iced::widget::image::Handle::Rgba { width, pixels, .. } = &frames.at(0)[0] else {
        panic!("prepared pixels")
    };
    (*width, pixels.to_vec())
}

/// The card shows other pixels than `before`, in the width the core gives its work area.
fn assert_refitted(state: &State, before: &(u32, Vec<u8>)) {
    let slot = state.slots.values().next().expect("a card shows");
    let area = slot.area.expect("a work area");
    let room = tessera_ui::hud::fit_swap_card(&slot.view.card, area, None).text_room;
    let (width, pixels) = first_picture(state);
    assert_eq!(Some(width), tessera_ui::hud::swap_picture_width(room));
    assert_ne!(width, before.0, "the narrower card has narrower pictures");
    assert!(pixels != before.1, "the picture is painted again");
}

#[test]
fn swap_pictures_change_when_the_work_area_narrows() {
    let (runtime, surface, mut state) = shown_swap();
    let before = first_picture(&state);
    surface.place_within(Rect::new(0, 0, 430, 900).unwrap());
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    // A worker that ended within that turn left nothing to wait for: its pictures show already.
    let _ = finish_pictures(&state);
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    assert_refitted(&state, &before);
}

/// The worker of a narrower card may end before or after its turn looks for the pictures.
#[rstest::rstest]
#[case::before_the_turn_looks(true)]
#[case::after_the_turn_looks(false)]
fn narrowed_swap_pictures_arrive_in_either_order(#[case] worker_first: bool) {
    let (runtime, surface, mut state) = shown_swap();
    let before = first_picture(&state);
    surface.place_within(Rect::new(0, 0, 430, 900).unwrap());
    for queued in runtime.shared.take_queue() {
        if let Queued::Cmd(command) = queued {
            let _ = apply(&mut state, command);
        }
    }
    let slot = state.slots.values().next().expect("a card shows");
    let source = slot.view.comparison.as_ref().unwrap().source.clone();
    let pending = source.expect("the pictures").pending;
    if worker_first {
        assert!(finish_pictures(&state), "the narrower card asks");
        let _ = update(&mut state, Message::Tick, &runtime.shared);
    } else {
        let (_unfinished, receiver) = std::sync::mpsc::channel();
        let worker = pending.lock().unwrap().replace(receiver);
        let _ = update(&mut state, Message::Tick, &runtime.shared);
        assert!(first_picture(&state) == before, "the old picture stays");
        *pending.lock().unwrap() = worker;
        assert!(finish_pictures(&state), "the narrower card asks");
        let _ = update(&mut state, Message::Tick, &runtime.shared);
    }
    assert!(pending.lock().unwrap().is_none(), "the turn took them");
    assert_refitted(&state, &before);
}

fn pending_swap() -> (
    crate::IcedRuntime,
    Box<dyn tessera_ui::HudSurface>,
    State,
    super::super::SwapSource,
    Option<tessera_ui::preview::artwork::PreparedSwap<iced::widget::image::Handle>>,
) {
    let (runtime, surface, mut state) = shown_swap();
    surface.place_within(Rect::new(0, 0, 430, 900).unwrap());
    let _ = update(&mut state, Message::Tick, &runtime.shared);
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
        .clone()
        .unwrap();
    state.slots.values().next().unwrap().regenerate();
    let receiver = source.pending.lock().unwrap().take().unwrap();
    let frames = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("preview worker finished");
    (runtime, surface, state, source, frames)
}

#[test]
fn late_swap_frames_do_not_replace_a_new_card() {
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, surface, mut state, source, frames) = pending_swap();
    let (sender, receiver) = std::sync::mpsc::channel();
    *source.pending.lock().unwrap() = Some(receiver);
    surface.show(&Hud::tree(&HudNotice::told(Level::Info, "Replacement")));
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    sender.send(frames).unwrap();
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    let slot = state.slots.values().next().unwrap();
    assert_eq!(slot.view.title, "Replacement");
    assert!(slot.view.comparison.is_none());
}

#[test]
fn late_swap_frames_do_not_reopen_an_expired_card() {
    let (runtime, surface, mut state, source, frames) = pending_swap();
    let (sender, receiver) = std::sync::mpsc::channel();
    *source.pending.lock().unwrap() = Some(receiver);
    surface.set_timeout(Duration::ZERO);
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    assert!(state.slots.is_empty());
    sender.send(frames).unwrap();
    let _ = update(&mut state, Message::Tick, &runtime.shared);
    assert!(state.slots.is_empty());
}
#[test]
fn scale_change_keeps_the_previous_picture_until_new_frames_arrive() {
    let (runtime, _surface, mut state, source, _) = pending_swap();
    let slot = state.slots.values().next().unwrap();
    let room = tessera_ui::hud::fit_swap_card(&slot.view.card, slot.area.unwrap(), None).text_room;
    let expected_width = 2 * tessera_ui::hud::swap_picture_width(room).unwrap();
    let window = slot.window.unwrap();
    let before = slot
        .view
        .comparison
        .as_ref()
        .unwrap()
        .frames
        .as_ref()
        .unwrap()
        .at(0)[0]
        .clone();
    let _ = update(&mut state, Message::Rescaled(window, 2.0), &runtime.shared);
    let comparison = state
        .slots
        .values()
        .next()
        .unwrap()
        .view
        .comparison
        .as_ref()
        .unwrap();
    assert_eq!(comparison.frames.as_ref().unwrap().at(0)[0], before);
    let receiver = source
        .pending
        .lock()
        .unwrap()
        .take()
        .expect("scale starts a preview worker");
    let frames = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("preview worker finished");
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(frames).unwrap();
    *source.pending.lock().unwrap() = Some(receiver);
    let _ = update(&mut state, Message::Tick, &runtime.shared);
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
    let iced::widget::image::Handle::Rgba { width, .. } = after else {
        panic!("prepared pixels")
    };
    assert_eq!(*width, expected_width);
}
#[test]
fn theme_change_refreshes_pictures_in_the_hud_scheme() {
    let (runtime, _surface, mut state, source, _) = pending_swap();
    let slot = state.slots.values().next().unwrap();
    let room = tessera_ui::hud::fit_swap_card(&slot.view.card, slot.area.unwrap(), None).text_room;
    let width = tessera_ui::hud::swap_picture_width(room).unwrap();
    let height = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
    let expected = tessera_ui::preview::artwork::PreparedSwap::for_hud(
        &source.pictures[0],
        &source.pictures[1],
        &source.drawn,
        (width, height),
        tessera_ui::hud::HUD_SCHEME.is_dark(),
        source.reduced_motion,
    )
    .unwrap();
    let _ = update(&mut state, Message::Dark(false), &runtime.shared);
    let receiver = source
        .pending
        .lock()
        .unwrap()
        .take()
        .expect("theme starts a preview worker");
    let frames = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("preview worker finished")
        .unwrap();
    let iced::widget::image::Handle::Rgba { pixels, .. } = &frames.at(0)[0] else {
        panic!("prepared pixels")
    };
    assert_eq!(pixels.as_ref(), expected.at(0)[0].pixels.rgba.as_slice());
}

/// The room of the window lies outside the card: the card stands where the core fits it.
#[test]
fn the_card_keeps_its_place_on_the_screen() {
    use tessera_ui::hud::{Hud, HudNotice};
    let (runtime, surface) = hud_of_the_shell(Duration::from_secs(8));
    surface.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    let _ = update(&mut state, Message::Tick, &runtime.shared);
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
    let _ = update(&mut state, Message::Tick, &runtime.shared);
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
    let task = update(&mut state, Message::Tick, &runtime.shared);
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
    let (pixels, width) = hud.paint(scheme);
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
        PaintedHudContrast, assert_painted_hud_contrast,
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
