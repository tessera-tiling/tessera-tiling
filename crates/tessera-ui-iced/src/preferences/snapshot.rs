// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window drawn off-screen with iced's own tiny-skia renderer: no display, no
//! window. The pixels are what the live window paints for the same items and scheme.
use iced::advanced::renderer::{Headless as _, Style};
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, layout, mouse};
use iced::{Pixels, Rectangle, Size};

use super::*;
use crate::surface_draw::theme;

mod agents;
mod level_ring;
mod picture_place;
mod whole_texts;

/// The RGBA pixels of `items` in a window `size` big.
pub(crate) fn render(items: &[Item], size: (u32, u32), dark: bool) -> Vec<u8> {
    render_focus(items, size, dark, None)
}

pub(crate) fn render_focus(
    items: &[Item],
    size: (u32, u32),
    dark: bool,
    focus: Option<&NodeId>,
) -> Vec<u8> {
    render_scaled(items, size, dark, focus, 1)
}

fn render_scaled(
    items: &[Item],
    size: (u32, u32),
    dark: bool,
    focus: Option<&NodeId>,
    scale: u32,
) -> Vec<u8> {
    render_scaled_on(
        items,
        size,
        dark,
        focus,
        scale,
        None,
        std::time::Duration::ZERO,
    )
}

fn render_scaled_on(
    items: &[Item],
    size: (u32, u32),
    dark: bool,
    focus: Option<&NodeId>,
    scale: u32,
    background: Option<iced::Color>,
    elapsed: std::time::Duration,
) -> Vec<u8> {
    for item in items {
        if let crate::surface_draw::Widget::Picture(picture) = &item.widget {
            picture.prepare_for_snapshot(dark, item.frame.2, item.frame.3, scale as f32, elapsed);
        }
    }
    let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia draws without a display");
    let theme = theme(dark);
    let bounds = Size::new(size.0 as f32, size.1 as f32);
    let mut drawn: iced::Element<'_, _> = iced::widget::themer(
        Some(theme.clone()),
        crate::surface_draw::element_at_scale(items, dark, None, focus, scale as f32),
    )
    .into();
    let mut tree = Tree::new(&drawn);
    let node = drawn.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, bounds),
    );
    // A widget learns its status from the redraw event, as the live window sends it before
    // drawing; without it every button and toggler draws as disabled.
    let mut messages = Vec::new();
    drawn.as_widget_mut().update(
        &mut tree,
        &iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut iced::advanced::clipboard::Null,
        &mut iced::advanced::Shell::new(&mut messages),
        &Rectangle::with_size(bounds),
    );
    let palette = theme.palette();
    drawn.as_widget().draw(
        &tree,
        &mut renderer,
        &theme,
        &Style {
            text_color: palette.text,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(bounds),
    );
    renderer.screenshot(
        iced::Size::new(size.0 * scale, size.1 * scale),
        scale as f32,
        background.unwrap_or(palette.background),
    )
}

#[derive(Default)]
struct IcedArtwork {
    case: Option<tessera_ui_test_support::conformance::ArtworkCase>,
    store: crate::mirror::MirrorStore,
    peer: Option<crate::mirror::IcedPeer>,
    panes: crate::shell::Panes,
    elapsed: std::time::Duration,
}

impl tessera_ui_test_support::conformance::RealizedStillArtwork for IcedArtwork {
    fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
        use tessera_ui::toolkit::peers::Peer;
        if self
            .case
            .as_ref()
            .is_some_and(|old| old.node.id != case.node.id)
            && let Some(mut peer) = self.peer.take()
        {
            peer.remove();
        }
        match &mut self.peer {
            Some(peer) => peer.update(&case.node),
            None => self.peer = Some(crate::mirror::IcedPeer::new(&case.node, &self.store)),
        }
        let mut items = crate::surface_draw::plan(&self.store, case.node.id.surface());
        crate::surface_draw::picture_motion(
            &mut items,
            case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal,
        );
        self.panes.test_show(
            iced::Size::new(case.size.0 as f32, case.size.1 as f32),
            case.dark,
            items,
        );
        self.elapsed = std::time::Duration::ZERO;
        self.case = Some(case.clone());
    }

    fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
        let case = self.case.as_ref().unwrap();
        let mut pixels = render_scaled_on(
            self.panes.test_items(),
            case.size,
            case.dark,
            None,
            case.scale,
            Some(iced::Color::TRANSPARENT),
            self.elapsed,
        );
        // tiny-skia returns premultiplied pixels; the shared comparator expects straight alpha.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            for channel in &mut pixel[..3] {
                if let Some(value) = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha) {
                    *channel = value.min(255) as u8;
                }
            }
        }
        tessera_ui::thumbnail::Thumbnail {
            width: (case.size.0 * case.scale) as usize,
            height: (case.size.1 * case.scale) as usize,
            rgba: pixels,
        }
    }

    fn decoration_exposed(&self) -> bool {
        let items = self.panes.test_items();
        let tree = crate::a11y::tree(items, "", false, None);
        let id = crate::a11y::node_id(&self.case.as_ref().unwrap().node.id);
        tree.nodes.iter().any(|(node, _)| *node == id) || items.iter().any(crate::a11y::focusable)
    }

    fn close(&mut self) {
        self.panes.test_close();
        if let Some(mut peer) = self.peer.take() {
            use tessera_ui::toolkit::peers::Peer;
            peer.remove();
        }
        self.case = None;
    }
}

#[test]
fn iced_still_artwork_1x() {
    tessera_ui_test_support::conformance::assert_still_artwork_at_scale(
        &mut IcedArtwork::default(),
        1,
    );
}

#[test]
fn iced_still_artwork_2x() {
    tessera_ui_test_support::conformance::assert_still_artwork_at_scale(
        &mut IcedArtwork::default(),
        2,
    );
}

