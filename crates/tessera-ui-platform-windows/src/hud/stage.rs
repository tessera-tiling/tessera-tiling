// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the HUD card appears, decided without Win32: the monitor that holds the work area the
//! root hands over (`HudSurface::place_within`), that monitor's scale, and where the core
//! (`fit_card`) puts the card on it. All lengths are device pixels unless a name says logical.

use tessera_core::geometry::{
    CoordinateSpace, LayoutMonitor, MonitorBounds, Point, RationalScale, Rect, Rotation,
    place_layout,
};
use tessera_ui::hud::{HudCard, fit_card, screen_holds_work_area};

use crate::util::{BASE_DPI, scale_dpi, to_logical};

/// A window of the card in bitmap pixels; `right` and `bottom` are exclusive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Frame {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

/// A monitor as Windows reports it: its whole `screen` in device pixels, its effective `dpi`
/// (0 when unreadable) and whether it is the primary one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Monitor {
    pub(crate) screen: Rect,
    pub(crate) dpi: u32,
    pub(crate) primary: bool,
}

/// The work area the card appears in. The core picks the screen (the root hands its work area
/// to `HudSurface::place_within`) and fits the card to it ([`fit_card`]) in 96-dpi lengths; this
/// only converts them from and to the device pixels of the monitor that holds the area.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Stage {
    /// Effective dpi of the monitor, 0 when unreadable.
    pub(crate) dpi: u32,
    work: Rect,
    /// The work area at the origin, in 96-dpi lengths: what the core fits the card to.
    logical: Rect,
}

