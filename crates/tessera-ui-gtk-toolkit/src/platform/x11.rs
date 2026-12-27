// SPDX-License-Identifier: GPL-3.0-or-later
//! The X11 work area: the _NET_WORKAREA of the monitor that holds a rectangle.

use super::*;
use tessera_ui::preferences::PreferencesWindowPolicy;

/// `area` cut to the `_NET_WORKAREA` of the X11 monitor that holds its centre; `None` off X11,
/// off any monitor, or when the cut leaves nothing.
pub(crate) fn x11_work_area(area: Rect) -> Option<Rect> {
    let display = gtk4::gdk::Display::default()?;
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|index| {
            monitors
                .item(index)?
                .downcast::<gdk4_x11::X11Monitor>()
                .ok()
        })
        .find_map(|monitor| {
            let geometry = monitor.geometry();
            let frame = Rect::new(
                geometry.x(),
                geometry.y(),
                u32::try_from(geometry.width()).ok()?,
                u32::try_from(geometry.height()).ok()?,
            )?;
            PreferencesWindowPolicy::clip_to_monitor(area, frame, || {
                let work = monitor.workarea();
                Rect::new(
                    work.x(),
                    work.y(),
                    u32::try_from(work.width()).ok()?,
                    u32::try_from(work.height()).ok()?,
                )
            })
        })
}
