// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window drawn off-screen with iced's own tiny-skia renderer: no display, no
//! window. The pixels are what the live window paints for the same items and scheme.
use iced::advanced::renderer::{Headless as _, Style};
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, layout, mouse};
use iced::{Pixels, Rectangle, Size};

use super::*;
use crate::surface_draw::{element, theme};

/// The RGBA pixels of `items` in a window `size` big.
pub(crate) fn render(items: &[Item], size: (u32, u32), dark: bool) -> Vec<u8> {
    let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia draws without a display");
    let theme = theme(dark);
    let bounds = Size::new(size.0 as f32, size.1 as f32);
    let mut drawn: iced::Element<'_, _> =
        iced::widget::themer(Some(theme.clone()), element(items, dark, None)).into();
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
    renderer.screenshot(iced::Size::new(size.0, size.1), 1.0, palette.background)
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

/// Each option of the rule editor is a check box with its caption beside it, not a bare control.
#[test]
fn the_rule_editor_draws_the_caption_of_each_option() {
    let page = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&page));
    let dialog = Rc::new(RefCell::new(Vec::new()));
    host.services.paint_dialog = Rc::new({
        let dialog = Rc::clone(&dialog);
        move |items, _| *dialog.borrow_mut() = items.unwrap_or_default()
    });
    host.open(SectionId::Rules);
    let add = page
        .borrow()
        .iter()
        .find(|item| item.id.to_string().ends_with("/page-head/line/new"))
        .expect("the button of a new rule")
        .id
        .clone();
    for dark in [false, true] {
        host.set_dark(dark);
        host.event(crate::input::to_neutral(
            &add,
            crate::input::IcedInput::Press,
        ));
        let items = dialog.borrow().clone();
        let size = (
            crate::dialogs::SIZE.0,
            crate::surface_draw::content_height(&items),
        );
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
        host.dialog_closed();
    }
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