impl tessera_ui_test_support::conformance::RealizedArtwork for IcedArtwork {
    fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
        tessera_ui_test_support::conformance::RealizedStillArtwork::show(self, case);
    }
    fn advance(&mut self, elapsed_ms: u32) {
        self.elapsed = std::time::Duration::from_millis(u64::from(elapsed_ms));
    }
    fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
        tessera_ui_test_support::conformance::RealizedStillArtwork::capture(self)
    }
    fn decoration_exposed(&self) -> bool {
        tessera_ui_test_support::conformance::RealizedStillArtwork::decoration_exposed(self)
    }
    fn close(&mut self) {
        tessera_ui_test_support::conformance::RealizedStillArtwork::close(self);
    }
}

#[test]
fn iced_artwork_without_smil_or_native_paths() {
    tessera_ui_test_support::conformance::assert_artwork_conforms(&mut IcedArtwork::default());
}

#[test]
fn iced_still_artwork_rejects_shifted_output() {
    use tessera_ui_test_support::conformance::{
        RealizedStillArtwork, assert_still_artwork_at_scale,
    };

    struct Shifted(IcedArtwork);
    impl RealizedStillArtwork for Shifted {
        fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
            self.0.show(case);
            self.0.panes.test_shift(2);
        }
        fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
            self.0.capture()
        }
        fn decoration_exposed(&self) -> bool {
            self.0.decoration_exposed()
        }
        fn close(&mut self) {
            self.0.close();
        }
    }
    let error = std::panic::catch_unwind(|| {
        assert_still_artwork_at_scale(&mut Shifted(IcedArtwork::default()), 1)
    })
    .expect_err("the shifted artwork must fail");
    let message = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        message.contains("artwork pixel"),
        "unexpected failure: {message}"
    );
}

/// Writes `pixels` as the PAM file `name` in `$TESSERA_ICED_SNAPSHOT_DIR`, when it is set.
fn save(name: &str, pixels: &[u8], size: (u32, u32)) {
    let Some(out) = std::env::var_os("TESSERA_ICED_SNAPSHOT_DIR") else {
        return;
    };
    let mut file = format!(
        "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
        size.0, size.1
    )
    .into_bytes();
    file.extend_from_slice(pixels);
    std::fs::write(std::path::Path::new(&out).join(format!("{name}.pam")), file)
        .expect("the snapshot is written");
}

/// Every section in light and dark, written as PAM files to `$TESSERA_ICED_SNAPSHOT_DIR`
/// when it is set: the reviewer compares them with the prototype's iced preset.
#[test]
fn every_section_draws_off_screen() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    for dark in [false, true] {
        host.set_dark(dark);
        for section in host.sections() {
            host.open(section);
            let size = host.size;
            let pixels = render(&sink.borrow(), size, dark);
            assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
            let scheme = if dark { "dark" } else { "light" };
            save(&format!("{section:?}-{scheme}"), &pixels, size);
        }
    }
}

#[test]
fn iced_picture_matches_neutral_clips_and_gradients() {
    use crate::mirror::{IcedPeer, MirrorStore};
    use crate::surface_draw::plan;
    use tessera_ui::preferences::pages::previews::layout_preview;
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::peers::Peer;
    let node = layout_preview(
        &NodeId::root(Surface::Preferences),
        "art",
        tessera_core::layout::LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 160,
            height: 100,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let store = MirrorStore::new();
    IcedPeer::new(&node, &store).update(&node);
    let items = plan(&store, Surface::Preferences);
    let expected = node
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size: (160.0, 100.0),
            playback: Playback::Still,
        })
        .unwrap()
        .raster(320, 200)
        .unwrap();
    let actual = render(&items, (160, 100), false);
    let mut matched = 0;
    for y in (5..95).step_by(4) {
        for x in (5..155).step_by(4) {
            let expected = &expected.rgba[((y * 2 * 320 + x * 2) * 4)..][..4];
            let actual = &actual[((y * 160 + x) * 4)..][..4];
            if expected[3] == 255
                && expected[..3]
                    .iter()
                    .zip(actual)
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
            {
                matched += 1;
            }
        }
    }
    assert!(
        matched > 100,
        "iced must show the neutral pane pixels, got {matched} matches"
    );
}

