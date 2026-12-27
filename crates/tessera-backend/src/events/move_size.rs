// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;

use super::drag::size_differs;

#[derive(Clone, Copy)]
pub struct LogicalFrame {
    pub rect: Rect,
    pub dpi: (u32, u32),
}

/// A title-bar move can snap to a different size after button-up. Only a border grab can
/// establish a resize without a live button sample.
#[derive(Default)]
pub struct MoveSize {
    start: Option<LogicalFrame>,
    border: bool,
    resized: Option<Rect>,
}

impl MoveSize {
    pub const fn new(start: Option<LogicalFrame>, border: bool) -> Self {
        Self {
            start,
            border,
            resized: None,
        }
    }

    fn changed_size(&self, current: LogicalFrame) -> bool {
        // A change of scale can alter the requested size without a resize gesture.
        self.start
            .is_some_and(|start| current.dpi == start.dpi && size_differs(start.rect, current.rect))
    }

    pub fn motion(
        &mut self,
        current: LogicalFrame,
        button_down: impl FnOnce() -> bool,
    ) -> Option<Rect> {
        // An edge pull keeps a corner. A window restored by a title-bar pull keeps none.
        if !self.border
            && self.start.is_some_and(|start| {
                current.dpi == start.dpi && !keeps_corner(start.rect, current.rect)
            })
        {
            self.start = None;
        }
        if self.resized.is_some() || (self.changed_size(current) && (self.border || button_down()))
        {
            self.resized = Some(current.rect);
            return self.resized;
        }
        None
    }

    pub fn release(&self, read: impl FnOnce() -> Option<LogicalFrame>) -> Option<Rect> {
        if self.resized.is_none() && !self.border {
            return None;
        }
        // The last location event may be missing; prefer an eligible fresh read.
        read()
            .filter(|frame| self.resized.is_some() || self.changed_size(*frame))
            .map(|frame| frame.rect)
            .or(self.resized)
    }
}

/// The far edges are exclusive. Include their last visible pixel, but do not treat the title bar
/// at the top as a resize grab.
pub fn border_grab(left: i32, right: i32, bottom: i32, point: (i32, i32)) -> bool {
    point.0 <= left || point.0 >= right.saturating_sub(1) || point.1 >= bottom.saturating_sub(1)
}

/// Rounding to logical pixels can shift an edge by one.
fn keeps_corner(start: Rect, now: Rect) -> bool {
    let near = |a: i64, b: i64| a.abs_diff(b) <= 1;
    let far = |from: i32, size: u32| i64::from(from) + i64::from(size);
    let left = near(start.x().into(), now.x().into());
    let right = near(far(start.x(), start.width()), far(now.x(), now.width()));
    let top = near(start.y().into(), now.y().into());
    let bottom = near(far(start.y(), start.height()), far(now.y(), now.height()));
    (left || right) && (top || bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, dpi: u32) -> LogicalFrame {
        LogicalFrame {
            rect: Rect::new(0, 0, width, 300).unwrap(),
            dpi: (dpi, dpi),
        }
    }

    #[test]
    fn a_scale_change_is_not_a_resize_but_a_border_pull_stays_a_resize() {
        let mut gesture = MoveSize::new(Some(frame(400, 96)), true);
        assert_eq!(
            gesture.motion(frame(500, 144), || panic!("not a button read")),
            None
        );
        let resized = frame(500, 96);
        assert_eq!(
            gesture.motion(resized, || panic!("the border was grabbed")),
            Some(resized.rect)
        );
        let released = frame(550, 144);
        assert_eq!(gesture.release(|| Some(released)), Some(released.rect));
        assert_eq!(gesture.release(|| None), Some(resized.rect));
    }
}
