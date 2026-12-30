// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of the HUD: its size, its parts in order and its fade.

use tessera_ui::hud::HUD_CARD;

use super::*;

#[test]
fn progress_keeps_the_cancel_button_when_detail_appears() {
    use iced::advanced::widget::{Tree, tree};
    use std::rc::Rc;
    let mut card = view("Starting", None);
    card.labels.push("Cancel".into());
    let render = |card: &HudView| card_element(card, Duration::ZERO, |_| ());
    let mut widgets = Tree::new(render(&card));
    let marker = Rc::new(());
    let lines = widgets.children.last_mut().unwrap();
    lines.children.last_mut().unwrap().state = tree::State::new(Rc::clone(&marker));
    let before = card.accessibility(None);
    card.title = "One of two".into();
    card.detail = Some("Opening Mail".into());
    widgets.diff(render(&card));
    assert_eq!(Rc::strong_count(&marker), 2);
    let after = card.accessibility(None);
    assert_eq!(before.nodes[1], after.nodes[1]);
    assert_eq!(after.nodes[0].1.children(), &[before.nodes[1].0]);
}

/// Text that wraps into more lines than usual never takes the height of the last button.
#[test]
fn wide_letters_leave_every_button_its_height() {
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::renderer::Headless as _;
    use iced::advanced::widget::Tree;

    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display");
    let words = "WWWWW ".repeat(20);
    let mut card = view(&words, Some(&words));
    card.labels = vec!["Try again".into(), "Cancel".into()];
    let work = Rect::new(0, 0, 1280, 720).expect("rect");
    let rect = card_geometry(&card, work).expect("the card fits");
    let mut element: Element<'_, ()> = card_element(&card, Duration::ZERO, |_| ());
    let mut tree = Tree::new(&element);
    let size = Size::new(rect.width() as f32, rect.height() as f32);
    let node = element.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, size),
    );
    let layout = Layout::new(&node);
    for button in layout.child(0).children().skip(1) {
        let bounds = button.bounds();
        let full = HUD_BUTTON.height as f32;
        assert!((bounds.height - full).abs() < 0.5, "{bounds:?} in {size:?}");
        assert!(
            bounds.width < size.width / 4.0,
            "as wide as its label: {bounds:?}"
        );
    }
}

pub(super) fn view(title: &str, detail: Option<&str>) -> HudView {
    HudView {
        labels: vec![],
        speak: true,
        reduced_motion: false,
        press: Default::default(),
        said: format!("Tessera: {title}\n{}", detail.unwrap_or_default()),
        title: title.to_string(),
        sign: None,
        sign_picture: None,
        scale: 1.0,
        direction: tessera_i18n::TextDirection::Ltr,
        detail: detail.map(str::to_string),
        thumbnail: None,
        comparison: None,
        card: HUD_CARD,
    }
}

pub(super) fn picture() -> Miniature {
    Miniature {
        layout: tessera_core::layout::LayoutId::Tall,
        tiled: Vec::new(),
        floating: Vec::new(),
        hidden: 0,
        picture_aspect: None,
    }
}

/// The thumbnail leads the card and the lines follow it, in the order of the core's HUD tree.
#[test]
fn the_thumbnail_stands_before_the_lines() {
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::renderer::Headless as _;
    use iced::advanced::widget::Tree;

    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display");
    let view = HudView {
        thumbnail: Some(picture()),
        ..view("Main on left", Some("Work"))
    };
    let mut card: Element<'_, ()> = card_element(&view, Duration::from_secs(1), |_| ());
    let mut tree = Tree::new(&card);
    let node = card.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 120.0)),
    );
    let content = Layout::new(&node).child(0);
    let [first, second]: [_; 2] = content
        .children()
        .map(|part| part.bounds())
        .collect::<Vec<_>>()
        .try_into()
        .expect("the thumbnail and the lines");
    assert_eq!(first.width, HUD_CARD.thumbnail_width as f32, "{first:?}");
    assert!(first.x < second.x, "{first:?} before {second:?}");
}