#[test]
fn iced_animation_samples_and_reduced_motion_match_the_neutral_scene() {
    use crate::picture::Picture;
    use tessera_ui::preferences::pages::previews::sample_preview;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::Rect;
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "animated",
        tessera_core::layout::LayoutId::Tall,
        &DrawnValues::DEFAULT,
        None,
        5,
        Some(tessera_core::layout::LayoutOptions::default()),
    );
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 160,
            height: 100,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut picture = Picture::new(&node);
    picture.set_reduced_motion(false);
    assert!(
        picture
            .image_at(false, 160, 100, std::time::Duration::ZERO)
            .is_none(),
        "drawing before preparation must not rasterize a frame"
    );
    picture.prepare_for_snapshot(false, 160, 100, 1.0, std::time::Duration::ZERO);
    let draw = |handle| {
        let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            Pixels(16.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let mut image: iced::Element<'_, ()> =
            iced::widget::image(handle).width(160).height(100).into();
        let mut tree = Tree::new(&image);
        let size = Size::new(160.0, 100.0);
        let node = image.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        let theme = theme(false);
        image.as_widget().draw(
            &tree,
            &mut renderer,
            &theme,
            &Style {
                text_color: theme.palette().text,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(size),
        );
        renderer.screenshot(iced::Size::new(160, 100), 1.0, theme.palette().background)
    };
    let first = draw(
        picture
            .image_at(false, 160, 100, std::time::Duration::ZERO)
            .unwrap(),
    );
    let frame = node
        .picture_artwork(tessera_ui::preview::artwork::PictureContext {
            dark: false,
            high_contrast: false,
            size: (160.0, 100.0),
            playback: tessera_ui::preview::artwork::Playback::At(0),
        })
        .unwrap();
    assert!(frame.loop_ms > 0);
    // The picture opens on its still, every window in place, and the loop goes on from there.
    let at = |ms: u32| std::time::Duration::from_millis(u64::from(ms));
    let next_loop = at(frame.loop_ms + frame.frame_ms);
    picture.prepare_for_snapshot(false, 160, 100, 1.0, next_loop);
    let repeated = draw(picture.image_at(false, 160, 100, next_loop).unwrap());
    assert_eq!(first, repeated, "the next loop comes back to the still");
    // 1.5 s into a loop two windows have arrived.
    let arrivals = at(2 * frame.loop_ms - frame.duration_ms + 1_500);
    picture.prepare_for_snapshot(false, 160, 100, 1.0, arrivals);
    let arriving = draw(picture.image_at(false, 160, 100, arrivals).unwrap());
    assert_ne!(
        first, arriving,
        "the rendered frame changes during playback"
    );
    picture.set_reduced_motion(true);
    picture.prepare_for_snapshot(false, 160, 100, 1.0, std::time::Duration::ZERO);
    let reduced = draw(
        picture
            .image_at(false, 160, 100, std::time::Duration::ZERO)
            .unwrap(),
    );
    assert_eq!(reduced, first, "reduced motion stays on the still");
    picture.prepare_for_snapshot(false, 160, 100, 1.0, arrivals);
    let later = draw(picture.image_at(false, 160, 100, arrivals).unwrap());
    assert_eq!(later, first, "a later frame is the same still");
    let hidden = Picture::new(&node);
    hidden.cancel();
    hidden.prepare_for_snapshot(false, 160, 100, 1.0, std::time::Duration::ZERO);
    assert!(
        hidden.image(false, 160, 100).is_none(),
        "a hidden picture must not prepare new frames"
    );
}

/// The picture of a portrait monitor stands in the centre of the picture area of its card.
#[test]
fn the_picture_of_a_portrait_monitor_is_drawn_in_the_centre_of_its_card() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host_of(monitors(), Rc::clone(&sink));
    for dark in [false, true] {
        host.set_dark(dark);
        host.open(SectionId::Session);
        let size = host.size;
        let items = sink.borrow();
        let pixels = render(&items, size, dark);
        save(
            &format!("monitors-{}", if dark { "dark" } else { "light" }),
            &pixels,
            size,
        );
        let (left, top, width, height) = items
            .iter()
            .find(|item| item.id.to_string().ends_with("/board/card:2/thumbnail"))
            .expect("the picture of the portrait monitor")
            .frame;
        let pixel = |x: u32, y: u32| {
            let at = ((y * size.0 + x) * 4) as usize;
            &pixels[at..at + 4]
        };
        let row = top + height / 2;
        let card = pixel(left, row);
        let drawn: Vec<u32> = (0..width)
            .filter(|x| pixel(left + x, row) != card)
            .collect();
        let (first, last) = (drawn[0], drawn[drawn.len() - 1]);
        assert!(first > 1, "the picture is narrower than its area");
        assert!(
            first.abs_diff(width - 1 - last) <= 1,
            "{first} px free at the left and {} at the right",
            width - 1 - last
        );
        assert!(last - first < height, "the picture is taller than wide");
    }
}

/// The editor of a new rule over a window `height` tall, in light and in dark.
fn rule_editor(height: u32) -> [crate::dialogs::Painted; 2] {
    let page = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&page));
    let dialog = Rc::new(RefCell::new(None));
    host.services.paint_dialog = Rc::new({
        let dialog = Rc::clone(&dialog);
        move |items, _| *dialog.borrow_mut() = items
    });
    host.resized(1000, height);
    host.open(SectionId::Rules);
    let add = page
        .borrow()
        .iter()
        .find(|item| item.id.to_string().ends_with("/page-head/line/new"))
        .expect("the button of a new rule")
        .id
        .clone();
    [false, true].map(|dark| {
        host.set_dark(dark);
        host.event(crate::input::to_neutral(
            &add,
            crate::input::IcedInput::Press,
        ));
        let painted = dialog.borrow_mut().take().expect("the editor opens");
        host.dialog_closed();
        painted
    })
}

/// The items of `items` under the footer of their dialog, and the rest.
fn by_footer(items: &[Item]) -> (Vec<Item>, Vec<Item>) {
    let footer = items
        .iter()
        .find(|item| item.id.name() == Some("footer"))
        .expect("the editor has a footer");
    items
        .iter()
        .cloned()
        .partition(|item| item.id == footer.id || item.id.is_under(&footer.id))
}

/// Each option of the rule editor is a check box with its caption beside it, not a bare control,
/// and in a window tall enough the footer stands under all of them.
#[test]
fn the_rule_editor_draws_each_option_with_its_caption_above_the_footer() {
    for (dark, (items, size)) in [false, true].into_iter().zip(rule_editor(2000)) {
        let pixels = render(&items, size, dark);
        let scheme = if dark { "dark" } else { "light" };
        save(&format!("rule-editor-{scheme}"), &pixels, size);
        let options: Vec<_> = items
            .iter()
            .filter(|item| matches!(item.widget, Widget::Check { .. }))
            .collect();
        assert!(!options.is_empty(), "the editor offers its options");
        for option in options {
            assert!(
                matches!(&option.widget, Widget::Check { caption: Some(caption), .. } if !caption.is_empty()),
                "{option:?}"
            );
        }
        let (footer, form) = by_footer(&items);
        let top = footer.iter().map(|item| item.frame.1).min().unwrap();
        for item in form
            .iter()
            .filter(|item| !matches!(item.widget, Widget::Container))
        {
            assert!(
                item.frame.1 + item.frame.3 <= top,
                "{item:?} runs under {top}"
            );
        }
        assert!(crate::surface_draw::content_height(&items) <= size.1);
        let at = |x: u32, y: u32| &pixels[((y * size.0 + x) * 4) as usize..][..4];
        assert!(
            at(size.0 - 4, 4) == at(4, 4),
            "a form that fits has no scrollbar"
        );
        // A label that wraps in its own width loses its second line: its last letter tells.
        for item in form
            .iter()
            .filter(|item| matches!(item.widget, Widget::Radio { .. }))
        {
            let (x, y, width, height) = item.frame;
            let ink = (y..y + height)
                .flat_map(|y| (x + width - 9..x + width).map(move |x| (x, y)))
                .any(|(x, y)| at(x, y) != at(4, 4));
            assert!(ink, "{item:?} is cut");
        }
    }
}

