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

/// Every section in light and dark, written as PAM files to `$TESSERA_ICED_SNAPSHOT_DIR`
/// when it is set: the reviewer compares them with the prototype's iced preset.
#[test]
fn every_section_draws_off_screen() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    let out = std::env::var_os("TESSERA_ICED_SNAPSHOT_DIR").map(std::path::PathBuf::from);
    for dark in [false, true] {
        host.set_dark(dark);
        for section in host.sections() {
            host.open(section);
            let size = host.size;
            let pixels = render(&sink.borrow(), size, dark);
            assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
            if let Some(out) = &out {
                let scheme = if dark { "dark" } else { "light" };
                let mut file = format!(
                    "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
                    size.0, size.1
                )
                .into_bytes();
                file.extend_from_slice(&pixels);
                std::fs::write(out.join(format!("{section:?}-{scheme}.pam")), file)
                    .expect("the snapshot is written");
            }
        }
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

use super::tests::host;
