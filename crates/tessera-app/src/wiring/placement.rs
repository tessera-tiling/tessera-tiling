// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a window or the HUD sits: the open-windows listing and the HUD origin.
//!
//! The HUD card goes on the output that holds the focus, centred on it. The core picks
//! the screen ([`hud_origin`]) and the card's rect ([`centered_origin`]); both paths use
//! that one choice, so a HUD the window manager moves and a HUD that fits itself land
//! on the same rect. The move goes through the backend, not the toolkit: GTK 4 cannot
//! position a toplevel. `GeometrySubmit` (event-driven) is tried first; the synchronous
//! `GeometryRequest`, which every backend implements, answers when submit is
//! unsupported. The X11 detail stays in the backend crate.

use tessera_core::geometry::{HudOutput, Point, hud_origin};
use tessera_core::observed::{Observed, ObservedChange, Unobserved};
use tessera_ui::hud::{HUD_CARD, NativeWindow, centered_origin};
use tessera_ui::panel::frame_in;

use crate::wiring::*;

pub(in crate::wiring) mod open_windows;

const LOG_HUD_POINTER_UNREADABLE: &str = "log-debug-hud-pointer-unreadable";

impl App {
    /// Moves `hud` to the rect the core centres it at on [`Self::hud_area`]'s
    /// output. An output too small for the card is passed over for the next
    /// candidate.
    ///
    /// Returns whether the request was sent. A HUD the backend cannot move
    /// leaves it where the toolkit put it, and so does no connected output
    /// that fits it: placement is cosmetic, never an error.
    pub fn place_hud(&self, hud: NativeWindow) -> bool {
        let Some(area) = self.hud_work_area(Some((hud.width, hud.height))) else {
            return false;
        };
        let Some(origin) = centered_origin(&[area], centre(area), hud.width, hud.height) else {
            return false;
        };
        let Some(target) = Rect::new(origin.x, origin.y, hud.width, hud.height) else {
            return false;
        };
        self.move_own_window(hud, target)
    }

    /// Moves the shortcuts panel to the frame the core gives it in `area`.
    /// Returns whether the request was sent, as [`Self::place_hud`] does.
    pub fn place_panel(&self, panel: NativeWindow, area: Rect) -> bool {
        frame_in(area, panel.width, panel.height)
            .is_some_and(|target| self.move_own_window(panel, target))
    }

    fn move_own_window(&self, own: NativeWindow, target: Rect) -> bool {
        let window = WindowId::new(own.id);
        // An event-driven backend takes the order without blocking the loop;
        // the synchronous request is only for one that has no submit.
        match self
            .backend
            .geometry_submit()
            .and_then(|facet| facet.submit(window, target))
        {
            Ok(()) => true,
            Err(BackendError::UnsupportedOperation { .. }) => self
                .backend
                .geometry_request()
                .and_then(|facet| facet.request(window, target))
                .is_ok(),
            Err(_) => false,
        }
    }

    /// The work area the HUD belongs on, for a surface that fits itself. The
    /// core's [`hud_origin`] picks the output; see `Self::hud_work_area`.
    pub fn hud_area(&self) -> Option<Rect> {
        self.hud_work_area(None)
    }

    /// What the HUD strategy asks before every show: [`Self::hud_area`] of
    /// `session`. `None` while the session is busy or no output is connected;
    /// the strategy then shows nothing.
    pub fn hud_area_source(session: &Rc<RefCell<Self>>) -> impl Fn() -> Option<Rect> + 'static {
        let session = Rc::clone(session);
        move || session.try_borrow().ok()?.hud_area()
    }

    /// The work area [`hud_origin`] picks across connected outputs.
    fn hud_work_area(&self, card: Option<(u32, u32)>) -> Option<Rect> {
        let outputs = self.backend.output_enumeration().ok()?.outputs().ok()?;
        let work_areas = self.state.work_areas();
        let focused_output = self.state.focused_output();
        let candidates: Vec<HudOutput> = outputs
            .into_iter()
            .filter(|output| output.connected)
            .filter_map(|output| {
                let frame = output.frame?;
                let id = self.translator.output_id(output.output);
                let work_area = id
                    .and_then(|id| work_areas.get(&id).copied())
                    .unwrap_or(frame);
                Some(HudOutput {
                    id,
                    frame,
                    work_area,
                    focused: id.is_some() && id == focused_output,
                    primary: output.primary,
                })
            })
            .collect();
        let window = self
            .state
            .active_window()
            .and_then(|window| self.state.window(window)?.observed.frame);
        let windows = self
            .state
            .windows
            .values()
            .filter(|window| {
                self.state
                    .effective_membership(window)
                    .contains(self.state.workspace)
            })
            .map(|window| (window.output(), self.state.window_placement(window).class()));
        hud_origin(&candidates, windows, window, self.hud_pointer(), card)
    }

    /// Tells the session which output the pointer is on, or that it cannot
    /// tell, so the scope of the next command reads it from the session.
    pub(in crate::wiring) fn observe_pointer_output(&mut self) {
        let output = match self
            .hud_pointer()
            .and_then(|point| self.state.output_at(point))
        {
            Some(output) => Observed::Known(output),
            None => Observed::Unknown(Unobserved::Unread),
        };
        self.state.observe(ObservedChange::PointerOutput(output));
    }

    /// Where the pointer is, for [`hud_origin`]. A backend that cannot tell
    /// is no failure: the step is skipped. A read that fails is traced, so a
    /// broken backend does not look like a missing pointer.
    pub(in crate::wiring) fn hud_pointer(&self) -> Option<Point> {
        match self
            .backend
            .pointer_position()
            .and_then(|facet| facet.pointer())
        {
            Ok(point) => Some(point),
            Err(BackendError::UnsupportedOperation { .. }) => None,
            Err(error) => {
                tracing::debug!(%error, "{}", self.localizer().text(LOG_HUD_POINTER_UNREADABLE));
                None
            }
        }
    }
}

/// The point a HUD card is centred around, using [`HUD_CARD`]'s vertical position.
fn centre(area: Rect) -> Point {
    let vertical_offset =
        (u64::from(area.height()) * u64::from(HUD_CARD.vertical_center_percent) / 100) as u32;
    Point::new(
        area.x().saturating_add_unsigned(area.width() / 2),
        area.y().saturating_add_unsigned(vertical_offset),
    )
}