/// `tree` painted as the dialog over a tall window.
fn dialog(tree: TreeNode) -> crate::dialogs::Painted {
    dialog_at(tree, None)
}

fn dialog_at(tree: TreeNode, width: Option<u32>) -> crate::dialogs::Painted {
    dialog_in(tree, width, &tessera_i18n::Localizer::with_locale("de"))
}

fn dialog_in(
    tree: TreeNode,
    width: Option<u32>,
    localizer: &tessera_i18n::Localizer,
) -> crate::dialogs::Painted {
    let store = MirrorStore::new();
    crate::dialogs::paint_tree(
        &mut tessera_ui::toolkit::realize::Realizer::new(IcedFactory::new(store.clone())),
        &store,
        &super::Tree::new(tree).expect("the dialog builds"),
        &DrawnValues::DEFAULT,
        localizer,
        width,
        2000,
    )
}

/// A dialog runs the way its language does: right to left, its title and its close button stand
/// at the mirrored places of the left-to-right ones.
#[test]
fn a_right_to_left_language_mirrors_the_dialog() {
    use tessera_i18n::{Localizer, TextDirection};
    use tessera_ui::preferences::pages::dialogs::sheet;
    let painted = |direction| {
        let title = TextRef::verbatim("Tessera");
        let localizer = Localizer::with_locale("en").with_text_direction(direction);
        dialog_in(sheet(&window_id(), "short", title, []), None, &localizer)
    };
    let (ltr, size) = painted(TextDirection::Ltr);
    let (rtl, mirrored) = painted(TextDirection::Rtl);
    assert_eq!(size, mirrored);
    for name in ["title", "close"] {
        let frame = |items: &[Item]| {
            let item = items.iter().find(|item| item.id.name() == Some(name));
            item.unwrap_or_else(|| panic!("{name} is drawn")).frame
        };
        let ((x, y, width, height), other) = (frame(&ltr), frame(&rtl));
        assert_eq!(other, (size.0 - x - width, y, width, height), "{name}");
    }
}

/// The title leads each dialog, whole, and a close button ends the title's line.
#[test]
fn every_dialog_leads_with_its_title_and_ends_that_line_with_its_close_button() {
    use tessera_ui::preferences::pages::dialogs::{
        QuestionContent, add_to_cycle, question, reset_layouts, sheet,
    };
    let long = "Einstellungen für schwebende Fenster auf allen angeschlossenen Bildschirmen \
                unwiderruflich zurücksetzen?";
    let window = window_id();
    let text = |words: &str| TextRef::verbatim(words.to_owned());
    let asked = question(
        &window,
        "long",
        QuestionContent {
            title: text(long),
            body: text("Tessera"),
            cancel: text("Abbrechen"),
            confirm: text("Zurücksetzen"),
            destructive: true,
        },
    );
    let sheet = sheet(&window, "long", text(long), []);
    let [editor, _] = rule_editor(2000);
    let dialogs = [
        ("editor", "New rule", editor),
        ("question", long, dialog(asked)),
        ("sheet", long, dialog(sheet)),
        (
            "reset",
            "Anordnungen wiederherstellen?",
            dialog(reset_layouts(&window)),
        ),
        (
            "gallery",
            "Zum Zyklus hinzufügen",
            dialog(add_to_cycle(
                &window,
                &tessera_core::layout::LayoutId::ALL,
                &DrawnValues::DEFAULT,
            )),
        ),
    ];
    for (name, _, (items, size)) in &dialogs {
        for (dark, scheme) in [(false, "light"), (true, "dark")] {
            save(
                &format!("dialog-{name}-{scheme}"),
                &render(items, *size, dark),
                *size,
            );
        }
    }
    for (name, title, (items, size)) in dialogs {
        let head = items
            .iter()
            .find(|item| matches!(&item.widget, Widget::Label(label) if label == title))
            .unwrap_or_else(|| panic!("{name} shows its title"));
        let (x, y, width, height) = head.frame;
        assert!(head.style.bold, "{name}: {head:?}");
        let lines =
            super::measure::shaped(title, width as f32, crate::surface_draw::HEADING_TWO, true);
        assert!(lines.height <= height as f32, "{name}: {head:?} is cut");
        let close = items.iter().find(|item| item.id.name() == Some("close"));
        assert_eq!(
            close.is_some(),
            matches!(name, "editor" | "sheet" | "gallery"),
            "{name}"
        );
        if let Some(close) = close {
            let (left, top, wide, tall) = close.frame;
            assert!(left >= x + width, "{name}: {close:?} starts after {head:?}");
            assert!(top < y + height && y < top + tall, "{name}: {close:?}");
            assert_eq!(left + wide + x, size.0, "{name}: the line ends at the pad");
            let Widget::Button(cross) = &close.widget else {
                panic!("{close:?} is a button")
            };
            let ink =
                super::measure::shaped(cross, f32::INFINITY, crate::surface_draw::BODY, false);
            let padding = iced::widget::button::DEFAULT_PADDING;
            assert!(
                wide as f32 >= ink.width + padding.left + padding.right,
                "{name}: the cross is cut in {close:?}"
            );
        }
        let below = items
            .iter()
            .filter(|item| !matches!(item.widget, Widget::Container))
            .filter(|item| !matches!(item.id.name(), Some("head" | "title" | "close")));
        for item in below {
            assert!(
                item.frame.1 >= y + height,
                "{name}: {item:?} covers the title"
            );
        }
    }
}

