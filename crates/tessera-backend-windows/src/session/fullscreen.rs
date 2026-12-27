// SPDX-License-Identifier: GPL-3.0-or-later
//! Real OS fullscreen: a borderless window covering its monitor.
//!
//! Entering strips the decorations (`WS_OVERLAPPEDWINDOW` to
//! `WS_POPUP | WS_VISIBLE`, saving the old style) and places the window over
//! the full monitor rect (taskbar included) at the top of the Z order without
//! stealing activation. Leaving restores the saved style and re-places the
//! current frame so the change takes effect; the tile frame itself lands
//! through the normal geometry path right after. Only windows Tessera placed
//! in the mode are ever taken out of it: a foreign fullscreen window (the
//! user's own F11) has no saved style and answers `NoOp`.
//!
//! Both directions are one [`Mechanism`] driven by the shared driver: the request writes the
//! style and the frame, the observation reads them back, and the driver's judge alone decides
//! whether the mode was applied. A saved style is dropped only once a leave is confirmed, so a
//! leave the window did not take can be asked again.

use std::collections::HashMap;

use tessera_backend::driver::{Judgment, Mechanism, OperationContext, RequestDecision, drive};
use tessera_backend::facets::{RequestStatus, WindowFullscreen, WindowStateOutcome};
use tessera_backend::operation::OperationResult;
use tessera_backend::{BackendError, BackendOperation};
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, Unobserved};

use super::super::WindowsUser32Session;
use crate::client::Win32Client;
use crate::contracts::short_circuit_from_error;
use crate::error::Win32CallError;
use crate::types::{BORDERLESS_STYLE, Hwnd, RawRect, ShowState};

/// The saved styles of windows Tessera placed in the real fullscreen mode.
pub(crate) type FullscreenStyles = HashMap<WindowId, u32>;

/// What a fullscreen request wrote, and so what its read-back must show.
#[derive(Clone, Copy, Debug)]
enum FullscreenSent {
    /// Borderless over this physical monitor rect.
    Enter { target: RawRect },
    /// This saved style back.
    Leave { style: u32 },
}

/// The style and visible frame read back after the write.
#[derive(Clone, Copy, Debug)]
struct FullscreenRead {
    style: u32,
    bounds: RawRect,
}

impl FullscreenSent {
    /// Whether `read` shows what was written.
    fn reached(self, read: FullscreenRead) -> bool {
        use tessera_backend::facets::fullscreen_write_reached;
        match self {
            Self::Enter { target } => {
                fullscreen_write_reached(read.style == BORDERLESS_STYLE, Some(target), read.bounds)
            }
            Self::Leave { style } => {
                fullscreen_write_reached(read.style == style, None, read.bounds)
            }
        }
    }
}

/// One enter or leave of the real fullscreen mode.
struct FullscreenMutation<'a, C: Win32Client + 'static> {
    session: &'a WindowsUser32Session<C>,
    window: WindowId,
    hwnd: Hwnd,
    fullscreen: bool,
}

impl<C: Win32Client + 'static> FullscreenMutation<'_, C> {
    fn read(&self) -> Result<FullscreenRead, Win32CallError> {
        Ok(FullscreenRead {
            style: self.session.client.window_style(self.hwnd)?,
            bounds: self
                .session
                .client
                .get_dwm_extended_frame_bounds(self.hwnd)?,
        })
    }

    fn no_op(&self) -> RequestDecision<FullscreenSent, WindowStateOutcome> {
        RequestDecision::ShortCircuit(Judgment::Applied(WindowStateOutcome {
            window: self.window,
            status: RequestStatus::NoOp,
        }))
    }

    fn enter(&self) -> Result<RequestDecision<FullscreenSent, WindowStateOutcome>, BackendError> {
        let target = self.session.fullscreen_target(self.hwnd)?;
        let sent = FullscreenSent::Enter { target };
        let before = match self.read() {
            Ok(before) => before,
            Err(err) => return short_circuit_from_error(self.session, err),
        };
        if sent.reached(before) {
            return Ok(self.no_op());
        }
        // A window already holding a saved style keeps it: what was saved is the style it had
        // before Tessera first touched it.
        self.session
            .fullscreen_styles
            .borrow_mut()
            .entry(self.window)
            .or_insert(before.style);
        let written = self.session.unless_hung(self.hwnd, || {
            self.session
                .client
                .set_window_style(self.hwnd, BORDERLESS_STYLE)?;
            self.session
                .client
                .set_window_frame_topmost(self.hwnd, target)
        });
        match written {
            Ok(()) => Ok(RequestDecision::Continue(sent)),
            Err(err) => short_circuit_from_error(self.session, err),
        }
    }

    fn leave(&self) -> Result<RequestDecision<FullscreenSent, WindowStateOutcome>, BackendError> {
        let Some(style) = self
            .session
            .fullscreen_styles
            .borrow()
            .get(&self.window)
            .copied()
        else {
            return Ok(self.no_op());
        };
        let written = self.session.unless_hung(self.hwnd, || {
            self.session.client.set_window_style(self.hwnd, style)?;
            let bounds = self
                .session
                .client
                .get_dwm_extended_frame_bounds(self.hwnd)?;
            self.session
                .client
                .set_window_frame_topmost(self.hwnd, bounds)
        });
        match written {
            Ok(()) => Ok(RequestDecision::Continue(FullscreenSent::Leave { style })),
            Err(err) => short_circuit_from_error(self.session, err),
        }
    }
}

