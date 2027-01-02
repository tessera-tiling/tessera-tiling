// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared offscreen tiny-skia rendering and final-layout icon observation.

use iced::advanced::renderer::{Headless as _, Style};
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, layout, mouse};
use iced::{Pixels, Rectangle, Size};
use tessera_ui::toolkit::id::NodeId;

use super::{Item, Widget, element_at_scale, theme};

/// Premultiplied RGBA bytes from tiny-skia together with optional observed
/// icon bounds in logical page coordinates.
pub(crate) struct RenderedFrame {
    pub(crate) pixels: Vec<u8>,
    pub(crate) icon_bounds: std::collections::BTreeMap<NodeId, tessera_ui::toolkit::paint::RectF>,
}

/// Renders `items` offscreen using iced's `tiny-skia` software renderer.
#[cfg(test)]
pub(crate) fn render_scaled_on(
    items: &[Item],
    size: (u32, u32),
    dark: bool,
    focus: Option<&NodeId>,
    scale: u32,
    background: Option<iced::Color>,
    elapsed: std::time::Duration,
) -> Vec<u8> {
    render_frame(items, size, dark, focus, scale, background, elapsed).pixels
}

/// Renders `items` and records the final painted layout rectangle of each
/// navigation row's leading icon widget in logical page coordinates.
pub(crate) fn render_frame(
    items: &[Item],
    size: (u32, u32),
    dark: bool,
    focus: Option<&NodeId>,
    scale: u32,
    background: Option<iced::Color>,
    elapsed: std::time::Duration,
) -> RenderedFrame {
    for item in items {
        if let Widget::Picture(picture) = &item.widget {
            picture.prepare_for_snapshot(dark, item.frame.2, item.frame.3, scale as f32, elapsed);
        }
    }
    let mut renderer = iced::futures::executor::block_on(iced::Renderer::new(
        super::FONT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia draws without a display");
    let theme = theme(dark);
    let bounds = Size::new(size.0 as f32, size.1 as f32);
    let mut drawn: iced::Element<'_, _> = iced::widget::themer(
        Some(theme.clone()),
        element_at_scale(items, dark, None, focus, scale as f32),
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
    let root_layout = Layout::new(&node);
    drawn.as_widget_mut().update(
        &mut tree,
        &iced::Event::Window(iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )),
        root_layout,
        mouse::Cursor::Unavailable,
        &renderer,
        &mut iced::advanced::clipboard::Null,
        &mut iced::advanced::Shell::new(&mut messages),
        &Rectangle::with_size(bounds),
    );
    let icon_bounds = collect_tab_icon_bounds(items, &node, bounds);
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
    let pixels = renderer.screenshot(
        iced::Size::new(size.0 * scale, size.1 * scale),
        scale as f32,
        background.unwrap_or(palette.background),
    );
    RenderedFrame {
        pixels,
        icon_bounds,
    }
}

/// Converts premultiplied tiny-skia RGBA bytes to straight-alpha RGBA in place.
pub(crate) fn premultiplied_to_straight_rgba(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel[..3] {
            if let Some(value) = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha) {
                *channel = value.min(255) as u8;
            }
        }
    }
}

/// Walks the finalized layout tree of `element_at_scale` to capture the painted
/// bounds of each navigation row's leading icon, clipped to the logical viewport.
fn collect_tab_icon_bounds(
    items: &[Item],
    themer_node: &layout::Node,
    viewport: Size,
) -> std::collections::BTreeMap<NodeId, tessera_ui::toolkit::paint::RectF> {
    let mut found = std::collections::BTreeMap::new();
    let footer =
        tessera_ui::preferences::pages::dialogs::dialog_footer(items.iter().map(|i| &i.id));
    let scrolled: Vec<&Item> = items
        .iter()
        .filter(|item| {
            !tessera_ui::preferences::pages::dialogs::pinned_to_dialog_footer(&item.id, footer)
        })
        .collect();
    let levels_slot = scrolled
        .iter()
        .rposition(|item| item.style.levels.is_some())
        .map(|last| last + 1);
    let root = Layout::new(themer_node);
    // `themer` forwards layout to its content, adding no level of its own: without a
    // pinned footer `root` is the scrollable, otherwise the outer stack.
    let Some(first) = root.children().next() else {
        return found;
    };
    let stack = if footer.is_some() && scrolled.len() < items.len() {
        // column -> scrollable form -> stack
        let Some(form) = first.children().next() else {
            return found;
        };
        let Some(stack) = form.children().next() else {
            return found;
        };
        stack
    } else {
        // scrollable -> stack
        first
    };
    let placed = stack
        .children()
        .enumerate()
        .filter(|(index, _)| Some(*index) != levels_slot)
        .map(|(_, node)| node);
    for (item, layers) in scrolled.into_iter().zip(placed) {
        let Widget::Tab { icon: Some(_), .. } = &item.widget else {
            continue;
        };
        // layers(stack) -> pin -> container(cell) -> button -> row -> [icon, label]
        let Some(pin) = layers.children().next() else {
            continue;
        };
        let Some(cell) = pin.children().next() else {
            continue;
        };
        let Some(button) = cell.children().next() else {
            continue;
        };
        let Some(row) = button.children().next() else {
            continue;
        };
        let icon_index = usize::from(item.style.rtl);
        let Some(icon_layout) = row.children().nth(icon_index) else {
            continue;
        };
        let rect = icon_layout.bounds();
        let x0 = f64::from(rect.x).max(0.0);
        let y0 = f64::from(rect.y).max(0.0);
        let x1 = f64::from(rect.x + rect.width).min(f64::from(viewport.width));
        let y1 = f64::from(rect.y + rect.height).min(f64::from(viewport.height));
        if x1 > x0 && y1 > y0 {
            found.insert(
                item.id.clone(),
                tessera_ui::toolkit::paint::RectF {
                    x: x0,
                    y: y0,
                    width: x1 - x0,
                    height: y1 - y0,
                },
            );
        }
    }
    found
}