/// The close button at the end of the title's line closes the dialog.
#[test]
fn the_close_button_of_the_head_closes_the_editor() {
    let page = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&page));
    let dialog = Rc::new(RefCell::new(None));
    host.services.paint_dialog = Rc::new({
        let dialog = Rc::clone(&dialog);
        move |items, _| *dialog.borrow_mut() = items
    });
    host.open(SectionId::Rules);
    let press = |host: &mut Host, id: NodeId| {
        host.event(crate::input::to_neutral(
            &id,
            crate::input::IcedInput::Press,
        ));
    };
    let named = |items: &[Item], end: &str| {
        items
            .iter()
            .find(|item| item.id.to_string().ends_with(end))
            .expect(end)
            .id
            .clone()
    };
    let add = named(&page.borrow(), "/page-head/line/new");
    press(&mut host, add);
    let close = named(
        &dialog.borrow().as_ref().expect("the editor opens").0,
        "/close",
    );
    press(&mut host, close);
    assert!(dialog.borrow().is_none(), "the editor closes");
}

/// A text is drawn on one line in the width it is measured with, kerned pairs included.
#[test]
fn a_label_fits_the_width_it_is_measured_with() {
    let text = "To Title Type AV Tab Work";
    let bare = super::measure::shaped(text, f32::INFINITY, crate::surface_draw::BODY, false);
    let (width, height) = (bare.width.ceil() as u32, bare.height.ceil() as u32);
    let item = Item {
        id: window_id().child("label"),
        frame: (0, 0, width, height),
        widget: Widget::Label(text.into()),
        enabled: true,
        style: crate::surface_draw::Style::default(),
        semantics: crate::surface_draw::Semantics::default(),
    };
    let pixels = render(&[item], (width, height), false);
    let last_word = (0..height)
        .flat_map(|y| (width - 12..width).map(move |x| ((y * width + x) * 4) as usize))
        .any(|at| pixels[at..][..3].iter().any(|channel| *channel < 128));
    assert!(last_word, "the last word wraps");
}

#[test]
fn unsupported_control_text_reads_on_the_rendered_preferences_ground() {
    if std::env::var_os("TESSERA_REQUIRE_HIGH_CONTRAST").is_some() {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !crate::platform::prefers_high_contrast() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            crate::platform::prefers_high_contrast(),
            "portal did not report high contrast"
        );
    }
    let size = (270, 42);
    let item = Item {
        id: window_id().child("unsupported-control"),
        frame: (0, 0, size.0, size.1),
        widget: Widget::Placeholder("Unsupported control: WWW".into()),
        enabled: true,
        style: crate::surface_draw::Style::default(),
        semantics: crate::surface_draw::Semantics::default(),
    };
    for dark in [false, true] {
        let rgba = render(std::slice::from_ref(&item), size, dark);
        let pixels = rgba.as_chunks::<4>().0;
        let rgb = |[r, g, b, _]: [u8; 4]| [r, g, b].map(f64::from);
        let ground = rgb(*pixels.last().expect("unpainted lower right corner"));
        let best = pixels
            .iter()
            .map(|&pixel| tessera_ui::wcag::contrast_ratio(rgb(pixel), ground))
            .fold(1.0, f64::max);
        println!("iced unsupported control dark={dark}: {best:.2}:1");
        assert!(
            best >= 4.5,
            "dark={dark}: the fallback text fades into {ground:?}"
        );
    }
}

/// Over a short window the editor is no taller than it: the footer stays at the bottom, and the
/// form that scrolls paints nothing in its place.
#[test]
fn the_footer_of_the_rule_editor_stays_clear_of_a_form_that_scrolls() {
    let [(items, size), _] = rule_editor(560);
    assert_eq!(size.1, 560);
    let (footer, form) = by_footer(&items);
    let top = footer.iter().map(|item| item.frame.1).min().unwrap();
    assert!(
        crate::surface_draw::content_height(&form) > top,
        "the form scrolls"
    );
    assert!(crate::surface_draw::content_height(&footer) <= size.1);
    let strip = |items: &[Item]| render(items, size, false).split_off((top * size.0 * 4) as usize);
    save("rule-editor-short", &render(&items, size, false), size);
    assert!(
        strip(&items) == strip(&footer),
        "the form paints over the footer"
    );
}

/// An enabled control draws as iced draws it live, in its full ink, not in the faded ink of a
/// disabled one.
#[test]
fn an_enabled_row_draws_in_full_ink() {
    let items = [Item {
        id: window_id().child("tab"),
        frame: (0, 0, 200, 34),
        widget: Widget::Tab {
            label: "MMMM".into(),
            icon: None,
            open: false,
            row: DrawnValues::DEFAULT.sidebar_item,
        },
        enabled: true,
        style: crate::surface_draw::Style::default(),
        semantics: crate::surface_draw::Semantics::default(),
    }];
    let pixels = render(&items, (200, 34), false);
    let darkest = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            pixel[..3]
                .iter()
                .map(|&channel| u32::from(channel))
                .sum::<u32>()
        })
        .min()
        .expect("the row has pixels");
    assert!(darkest < 3 * 64, "the darkest pixel sums {darkest}");
}

use super::tests::{host, host_of, monitors};

#[test]
fn a_tab_paints_the_svg_in_both_schemes() {
    use crate::surface_draw::TabIcon;
    use tessera_ui_test_support::test_support::extension::FAKE_ICONS;

    let mut items = [Item {
        id: window_id().child("tab"),
        frame: (0, 0, 200, 34),
        widget: Widget::Tab {
            label: String::new(),
            icon: None,
            open: false,
            row: DrawnValues::DEFAULT.sidebar_item,
        },
        enabled: true,
        style: crate::surface_draw::Style::default(),
        semantics: crate::surface_draw::Semantics::default(),
    }];
    for dark in [false, true] {
        for selected in [false, true] {
            let mut draw = |image| {
                if let Widget::Tab { icon, open, .. } = &mut items[0].widget {
                    *icon = image;
                    *open = selected;
                }
                render(&items, (200, 34), dark)
            };
            let blank = draw(None);
            let painted = draw(Some(TabIcon::Svg(FAKE_ICONS.icons[0].svg)));
            assert!(painted != blank, "dark={dark}, selected={selected}");
        }
    }
}

