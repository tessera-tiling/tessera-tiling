// SPDX-License-Identifier: GPL-3.0-or-later
//! A part of a live widget, painted and read back.

use gtk4::prelude::*;

/// The pixels of a rectangle in the coordinates of a widget.
pub(super) struct Pixels {
    bytes: Vec<u8>,
    left: i32,
    top: i32,
    width: i32,
}

impl Pixels {
    /// Paints `area` (left, top, width, height) of `widget` with `scale` pixels per unit. The
    /// area can reach past the widget.
    pub(super) fn of(widget: &gtk4::Widget, area: [i32; 4], scale: i32) -> Self {
        let [left, top, width, height] = area.map(|length| length * scale);
        let snapshot = gtk4::Snapshot::new();
        snapshot.scale(scale as f32, scale as f32);
        gtk4::gdk::prelude::PaintableExt::snapshot(
            &gtk4::WidgetPaintable::new(Some(widget)),
            &snapshot,
            f64::from(widget.width()),
            f64::from(widget.height()),
        );
        let node = snapshot.to_node().expect("the widget paints");
        let seen = gtk4::graphene::Rect::new(left as f32, top as f32, width as f32, height as f32);
        let texture = widget
            .native()
            .and_then(|native| native.renderer())
            .expect("the window has a renderer")
            .render_texture(&node, Some(&seen));
        let mut bytes = vec![0; (width * height * 4) as usize];
        texture.download(&mut bytes, (width * 4) as usize);
        Self {
            bytes,
            left,
            top,
            width,
        }
    }

    /// B, G, R, A, premultiplied, of the pixel at `x`, `y`.
    pub(super) fn at(&self, (x, y): (i32, i32)) -> [u8; 4] {
        let start = (((y - self.top) * self.width + x - self.left) * 4) as usize;
        self.bytes[start..start + 4].try_into().expect("a pixel")
    }
}