/// The card fades in frame by frame on the core timeline and then holds fully opaque.
#[test]
fn the_card_fades_in_on_the_core_timeline() {
    let frame = Duration::from_millis(16);
    let mut reference = HudTimeline::new(HUD_CARD, Duration::from_secs(60));
    reference.trigger();
    for step in 0..=HUD_CARD.fade_in_ms / 16 + 4 {
        let shown = f64::from(card_alpha(&view("Layout", None), frame * step));
        assert!(
            (shown - reference.opacity()).abs() <= 1.0 / 255.0,
            "frame {step}: the card shows {shown}, the core timeline {}",
            reference.opacity()
        );
        reference.advance(frame);
    }
    assert_eq!(
        card_alpha(&view("Layout", None), Duration::from_secs(30)),
        1.0
    );
}

/// The card sits inside the work area the session hands it, and the core's
/// refusal to fit is carried through as `None`.
#[test]
fn card_geometry_stays_inside_the_work_area() {
    let work = Rect::new(0, 0, 800, 600).expect("rect");
    let rect = card_geometry(&view("Layout one", Some("Desk · 2 windows")), work)
        .expect("the card fits an 800×600 work area");
    assert!(
        rect.x() >= 0 && rect.y() >= 0,
        "the card starts inside the work area"
    );
    assert!(
        i64::from(rect.x()) + i64::from(rect.width()) <= 800
            && i64::from(rect.y()) + i64::from(rect.height()) <= 600,
        "the card ends inside the work area"
    );
    assert!(
        card_geometry(
            &view("Layout one", None),
            Rect::new(0, 0, 2, 2).expect("rect")
        )
        .is_none(),
        "a 2×2 corner fits no card"
    );
}