impl<C: Win32Client + 'static> Mechanism for FullscreenMutation<'_, C> {
    type Sent = FullscreenSent;
    type Observed = FullscreenRead;
    type Outcome = WindowStateOutcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        if self.fullscreen {
            self.enter()
        } else {
            self.leave()
        }
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        match self.read() {
            Ok(read) => Ok(Some(read)),
            // A window gone or a failed call is an error; a refused read observed nothing.
            Err(err @ (Win32CallError::WindowGone(_) | Win32CallError::ApiError { .. })) => {
                Err(err.backend_error(BackendOperation::WindowFullscreen))
            }
            Err(Win32CallError::AccessDenied | Win32CallError::Unresponsive(_)) => Ok(None),
        }
    }
}

/// `WS_CAPTION`: the title bar of a decorated window.
const WS_CAPTION: u32 = 0x00C0_0000;
/// `WS_THICKFRAME`: the sizing border of a decorated window.
const WS_THICKFRAME: u32 = 0x0004_0000;

/// Whether a window is in a fullscreen mode: no title bar or sizing border, and its window
/// rect is exactly its monitor rect. A maximized window keeps its decorations, so it never
/// matches.
pub(crate) fn covers_monitor_borderless(
    style: u32,
    window_rect: RawRect,
    monitor_rect: RawRect,
) -> bool {
    tessera_backend::facets::observed_fullscreen(
        style & (WS_CAPTION | WS_THICKFRAME) != 0,
        window_rect == monitor_rect,
    )
}

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    /// Whether `window` is one Tessera placed in the real fullscreen mode.
    pub(crate) fn is_fullscreen(&self, window: WindowId) -> bool {
        self.fullscreen_styles.borrow().contains_key(&window)
    }

    /// Whether `hwnd` is fullscreen, for any window: one Tessera placed in the mode, or one
    /// the user made fullscreen itself. Unread when its style or monitor cannot be read.
    pub(crate) fn read_fullscreen(
        &self,
        hwnd: Hwnd,
        window_rect: RawRect,
        monitor_rect: Option<RawRect>,
    ) -> Observed<bool> {
        if self.is_fullscreen(hwnd.to_window_id()) {
            return Observed::Known(true);
        }
        match (self.client.window_style(hwnd), monitor_rect) {
            (Ok(style), Some(monitor)) => {
                Observed::Known(covers_monitor_borderless(style, window_rect, monitor))
            }
            _ => Observed::Unknown(Unobserved::Unread),
        }
    }

    /// Forgets tracked windows the system no longer lists, so a closed window
    /// never keeps a saved style.
    pub(crate) fn prune_fullscreen(&self, listed: &[Hwnd]) {
        self.fullscreen_styles
            .borrow_mut()
            .retain(|window, _| listed.contains(&Hwnd::from_window_id(*window)));
    }

    /// The full physical rect of the monitor holding `hwnd`'s visible frame.
    fn fullscreen_target(&self, hwnd: Hwnd) -> Result<RawRect, BackendError> {
        let bounds = match self.client.get_dwm_extended_frame_bounds(hwnd) {
            Ok(bounds) => bounds,
            Err(Win32CallError::WindowGone(_)) => {
                return Err(BackendError::WindowGone {
                    window: hwnd.to_window_id(),
                });
            }
            Err(err) => return Err(err.backend_error(BackendOperation::WindowFullscreen)),
        };
        let layout = self.desktop_layout()?;
        WindowsUser32Session::<C>::monitor_for_raw_rect(layout.placed(), bounds)
            .map(|placed| placed.monitor.monitor_rect)
            .ok_or_else(|| BackendError::malformed("monitors", "no monitor holds the window"))
    }
}

impl<C: Win32Client + 'static> WindowFullscreen for WindowsUser32Session<C> {
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let hwnd = Hwnd::from_window_id(window);
        // A maximized window ignores the frame it is given: restore first, the
        // same order the tile path uses before placing a frame.
        if fullscreen
            && let Ok(state) = self.client.get_window_show_state(hwnd)
            && tessera_backend::facets::restore_before_fullscreen(state == ShowState::Normal)
            && let Err(err) = self.unless_hung(hwnd, || self.client.show_window_restore(hwnd))
        {
            return self.map_call_error(err);
        }
        let result = drive(
            FullscreenMutation {
                session: self,
                window,
                hwnd,
                fullscreen,
            },
            OperationContext::immediate(self.clock.as_ref()),
            |sent, observed| match observed {
                Some(read) if sent.reached(read) => Judgment::Applied(WindowStateOutcome {
                    window,
                    status: RequestStatus::Executed,
                }),
                _ => Judgment::Unconfirmed,
            },
        )?;
        // A confirmed leave has nothing left to restore.
        if !fullscreen && matches!(result, OperationResult::Applied { .. }) {
            self.fullscreen_styles.borrow_mut().remove(&window);
        }
        Ok(result)
    }
}