impl Stage {
    /// The work `area` the root hands over, in the logical units of the shared desktop the
    /// backend lays out (`place_layout`), as device pixels on the monitor of `monitors` that
    /// holds its centre. `None` when no monitor does.
    pub(crate) fn within(area: Rect, monitors: &[Monitor]) -> Option<Self> {
        let dpi_of = |monitor: &Monitor| {
            if monitor.dpi == 0 {
                BASE_DPI
            } else {
                monitor.dpi
            }
        };
        let facts = monitors
            .iter()
            .enumerate()
            .map(|(key, monitor)| {
                let dpi = dpi_of(monitor);
                Some(LayoutMonitor {
                    monitor: MonitorBounds {
                        key: key as u64,
                        bounds: monitor.screen,
                        primary: monitor.primary,
                    },
                    scale: RationalScale::from_dpi(dpi, dpi).ok()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        for placed in place_layout(&facts).ok()? {
            let (monitor, fact) = (&monitors[placed.index], &facts[placed.index]);
            let space = CoordinateSpace::new(placed.origin, fact.scale, Rotation::Normal);
            let own = Rect::new(0, 0, monitor.screen.width(), monitor.screen.height())?;
            if !screen_holds_work_area(space.to_global_rect(own).ok()?, area) {
                continue;
            }
            let local = space.to_local_rect(area).ok()?;
            let work = Rect::new(
                monitor.screen.x() + local.x(),
                monitor.screen.y() + local.y(),
                local.width(),
                local.height(),
            )?;
            let logical = Rect::new(
                0,
                0,
                to_logical(work.width(), monitor.dpi),
                to_logical(work.height(), monitor.dpi),
            )?;
            return Some(Self {
                dpi: monitor.dpi,
                work,
                logical,
            });
        }
        None
    }

    /// The top-left corner in device pixels of a window whose `frame` stands in 96-dpi lengths
    /// on the work area at the origin.
    fn corner(&self, frame: Rect) -> Point {
        // The clear room of a window may start before the work area.
        let device = |at: i32| at.signum() * scale_dpi(at.unsigned_abs(), self.dpi);
        Point::new(
            self.work.x() + device(frame.x()),
            self.work.y() + device(frame.y()),
        )
    }

    /// Where a window of a toolkit stands: `fit` answers its frame for the work area at the
    /// origin in 96-dpi lengths, and the corner is in device pixels.
    pub(crate) fn window(&self, fit: impl FnOnce(Rect) -> Option<Rect>) -> Option<(Point, Rect)> {
        let frame = fit(self.logical)?;
        Some((self.corner(frame), frame))
    }

    /// The widest a text line may get, device pixels: what the core leaves the text.
    pub(crate) fn text_room(&self, card: &HudCard, thumbnail: bool) -> i32 {
        scale_dpi(
            fit_card(card, self.logical, thumbnail, None).text_room,
            self.dpi,
        )
    }
    pub(crate) fn swap_text_room(&self, card: &HudCard) -> u32 {
        tessera_ui::hud::fit_swap_card(card, self.logical, None).text_room
    }

    pub(crate) fn swap_card(&self, card: &HudCard, height: u32) -> Option<Frame> {
        let (corner, fitted) =
            self.window(|work| tessera_ui::hud::fit_swap_card(card, work, Some(height)).card)?;
        Some(Frame {
            left: corner.x,
            top: corner.y,
            right: corner.x + scale_dpi(fitted.width(), self.dpi),
            bottom: corner.y + scale_dpi(fitted.height(), self.dpi),
        })
    }

    /// Where the core puts the card, device pixels on the desktop, for a text block of
    /// `text` (width, height) measured within [`Self::text_room`]. `None` when the core finds
    /// that the card does not fit.
    pub(crate) fn card(&self, card: &HudCard, thumbnail: bool, text: (i32, i32)) -> Option<Frame> {
        let text = (logical_px(text.0, self.dpi), logical_px(text.1, self.dpi));
        let fitted = fit_card(card, self.logical, thumbnail, Some(text)).card?;
        let left = self.work.x() + scale_dpi(u32::try_from(fitted.x()).ok()?, self.dpi);
        let top = self.work.y() + scale_dpi(u32::try_from(fitted.y()).ok()?, self.dpi);
        Some(Frame {
            left,
            top,
            right: left + scale_dpi(fitted.width(), self.dpi),
            bottom: top + scale_dpi(fitted.height(), self.dpi),
        })
    }
}

fn logical_px(device: i32, dpi: u32) -> u32 {
    to_logical(u32::try_from(device).unwrap_or(0), dpi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::hud::HUD_CARD;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(x, y, width, height).expect("a non-empty rect")
    }

    /// A monitor `width` x `height` at (`x`, `y`) of the desktop in device pixels; the first
    /// one of a list is the primary one.
    fn monitor(x: i32, y: i32, width: u32, height: u32, dpi: u32) -> Monitor {
        Monitor {
            screen: rect(x, y, width, height),
            dpi,
            primary: x == 0 && y == 0,
        }
    }

    /// The primary monitor, then a second one to its left.
    fn two_monitors() -> [Monitor; 2] {
        [
            monitor(0, 0, 1920, 1080, 96),
            monitor(-1280, 0, 1280, 1024, 96),
        ]
    }

    fn frame(left: i32, top: i32, right: i32, bottom: i32) -> Frame {
        Frame {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_area_the_root_hands_over_decides_the_monitor() {
        let monitors = two_monitors();
        // The work area of the second monitor, in the logical units the root reports.
        let stage = Stage::within(rect(-1280, 0, 1280, 1024), &monitors).expect("a monitor");
        assert_eq!((stage.work.width(), stage.work.height()), (1280, 1024));
        // A work area less the taskbar on the primary one.
        let stage = Stage::within(rect(0, 0, 1920, 1040), &monitors).expect("a monitor");
        assert_eq!((stage.work.width(), stage.work.height()), (1920, 1040));
    }

    #[test]
    fn an_area_the_monitors_do_not_hold_is_no_stage() {
        assert!(Stage::within(rect(0, 0, 1920, 1040), &[]).is_none());
        assert!(Stage::within(rect(9000, 9000, 100, 100), &two_monitors()).is_none());
    }

    #[test]
    fn the_logical_area_is_read_in_the_scale_of_the_monitor_that_holds_it() {
        // A 200 % monitor right of the primary one starts at logical x 1920 and is 1920 wide.
        let monitors = [
            monitor(0, 0, 1920, 1080, 96),
            monitor(1920, 0, 3840, 2160, 192),
        ];
        let stage = Stage::within(rect(1920, 0, 1920, 1040), &monitors).expect("a monitor");
        assert_eq!(stage.dpi, 192);
        assert_eq!((stage.work.width(), stage.work.height()), (3840, 2080));
        let at = stage
            .card(&HUD_CARD, true, (300, 46))
            .expect("the card fits");
        assert!(at.left >= 1920 && at.right <= 1920 + 3840, "{at:?}");
    }

    #[test]
    fn the_text_room_is_the_cores_in_device_pixels() {
        let core = |width, height, thumbnail| {
            fit_card(&HUD_CARD, rect(0, 0, width, height), thumbnail, None).text_room as i32
        };
        let area = rect(0, 0, 1920, 1040);
        let plain = Stage::within(area, &[monitor(0, 0, 1920, 1080, 96)]).expect("a monitor");
        assert_eq!(plain.text_room(&HUD_CARD, true), core(1920, 1040, true));
        assert_eq!(plain.text_room(&HUD_CARD, false), core(1920, 1040, false));
        // At 200 % the work area is twice as many pixels and so is the room.
        let sharp = Stage::within(area, &[monitor(0, 0, 3840, 2160, 192)]).expect("a monitor");
        assert_eq!(sharp.text_room(&HUD_CARD, true), 2 * core(1920, 1040, true));
    }

    #[test]
    fn the_card_sits_at_the_cores_rect_on_the_given_area() {
        let stage = Stage::within(rect(-1280, 0, 1280, 1024), &two_monitors()).expect("a monitor");
        let core = fit_card(&HUD_CARD, rect(0, 0, 1280, 1024), true, Some((150, 23)))
            .card
            .expect("the card fits");
        let at = stage
            .card(&HUD_CARD, true, (150, 23))
            .expect("the card fits");
        // The second monitor starts at x -1280; the core's rect is relative to its work area.
        assert_eq!(
            at,
            frame(
                -1280 + core.x(),
                core.y(),
                -1280 + core.x() + core.width() as i32,
                core.y() + core.height() as i32
            )
        );
        // At 200 % the same card is twice as large in device pixels.
        let sharp = Stage::within(rect(0, 0, 1280, 1024), &[monitor(0, 0, 2560, 2048, 192)])
            .expect("a monitor");
        let big = sharp
            .card(&HUD_CARD, true, (300, 46))
            .expect("the card fits");
        assert_eq!(
            (big.right - big.left, big.bottom - big.top),
            (2 * core.width() as i32, 2 * core.height() as i32)
        );
    }

    #[test]
    fn a_window_whose_clear_room_starts_before_the_work_area_keeps_its_offset() {
        let stage = Stage::within(rect(0, 0, 960, 540), &[monitor(0, 0, 1920, 1080, 192)])
            .expect("a monitor");
        let (corner, _) = stage
            .window(|_| Some(rect(4, -7, 100, 100)))
            .expect("a frame");
        assert_eq!(corner, Point::new(8, -14));
    }

    #[test]
    fn a_card_the_core_finds_too_tall_is_not_placed() {
        let flat = Stage::within(rect(0, 0, 800, 60), &[monitor(0, 0, 800, 60, 96)]);
        assert_eq!(
            flat.expect("a monitor").card(&HUD_CARD, true, (100, 40)),
            None
        );
    }
}