/// The second line makes the card taller than the title alone.
#[test]
fn card_geometry_grows_for_the_detail_line() {
    let work = Rect::new(0, 0, 800, 600).expect("rect");
    let title_only = card_geometry(&view("Layout one", None), work).expect("fits");
    let with_detail =
        card_geometry(&view("Layout one", Some("Desk · 2 windows")), work).expect("fits");
    assert!(
        with_detail.height() > title_only.height(),
        "the detail line stacks below the title"
    );
}
#[test]
fn swap_card_uses_both_prepared_pictures_and_accessible_descriptions() {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
    use tessera_ui::preview::artwork::PreparedSwap;
    use tessera_ui::toolkit::hud::HudParts;
    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    let tree = Hud::tree(&notice);
    let parts = HudParts::of(&tree).unwrap().comparison.unwrap();
    let en = Localizer::with_locale("en");
    let frames = PreparedSwap::for_hud(
        parts.now.miniature.as_ref().unwrap(),
        parts.suggested.miniature.as_ref().unwrap(),
        &DrawnValues::DEFAULT,
        (120, 75),
        true,
        false,
    )
    .unwrap();
    assert_ne!(
        frames.at(4900)[0].pixels.rgba,
        frames.at(4900)[1].pixels.rgba
    );
    assert_ne!(
        frames.at(600)[0].pixels.rgba,
        frames.at(4900)[0].pixels.rgba
    );
    assert_ne!(
        frames.at(1600)[1].pixels.rgba,
        frames.at(4900)[1].pixels.rgba
    );
    let frames = frames
        .map(|frame| {
            let image = frame.pixels;
            Some(image::Handle::from_rgba(
                image.width.try_into().ok()?,
                image.height.try_into().ok()?,
                image.rgba,
            ))
        })
        .unwrap();
    let mut card = view("Swap offer", None);
    card.comparison = Some(crate::shell::HudComparison {
        frames: Some(std::sync::Arc::new(frames)),
        captions: ["Now".into(), "Suggested".into()],
        names: ["Current".into(), "Alternative".into()],
        descriptions: [parts.now, parts.suggested]
            .map(|part| part.accessible_name.as_ref().unwrap().resolve(&en)),
        source: None,
    });
    let work = Rect::new(0, 0, 430, 900).unwrap();
    let rect = card_geometry(&card, work).unwrap();
    assert_eq!(rect.width(), 406);
    let tree = card.accessibility(Some(rect));
    let images: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == accesskit::Role::Image)
        .collect();
    assert_eq!(images.len(), 2);
    assert_ne!(images[0].1.label(), images[1].1.label());
    assert_ne!(images[0].1.bounds(), images[1].1.bounds());
    use iced::advanced::renderer::{Headless as _, Style};
    use iced::advanced::widget::Tree;
    use iced::advanced::{Layout, layout, mouse};
    let size = Size::new(rect.width() as f32, rect.height() as f32);
    let render = |age| {
        let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let mut element: iced::Element<'_, ()> = card_element(&card, age, |_| ());
        let mut state = Tree::new(&element);
        let node = element.as_widget_mut().layout(
            &mut state,
            &renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        let theme = iced::Theme::Dark;
        element.as_widget().draw(
            &state,
            &mut renderer,
            &theme,
            &Style {
                text_color: theme.palette().text,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &iced::Rectangle::with_size(size),
        );
        renderer.screenshot(
            iced::Size::new(rect.width(), rect.height()),
            1.0,
            iced::Color::TRANSPARENT,
        )
    };
    let at = |pixels: &[u8], side: usize| {
        let x0 = if side == 0 {
            32
        } else {
            rect.width() - 32 - 100
        };
        let y0 = tessera_ui::hud::SWAP_CARD_PADDING_TOP
            + measure(
                &card.title,
                card.card.title_font_size,
                card.card.title_font_weight,
                rect.width() - 64,
            )
            .height
            + card.card.spacing;
        (0..50)
            .flat_map(|y| (0..100).map(move |x| ((y0 + y) * rect.width() + x0 + x) as usize * 4))
            .map(|offset| pixels[offset..offset + 4].to_vec())
            .collect::<Vec<_>>()
    };
    let current = render(Duration::from_millis(600));
    let moving = render(Duration::from_millis(1600));
    let settled = render(Duration::from_millis(4900));
    assert_ne!(at(&current, 0), at(&settled, 0));
    assert_ne!(at(&moving, 1), at(&settled, 1));
    assert_ne!(at(&settled, 0), at(&settled, 1));
    let mut long_names = card.clone();
    long_names.comparison.as_mut().unwrap().names = [
        "A very long current layout name that wraps onto multiple lines".into(),
        "A very long suggested layout name that wraps onto multiple lines".into(),
    ];
    let long_rect = card_geometry(&long_names, work).unwrap();
    assert!(long_rect.height() > rect.height());
    assert!(long_rect.height() <= work.height());
}

/// What a window lays out: its texts, its named parts and where its content scrolls.
#[derive(Default)]
pub(crate) struct Parts {
    pub(crate) texts: Vec<(String, iced::Rectangle)>,
    named: Vec<(iced::widget::Id, iced::Rectangle)>,
    pub(crate) scroll: Option<iced::Rectangle>,
}

impl Parts {
    pub(crate) fn of(&self, name: &'static str) -> Option<Rect> {
        let (_, at) = self
            .named
            .iter()
            .find(|(id, _)| *id == iced::widget::Id::new(name))?;
        Rect::new(at.x as i32, at.y as i32, at.width as u32, at.height as u32)
    }
}

impl iced::advanced::widget::Operation for Parts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }
    fn container(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle) {
        self.named.extend(id.cloned().map(|id| (id, bounds)));
    }
    fn text(&mut self, _: Option<&iced::widget::Id>, bounds: iced::Rectangle, text: &str) {
        self.texts.push((text.to_owned(), bounds));
    }
    fn scrollable(
        &mut self,
        _: Option<&iced::widget::Id>,
        bounds: iced::Rectangle,
        _: iced::Rectangle,
        _: iced::Vector,
        _: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.scroll = Some(bounds);
    }
}
