// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use tessera_i18n::TextDirection;
use tessera_ui::hud::BADGE;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{ClipOrdering, Rectangle};
use x11rb::rust_connection::RustConnection;

pub(super) struct XShape(RustConnection);

impl XShape {
    pub(super) fn open(display: &gtk4::gdk::Display) -> Option<Rc<Self>> {
        display.downcast_ref::<gdk4_x11::X11Display>()?;
        let (connection, _) = x11rb::connect(Some(display.name().as_str())).ok()?;
        connection.shape_query_version().ok()?.reply().ok()?;
        Some(Rc::new(Self(connection)))
    }

    pub(super) fn set(
        &self,
        surface: &gtk4::gdk::Surface,
        size: (i32, i32),
        card: HudCard,
        direction: gtk4::TextDirection,
    ) {
        let Some(x11) = surface.downcast_ref::<gdk4_x11::X11Surface>() else {
            return;
        };
        let id = x11.xid() as u32;
        if surface.display().is_composited() {
            if let Ok(request) = self
                .0
                .shape_mask(SO::SET, SK::BOUNDING, id, 0, 0, x11rb::NONE)
            {
                let _ = request.check();
            }
            return;
        }
        let room = px(hud_shadow_margin(card));
        let (width, height) = (size.0 - 2 * room, size.1 - 2 * room);
        let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
            return;
        };
        let Some(rect) = Rect::new(room, room, width, height) else {
            return;
        };
        let direction = if direction == gtk4::TextDirection::Rtl {
            TextDirection::Rtl
        } else {
            TextDirection::Ltr
        };
        let Some(image) = card.badge(rect, direction) else {
            return;
        };
        let scale = surface.scale_factor();
        let device = |value: i32| value * scale;
        let rectangle = |x, y, w, h| Rectangle {
            x: device(x) as i16,
            y: device(y) as i16,
            width: device(w) as u16,
            height: device(h) as u16,
        };
        let upper = px((BADGE.image - BADGE.side) / 2);
        let (x, y) = (image.x() + upper, image.y() + upper);
        let side = px(BADGE.side);
        let radius = px(BADGE.radius);
        let mut rectangles = vec![rectangle(rect.x(), rect.y(), px(width), px(height))];
        for row in 0..(rect.y() - y) {
            let reach = (radius - row).max(0) as f64 - 0.5;
            let inset = if reach > 0.0 {
                (f64::from(radius) - (f64::from(radius).powi(2) - reach * reach).sqrt()).round()
                    as i32
            } else {
                0
            };
            rectangles.push(rectangle(x + inset, y + row, side - 2 * inset, 1));
        }
        if let Ok(request) = self.0.shape_rectangles(
            SO::SET,
            SK::BOUNDING,
            ClipOrdering::UNSORTED,
            id,
            0,
            0,
            &rectangles,
        ) {
            let _ = request.check();
        }
    }
}
