// SPDX-License-Identifier: GPL-3.0-or-later
//! A window's original client geometry and the rules for recovering it.
use super::{InitialFrame, Window};
use crate::{
    Session,
    geometry::{Insets, Rect, fit_inside},
    layout::WindowId,
};

impl Window {
    pub fn record_first_frame(&mut self) {
        if self.model.initial.is_none() {
            self.model.initial = self.observed.frame.map(|frame| InitialFrame {
                frame,
                extents: self.observed.extents,
            });
        }
    }
}
impl Session {
    pub fn record_first_frame(&mut self, id: WindowId) {
        if let Some(window) = self.window_mut(id) {
            window.record_first_frame();
        }
    }
}

/// Index of the first unclaimed entry. The caller removes a match before the next lookup.
pub fn matching_frame<'a>(
    class: &str,
    frame: Rect,
    mut entries: impl Iterator<Item = (&'a str, Rect)>,
) -> Option<usize> {
    if class.is_empty() {
        return None;
    }
    entries.position(|entry| entry == (class, frame))
}

impl InitialFrame {
    fn under(self, current: Option<Insets>) -> Option<Rect> {
        let client = self.frame.inset(self.extents?)?;
        let e = current?;
        Rect::new(
            client.x().checked_sub(i32::try_from(e.left).ok()?)?,
            client.y().checked_sub(i32::try_from(e.top).ok()?)?,
            client.width().checked_add(e.left)?.checked_add(e.right)?,
            client.height().checked_add(e.top)?.checked_add(e.bottom)?,
        )
    }

    /// Each screen supplies its physical bounds and usable work area.
    pub fn target(
        self,
        current: Option<Insets>,
        screens: impl IntoIterator<Item = (Rect, Rect)>,
    ) -> Rect {
        let f = self.under(current).unwrap_or(self.frame);
        let x = i64::from(f.x()) + i64::from(f.width() / 2);
        let y = i64::from(f.y()) + i64::from(f.height() / 2);
        let distance = |point: i64, start: i32, length: u32| {
            let low = i64::from(start);
            let d = point - point.clamp(low, low + i64::from(length) - 1);
            i128::from(d).pow(2)
        };
        let nearest = screens
            .into_iter()
            .map(|(bounds, area)| {
                (
                    distance(x, bounds.x(), bounds.width())
                        + distance(y, bounds.y(), bounds.height()),
                    area,
                )
            })
            .min_by_key(|&(d, _)| d);
        match nearest {
            Some((d, area)) if d > 0 => fit_inside(f, area),
            _ => f,
        }
    }
}
