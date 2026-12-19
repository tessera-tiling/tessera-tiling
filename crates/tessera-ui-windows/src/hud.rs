// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 HUD: [`WinUiSessionHud`] plays the core's HUD timeline on the shell's HUD window,
//! and a peer answers the [`HudSurface`] port.

use crate::peers::WinUiPeer;
use std::time::Duration;
use tessera_core::geometry::{Point, Rect};
use tessera_ui::HudSurface;
use tessera_ui::hud::{HUD_CARD, HudPlacement, HudStep, HudTimeline};
use tessera_ui::toolkit::component::Tree;

impl HudSurface for WinUiPeer {
    fn place_within(&self, _area: Rect) {}

    fn show(&self, _tree: &Tree) {}

    fn destroy(&self) {}

    fn set_timeout(&self, _timeout: Duration) {}

    fn placement(&self) -> HudPlacement {
        HudPlacement::Unsupported
    }
}

/// Session-scoped HUD peer model: the toolkit-side drawing and animation state of the
/// WinUI overlay card, dispatched at app open.
///
/// Boot limitation: these peers are unavailable until the first app open in this logon
/// session. Before [`WinUiSessionHud::dispatch`] runs, [`WinUiSessionHud::show`] is a
/// no-op and [`WinUiSessionHud::is_available`] is false: a modal asked for at tray-only
/// boot fails closed (no card, no silent timer), never with a half-drawn surface. The
/// tray icon and its menu stay served by the Win32 loop until the cutover.
///
/// Upstream seam: when a supported boot-alive primitive lands (app-level keep-alive or
/// hidden owner window in `windows-reactor`), call `dispatch` from the tray-boot path
/// instead of the app-open path. Nothing else changes: the timeline, placement and
/// generation logic below are lifetime-agnostic.
pub struct WinUiSessionHud {
    timeline: HudTimeline,
    generation: u64,
    dispatched: bool,
}

impl WinUiSessionHud {
    /// A hidden card with the core's [`HUD_CARD`] tokens and `timeout` hold.
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeline: HudTimeline::new(HUD_CARD, timeout),
            generation: 0,
            dispatched: false,
        }
    }

    /// Marks the app-open dispatch that serves these peers. See the seam note above.
    pub fn dispatch(&mut self) {
        self.dispatched = true;
    }

    /// Whether an app open dispatched these peers; false fails [`show`](Self::show) closed.
    pub const fn is_available(&self) -> bool {
        self.dispatched
    }

    /// How many notices reached the card; a second notice before the first hides
    /// restarts the timeline instead of letting the old expiry hide the new card.
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Starts (or restarts) the fade-in; no-op before [`dispatch`](Self::dispatch).
    pub fn show(&mut self) {
        if !self.dispatched {
            return;
        }
        self.generation = self.generation.wrapping_add(1);
        self.timeline.trigger();
    }

    /// Hides the card immediately.
    pub fn hide(&mut self) {
        self.timeline.hide();
    }

    /// Advances the fade/hold lifecycle by `dt`.
    pub fn advance(&mut self, dt: Duration) -> HudStep {
        self.timeline.advance(dt)
    }

    /// Current opacity in `0.0..=1.0`, eased on `cubic-bezier(0,0,0.58,1)`.
    pub fn opacity(&self) -> f64 {
        self.timeline.opacity()
    }

    /// Current uniform scale, from 96% to 100% while fading in.
    pub fn scale(&self) -> f64 {
        self.timeline.scale()
    }

    /// Whether the card is fading in or holding (and dispatched).
    pub fn is_visible(&self) -> bool {
        self.dispatched && self.timeline.is_visible()
    }

    /// Top-left of a `width` by `height` card on the monitor work `area`: centered
    /// across, card center at 44% of the area height, clamped inside; `None` when the
    /// card does not fit. Mirrors the core's placer for [`HUD_CARD`].
    pub fn card_origin(area: Rect, width: u32, height: u32) -> Option<Point> {
        if width == 0 || height == 0 || width > area.width() || height > area.height() {
            return None;
        }
        let center_y =
            (u64::from(area.height()) * u64::from(HUD_CARD.vertical_center_percent) / 100) as i32;
        let x = area.x() + ((area.width() - width) / 2) as i32;
        let y = (area.y() + center_y - (height / 2) as i32)
            .max(area.y())
            .min(area.y() + (area.height() - height) as i32);
        Some(Point::new(x, y))
    }
}

#[cfg(test)]
mod tests;