#[test]
fn welcome_window_focus_changes_each_button_and_scrolls_only_the_body() {
    use tessera_ui::preferences::{Welcome, welcome};
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.welcome = Some(Welcome {
        can_arrange: true,
        needs_permission: false,
        start_at_login: Some(true),
    });
    let mut host = host_of(model, sink.clone());
    host.present(None);
    let items = sink.borrow();
    let login = welcome::login();
    let row = items.iter().find(|item| item.id == login).unwrap();
    assert_eq!(crate::surface_draw::focus_offset(&items, &login), None);
    let size = host.welcome.size;
    assert!(row.frame.1 + row.frame.3 <= size.1, "{row:?}");
    for dark in [false, true] {
        let plain = render(&items, size, dark);
        for button in [welcome::later_button(), welcome::main_button()] {
            assert_eq!(crate::surface_draw::focus_offset(&items, &button), None);
            let focused = render_focus(&items, size, dark, Some(&button));
            assert!(plain != focused, "missing focus on {button}, dark={dark}");
        }
    }
}

/// On a low screen the content of the first window scrolls, and the line of all shortcuts, the
/// login choice and the buttons are painted at its foot as on a tall one.
#[test]
fn the_first_window_paints_its_answers_whole_on_a_low_screen() {
    use tessera_ui::preferences::{Welcome, welcome};
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.welcome = Some(Welcome {
        can_arrange: true,
        needs_permission: false,
        start_at_login: Some(true),
    });
    let mut host = host_of(model, sink.clone());
    host.present(None);
    let answers = welcome::answers();
    // The pixels of the foot of the window: the answers and the margin under them.
    let mut foot = |height: u32, without: Option<&NodeId>| {
        let size = (welcome::WIDTH, height);
        host.resized(size.0, size.1);
        let mut items = sink.borrow().clone();
        let pinned: Vec<_> = items
            .iter()
            .filter(|item| item.id.is_under(&answers))
            .map(|item| item.frame)
            .collect();
        let top = pinned.iter().map(|frame| frame.1).min().expect("answers");
        let end = pinned.iter().map(|frame| frame.1 + frame.3).max().unwrap();
        let margin = pinned.iter().map(|frame| frame.0).min().unwrap();
        let tall = end - top + margin;
        assert!(tall < height, "the answers are {tall} high in {height}");
        items.retain(|item| Some(&item.id) != without);
        render(&items, size, false).split_off(((height - tall) * size.0 * 4) as usize)
    };
    let low = foot(480, None);
    assert!(
        low == foot(welcome::HEIGHT, None),
        "the foot of a low window differs from that of a tall one"
    );
    for part in [
        welcome::login(),
        welcome::later_button(),
        welcome::main_button(),
    ] {
        assert!(low != foot(480, Some(&part)), "{part} is not painted");
    }
}

/// Both answers of a question stand whole on one line that ends at the pad, and the one that
/// confirms is filled: in the accent, or in the colour of a failure when it removes something.
#[test]
fn the_buttons_of_a_question_share_one_line_at_its_end() {
    use tessera_ui::preferences::pages::dialogs::{
        CANCEL_KEY, CONFIRM_KEY, QuestionContent, question,
    };
    use tessera_ui::toolkit::names::Color;
    let text = |words: &str| TextRef::verbatim(words.to_owned());
    let (cancel, confirm) = ("Beibehalten", "Entfernen");
    for (destructive, fill) in [(false, Color::Accent), (true, Color::Danger)] {
        let asked = question(
            &window_id(),
            "long",
            QuestionContent {
                title: text("Integration entfernen?"),
                body: text("Tessera"),
                cancel: text(cancel),
                confirm: text(confirm),
                destructive,
            },
        );
        let declared = [CANCEL_KEY, CONFIRM_KEY].map(|key| asked.id.child(key));
        let (items, size) = dialog(asked);
        for (dark, scheme) in [(false, "light"), (true, "dark")] {
            save(
                &format!("dialog-buttons-{fill:?}-{scheme}"),
                &render(&items, size, dark),
                size,
            );
        }
        let button = |words: &str| {
            let item = items
                .iter()
                .find(|item| item.widget == Widget::Button(words.to_owned()))
                .unwrap_or_else(|| panic!("the question shows {words}"));
            let ink =
                super::measure::shaped(words, f32::INFINITY, crate::surface_draw::BODY, false);
            let padding = iced::widget::button::DEFAULT_PADDING;
            assert!(
                item.frame.2 as f32 >= ink.width + padding.left + padding.right,
                "{item:?} is cut"
            );
            item
        };
        let (first, last) = (button(cancel), button(confirm));
        assert_eq!(first.frame.1, last.frame.1, "one line: {first:?} {last:?}");
        assert!(
            first.frame.0 + first.frame.2 < last.frame.0,
            "{first:?} {last:?}"
        );
        let pad = items
            .iter()
            .find(|item| item.widget == Widget::Label("Tessera".to_owned()))
            .expect("the body")
            .frame
            .0;
        assert_eq!(last.frame.0 + last.frame.2 + pad, size.0, "{last:?}");
        assert_eq!((first.style.fill, last.style.fill), (None, Some(fill)));
        let mut contrast = iced::Theme::Dark.palette();
        contrast.background = iced::Color::BLACK;
        contrast.text = iced::Color::WHITE;
        contrast.primary = iced::Color::from_rgb8(255, 255, 0);
        for (native, dark) in [
            (theme(false), false),
            (theme(true), true),
            (iced::Theme::custom("High contrast", contrast), true),
        ] {
            use iced::widget::button;
            let status = button::Status::Active;
            let expected = if destructive {
                button::danger(&native, status)
            } else {
                crate::surface_draw::accent_button(&native, status)
            };
            assert_eq!(
                crate::surface_draw::button_style(&last.style, &native, status, dark),
                expected
            );
        }
        assert_eq!([first.id.clone(), last.id.clone()], declared);
    }
}

