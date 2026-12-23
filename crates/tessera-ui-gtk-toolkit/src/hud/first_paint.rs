// SPDX-License-Identifier: GPL-3.0-or-later
//! Prepare the server background inside GTK's show operation, before XMapWindow.

use super::*;

impl HudWindow {
    pub(super) fn prepare_first_paint(
        &self,
        surface: &gdk4_x11::X11Surface,
        background: Rc<dyn WindowBackground>,
    ) -> glib::SignalHandlerId {
        let window = self.window.clone();
        let card = self.card.clone();
        let (width, height) = self.card_size.get();
        // GDK X11 sets mapped before gdk_x11_surface_show. The window has
        // validated its CSS but GTK has yet to map the widget children.
        surface.connect_mapped_notify(move |surface| {
            if !surface.is_mapped() {
                return;
            }
            let Some(renderer) = window.renderer() else {
                return;
            };
            let scale = surface.scale_factor();
            let (Ok(w), Ok(h)) = (
                u16::try_from(width.saturating_mul(scale)),
                u16::try_from(height.saturating_mul(scale)),
            ) else {
                return;
            };
            // Map only the non-native card subtree. The normal window map
            // immediately following this callback leaves mapped children alone.
            card.map();
            card.allocate(width, height, -1, None);
            let snapshot = gtk4::Snapshot::new();
            snapshot.scale(scale as f32, scale as f32);
            window.snapshot_child(&card, &snapshot);
            let Some(node) = snapshot.to_node() else {
                return;
            };
            let bounds = gtk4::graphene::Rect::new(0.0, 0.0, f32::from(w), f32::from(h));
            let texture = renderer.render_texture(&node, Some(&bounds));
            let stride = usize::from(w) * 4;
            let mut pixels = vec![0; stride * usize::from(h)];
            texture.download(&mut pixels, stride);
            let id = tessera_core::layout::WindowId::new(surface.xid());
            let outcome = background.set_background_image(id, w, h, &pixels);
            tracing::debug!(?outcome);
        })
    }
}
