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