#[test]
fn narrow_dialog_wraps_answers_in_focus_order_and_keeps_cancel_as_default() {
    use tessera_ui::preferences::pages::dialogs::{
        CANCEL_KEY, CONFIRM_KEY, QuestionContent, default_button, question,
    };
    let text = |words: &str| TextRef::verbatim(words.to_owned());
    for (cancel, confirm) in [
        (
            "Integration beibehalten",
            "Integration vollständig entfernen",
        ),
        (
            "Сохранить настройки",
            "Удалить все сохранённые настройки интеграции",
        ),
    ] {
        let asked = question(
            &window_id(),
            "narrow",
            QuestionContent {
                title: text("Tessera"),
                body: text("Tessera"),
                cancel: text(cancel),
                confirm: text(confirm),
                destructive: true,
            },
        );
        let order = [CANCEL_KEY, CONFIRM_KEY].map(|key| asked.id.child(key));
        let default = default_button(&asked);
        for width in [None, Some(220)] {
            let (items, size) = dialog_at(asked.clone(), width);
            let buttons: Vec<_> = items
                .iter()
                .filter(|item| matches!(item.widget, Widget::Button(_)))
                .collect();
            assert_eq!(
                buttons.iter().map(|item| &item.id).collect::<Vec<_>>(),
                order.each_ref()
            );
            assert_eq!(default.as_ref(), Some(&buttons[0].id));
            if let Some(width) = width {
                assert_eq!(size.0, width);
                assert!(buttons[0].frame.1 + buttons[0].frame.3 <= buttons[1].frame.1);
            }
            for (item, label) in buttons.iter().zip([cancel, confirm]) {
                assert_eq!(item.widget, Widget::Button(label.to_owned()));
                let (x, y, w, h) = item.frame;
                assert!(x + w <= size.0 && y + h <= size.1);
                let pad = iced::widget::button::DEFAULT_PADDING;
                let room = w as f32 - pad.left - pad.right;
                let ink = super::measure::shaped(label, room, crate::surface_draw::BODY, false);
                assert!(
                    ink.width <= room && ink.height + pad.top + pad.bottom <= h as f32,
                    "{item:?}"
                );
            }
        }
    }
}

#[test]
fn contributed_page_sheet() {
    tessera_ui_test_support::test_support::extension::assert_page_sheet(|page| {
        let sheet = super::active_sheet(None, Some(page))?.root();
        let (items, _) = dialog(sheet.clone());
        assert!(items.iter().any(|item| item.id == sheet.id.child("close")));
        Some(sheet.clone())
    });
}

#[test]
fn contributed_page_sheet_paints_save_and_returns_focus() {
    use tessera_ui::preferences::{edit::Edit, pages::driver::PreferencesPage};
    use tessera_ui_test_support::test_support::extension::{
        CARDS, FakePage, fake_connect_id, fake_entry_id, fake_page_id,
    };
    let content = tessera_ui::preferences::pages::dialogs::window_id().child("content");
    let id = fake_page_id(&content);
    let opener = fake_connect_id(&id);
    let mut page = FakePage::new(
        content,
        std::rc::Rc::new(|| {
            tessera_ui::preferences::PreferencesModel::new(&tessera_i18n::Localizer::with_locale(
                "en",
            ))
        }),
    );
    page.handle_event(&opener, Edit::Press).unwrap();
    let sheet = super::active_sheet(None, Some(&page)).unwrap().root();
    let save = sheet.id.child("done");
    let (mut items, _) = dialog(sheet.clone());
    let image = render(&items, (900, 2000), false);
    items.retain(|i| i.id != save);
    assert!(image != render(&items, (900, 2000), false));
    page.handle_event(&save, Edit::Press).unwrap();
    assert!(super::active_sheet(None, Some(&page)).is_none());
    assert_eq!(page.focus_return(), Some(opener));
    assert!(page.tree().nodes().any(|n| n.id == fake_entry_id(&id)
        && n.state == tessera_ui::toolkit::component::NodeState::Text(CARDS[0].into())));
}
#[test]
fn symbol_nodes_paint_the_neutral_colour_and_size() {
    use tessera_ui::preview::artwork::SymbolPictureContext;
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
    use tessera_ui::toolkit::peers::Peer;

    struct Palette;
    impl ThemePalette for Palette {
        fn color(&self, role: Color, scheme: ColorScheme) -> tessera_ui::hud::HudColor {
            let [red, green, blue, _] =
                crate::surface_draw::role(role, scheme.is_dark()).into_rgba8();
            tessera_ui::hud::HudColor {
                red,
                green,
                blue,
                alpha_percent: 100,
            }
        }
    }
    for kind in [
        NodeKind::Diagram,
        NodeKind::Button,
        NodeKind::NavItem,
        NodeKind::Search,
        NodeKind::Note,
        NodeKind::Banner,
        NodeKind::ListRow,
        NodeKind::Info,
    ] {
        for (symbol, design, rtl) in [
            (Symbol::Copy, tessera_ui::Design::Gnome, false),
            (Symbol::Grip, tessera_ui::Design::Windows, false),
            (Symbol::Disclosure, tessera_ui::Design::Kde, true),
        ] {
            let tree = TreeNode::new(window_id().child("symbol"), kind).with_symbol(symbol);
            let mut node = ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 96,
                    height: 48,
                }),
                &tessera_i18n::Localizer::with_locale("en"),
                Rc::new(DrawnValues::DEFAULT),
            );
            // Not the ink of a failure: a diagram without a symbol is a placeholder in that ink.
            node.layout.ink = Some(Color::Success);
            for (dark, high_contrast) in
                [(false, false), (true, false), (false, true), (true, true)]
            {
                crate::surface_draw::HIGH_CONTRAST.set(high_contrast);
                for scale in [1, 2] {
                    let scheme = if dark {
                        ColorScheme::Dark
                    } else {
                        ColorScheme::Light
                    };
                    let context = SymbolPictureContext::of(
                        &node,
                        &Palette,
                        scheme,
                        high_contrast,
                        design,
                        rtl,
                        f64::from(scale),
                        &IcedTable,
                    );
                    let expected = node.symbol_picture(context).unwrap().raster().unwrap();
                    let store = MirrorStore::new();
                    store.set_design(design);
                    store.set_direction(rtl);
                    crate::mirror::IcedPeer::new(&node, &store).update(&node);
                    let actual = render_scaled(
                        &crate::surface_draw::plan(&store, Surface::Preferences),
                        (96, 48),
                        dark,
                        None,
                        scale,
                    );
                    let mut blank = node.clone();
                    blank.symbol = None;
                    let store = MirrorStore::new();
                    store.set_design(design);
                    store.set_direction(rtl);
                    // A diagram without a symbol is a placeholder: its symbol stands on the bare
                    // window.
                    let bare = kind == NodeKind::Diagram;
                    if !bare {
                        crate::mirror::IcedPeer::new(&blank, &store).update(&blank);
                    }
                    let before = render_scaled(
                        &crate::surface_draw::plan(&store, Surface::Preferences),
                        (96, 48),
                        dark,
                        None,
                        scale,
                    );
                    let ink = [
                        context.artwork.foreground.0,
                        context.artwork.foreground.1,
                        context.artwork.foreground.2,
                    ];
                    let row = 96 * scale as usize;
                    // The symbol of a search field stands in the half of the box the text starts in.
                    let counts =
                        |index: usize| kind != NodeKind::Search || (index % row < row / 2) != rtl;
                    // How far each pixel went from its ground to the ink: the alpha it was drawn at.
                    let painted: f64 = actual
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(before.as_chunks::<4>().0)
                        .enumerate()
                        .filter(|(index, _)| counts(*index))
                        .map(|(_, (pixel, ground))| {
                            let (mut along, mut whole) = (0.0, 0.0);
                            for ((&to, &from), &ink) in pixel.iter().zip(ground).zip(&ink) {
                                let way = f64::from(ink) - f64::from(from);
                                along += way * (f64::from(to) - f64::from(from));
                                whole += way * way;
                            }
                            along / whole
                        })
                        .sum();
                    let wanted: f64 = expected
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|pixel| f64::from(pixel[3]) / 255.0)
                        .sum();
                    assert!(
                        wanted > 0.0 && (painted - wanted).abs() <= wanted * 0.1 + 1.0,
                        "{kind:?} {symbol:?} dark={dark} high_contrast={high_contrast} scale={scale}: expected {wanted:.1} pixels \
                         of ink, saw {painted:.1}"
                    );
                }
            }
        }
    }
}

