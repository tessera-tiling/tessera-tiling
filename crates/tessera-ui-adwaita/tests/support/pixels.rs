// SPDX-License-Identifier: GPL-3.0-or-later
//! The pixels a widget paints.

use super::wait_until_within;

/// What the widget paints, as the bytes of its texture (B, G, R, A per
/// pixel, premultiplied). Waits for frames first: the paintable holds what the last frame drew,
/// which may be older than the widget's layout.
pub fn painted_pixels(widget: &gtk4::Widget) -> Vec<u8> {
    use gtk4::gdk::prelude::PaintableExt;
    use gtk4::prelude::*;
    let window = widget
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("widget belongs to a window");
    tessera_ui_linux_test_support::gtk::pump_frames(&window, 2);
    // The paintable draws the border box: drawn at its size, one widget pixel is one texture
    // pixel; at the allocation, smaller by a frame, the frame would scale the rest.
    let (width, height) = widget
        .compute_bounds(widget)
        .map_or((widget.width(), widget.height()), |bounds| {
            (bounds.width() as i32, bounds.height() as i32)
        });
    let paintable = gtk4::WidgetPaintable::new(Some(widget));
    let mut node = None;
    wait_until_within(std::time::Duration::from_secs(5), || {
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
        node = snapshot.to_node();
        node.is_some()
    });
    let node = node.expect("the widget drew something");
    let renderer = widget
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer");
    // The widget's border box: a shadow or outline drawn outside it would shift and widen the texture.
    let bounds = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(node, Some(&bounds));
    let stride = usize::try_from(texture.width()).expect("positive width") * 4;
    let mut bytes = vec![0; stride * usize::try_from(texture.height()).expect("positive height")];
    texture.download(&mut bytes, stride);
    bytes
}