#[test]
fn symbol_pixels_follow_design_and_direction() {
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::peers::Peer;

    let render_symbol = |symbol, design, rtl| {
        let tree =
            TreeNode::new(window_id().child("symbol"), NodeKind::Diagram).with_symbol(symbol);
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 32,
                height: 32,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let store = MirrorStore::new();
        store.set_design(design);
        store.set_direction(rtl);
        crate::mirror::IcedPeer::new(&node, &store).update(&node);
        render(
            &crate::surface_draw::plan(&store, Surface::Preferences),
            (32, 32),
            false,
        )
    };
    assert_ne!(
        render_symbol(Symbol::Grip, tessera_ui::Design::Gnome, false),
        render_symbol(Symbol::Grip, tessera_ui::Design::Windows, false),
    );
    assert_ne!(
        render_symbol(Symbol::Disclosure, tessera_ui::Design::Windows, false),
        render_symbol(Symbol::Disclosure, tessera_ui::Design::Windows, true),
    );
}

/// The boxes of the widgets that hold no other widget, in the order iced laid them out.
fn leaves(layout: Layout<'_>, found: &mut Vec<Rectangle>) {
    let mut children = layout.children().peekable();
    if children.peek().is_none() {
        found.push(layout.bounds());
    }
    for child in children {
        leaves(child, found);
    }
}

fn marked_items(node: &tessera_ui::toolkit::factory::ResolvedNode, rtl: bool) -> Vec<Item> {
    use tessera_ui::toolkit::peers::Peer as _;
    let store = MirrorStore::new();
    store.set_design(tessera_ui::Design::Gnome);
    store.set_direction(rtl);
    crate::mirror::IcedPeer::new(node, &store).update(node);
    crate::surface_draw::plan(&store, tessera_ui::toolkit::id::Surface::Preferences)
}

#[test]
fn a_symbol_leads_its_words_and_adds_nothing_for_assistive_technology() {
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::layout::Rect;

    for kind in [
        NodeKind::Button,
        NodeKind::NavItem,
        NodeKind::Note,
        NodeKind::Info,
        NodeKind::ListRow,
    ] {
        let tree = TreeNode::new(window_id().child("symbol"), kind)
            .with_symbol(Symbol::Copy)
            .with_text(TextRef::verbatim("Copy"));
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 240,
                height: 48,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let mut blank = node.clone();
        blank.symbol = None;
        for rtl in [false, true] {
            let items = marked_items(&node, rtl);
            let semantics = |items: &[Item]| {
                items
                    .iter()
                    .map(|item| item.semantics.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                semantics(&items),
                semantics(&marked_items(&blank, rtl)),
                "{kind:?} rtl={rtl}"
            );

            let renderer = iced::futures::executor::block_on(iced::Renderer::new(
                crate::surface_draw::FONT,
                Pixels(16.0),
                Some("tiny-skia"),
            ))
            .unwrap();
            let mut drawn = crate::surface_draw::element_at_scale(&items, false, None, None, 1.0);
            let mut state = Tree::new(&drawn);
            let laid = drawn.as_widget_mut().layout(
                &mut state,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(240.0, 48.0)),
            );
            let mut boxes = Vec::new();
            leaves(Layout::new(&laid), &mut boxes);
            // The symbol is square; the words are not.
            let symbol = boxes
                .iter()
                .find(|b| b.width > 0.0 && b.width == b.height)
                .unwrap_or_else(|| panic!("{kind:?}: no symbol in {boxes:?}"));
            let words = boxes
                .iter()
                .find(|b| b.width > 0.0 && b.width != b.height && b.width < 120.0)
                .unwrap_or_else(|| panic!("{kind:?}: no words in {boxes:?}"));
            assert_eq!(symbol.x > words.x, rtl, "{kind:?} rtl={rtl}: {boxes:?}");
            assert_eq!(symbol.x > 120.0, rtl, "{kind:?} rtl={rtl}: {boxes:?}");
        }
    }
}
