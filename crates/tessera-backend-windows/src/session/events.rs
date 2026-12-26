// SPDX-License-Identifier: GPL-3.0-or-later
//! Event intake: system events mapped to backend events, and the pick lifecycle they end.

use tessera_backend::{BackendError, BackendEvent, BackendOperation, PointerPosition, ShellEvent};

use super::WindowsUser32Session;
use super::geometry::LogicalFrame;
use super::snapshot::{metadata_of, sticky_of, window_state};
use crate::client::Win32Client;
use crate::types::{Hwnd, ShowState, WinEvent};
use tessera_core::geometry::Rect;
use tessera_core::observed::{Observed, Unobserved};

/// A title bar move can snap to a different size after button-up. Only a
/// border grab can establish a resize without a live button sample.
#[derive(Default)]
pub(super) struct MoveSize {
    start: Option<LogicalFrame>,
    border: bool,
    resized: Option<Rect>,
}

impl MoveSize {
    fn changed_size(&self, current: LogicalFrame) -> bool {
        // DPI transitions alone can change the size requested by the application.
        self.start.is_some_and(|start| {
            current.dpi == start.dpi
                && tessera_backend::events::drag::size_differs(start.rect, current.rect)
        })
    }

    /// A pull at an edge leaves a corner in its place. A window that Windows restores when its
    /// title bar is dragged leaves none, and from then on the gesture is a move.
    fn follow(&mut self, current: LogicalFrame) {
        let moves = self
            .start
            .is_some_and(|start| current.dpi == start.dpi && !keeps_a_corner(start, current));
        if moves && !self.border {
            self.start = None;
        }
    }
}

/// Rounding to logical pixels can shift the far edges by one.
fn keeps_a_corner(start: LogicalFrame, now: LogicalFrame) -> bool {
    let (start, now) = (start.rect, now.rect);
    let near = |a: i64, b: i64| a.abs_diff(b) <= 1;
    let far = |from: i32, size: u32| i64::from(from) + i64::from(size);
    let left = near(start.x().into(), now.x().into());
    let right = near(far(start.x(), start.width()), far(now.x(), now.width()));
    let top = near(start.y().into(), now.y().into());
    let bottom = near(far(start.y(), start.height()), far(now.y(), now.height()));
    (left || right) && (top || bottom)
}

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    pub(super) fn read_events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let client_gone = self.end_expired_pick();
        let drained = self
            .client
            .drain_events()
            .map_err(|e| e.backend_error(BackendOperation::WindowObserve))?;
        for event in drained {
            let lost = matches!(event, WinEvent::Lost);
            if let Some(mapped) = self.map_event(event) {
                self.pipeline.push(mapped);
            }
            if lost && self.pick_lost_with_its_client() {
                self.pipeline.push(BackendEvent::PickCancelled);
            }
        }
        // The drained queue came first: a click in it already ended the pick.
        if client_gone && self.pick.take().is_some() {
            self.pipeline.push(BackendEvent::PickCancelled);
        }
        // Whether the loss came from the system (`WinEvent::Lost`) or from the backlog
        // overflowing, the pipeline owes the app a snapshot after it.
        Ok(self.pipeline.drain())
    }

    fn motion(&self, h: Hwnd) -> Option<BackendEvent> {
        let window = h.to_window_id();
        let raw = self.client.get_dwm_extended_frame_bounds(h).ok()?;
        let current = self.window_frame_to_logical(raw).ok()?;
        let frame = current.rect;
        let mut held = self.held.borrow_mut();
        if let Some(gesture) = held.observations(window) {
            if self.client.get_window_show_state(h).ok()? == ShowState::Minimized {
                held.forget(window);
                return None;
            }
            gesture.follow(current);
            if gesture.resized.is_some()
                || (gesture.changed_size(current)
                    && (gesture.border || self.client.mouse_button_down()))
            {
                gesture.resized = Some(frame);
                return Some(BackendEvent::WindowResizedByMouse { window, frame });
            }
        }
        Some(held.moved(window, frame))
    }

    fn release(&self, h: Hwnd) -> Option<BackendEvent> {
        let window = h.to_window_id();
        let mut held = self.held.borrow_mut();
        let gesture = held.observations(window)?;
        if matches!(
            self.client.get_window_show_state(h),
            Ok(ShowState::Minimized) | Err(crate::error::Win32CallError::WindowGone(_))
        ) {
            held.forget(window);
            return None;
        }
        if gesture.resized.is_some() || gesture.border {
            // The final location event may be missing. Sample once more before dropping the hold.
            let current = self
                .client
                .get_dwm_extended_frame_bounds(h)
                .ok()
                .and_then(|raw| self.window_frame_to_logical(raw).ok());
            let resized = current
                .filter(|frame| gesture.resized.is_some() || gesture.changed_size(*frame))
                .map(|frame| frame.rect)
                .or(gesture.resized);
            if let Some(frame) = resized {
                held.forget(window);
                return Some(BackendEvent::WindowResizedByMouse { window, frame });
            }
        }
        let at = self.pointer().ok().map(|point| (point.x, point.y));
        held.ended(window, at)
    }

    /// Turns one system event into the backend event it means; `None` when it means nothing now
    /// (a hotkey id Tessera does not own, a window that cannot be reread).
    fn map_event(&self, event: WinEvent) -> Option<BackendEvent> {
        let epoch = self.pipeline.epoch();
        Some(match event {
            WinEvent::Created(h) => ShellEvent::Entered(h.to_window_id()).into_backend_event(epoch),
            // The shell hides windows of another virtual desktop by cloaking them: to the session
            // they leave and enter the inventory, which is what triggers the relayout.
            WinEvent::Destroyed(h) | WinEvent::Cloaked(h) => {
                self.held.borrow_mut().forget(h.to_window_id());
                ShellEvent::Left(h.to_window_id()).into_backend_event(epoch)
            }
            WinEvent::Foreground(h) => {
                ShellEvent::Foreground(h.map(Hwnd::to_window_id)).into_backend_event(epoch)
            }
            WinEvent::DragStarted(h) | WinEvent::DragStartedAt(h, ..) => {
                let (raw, border) = match event {
                    WinEvent::DragStartedAt(_, frame, pointer) => {
                        // RECT excludes right and bottom. Include the last visible pixel
                        // even without invisible borders. The top can be the title bar.
                        let border = pointer.is_some_and(|p| {
                            p.x <= frame.left
                                || p.x >= frame.right.saturating_sub(1)
                                || p.y >= frame.bottom.saturating_sub(1)
                        });
                        (Some(frame), border)
                    }
                    _ => (self.client.get_dwm_extended_frame_bounds(h).ok(), false),
                };
                let start = raw.and_then(|r| self.window_frame_to_logical(r).ok());
                self.held.borrow_mut().hold(
                    h.to_window_id(),
                    MoveSize {
                        start,
                        border,
                        resized: None,
                    },
                );
                return None;
            }
            WinEvent::Moved(h) => return self.motion(h),
            WinEvent::DragEnded(h) => return self.release(h),
            WinEvent::StateChanged(h) => {
                let shown = self.client.get_window_show_state(h).ok()?;
                if shown == ShowState::Minimized {
                    self.held.borrow_mut().forget(h.to_window_id());
                }
                let fullscreen = match self.client.get_window_rect(h) {
                    Ok(rect) => {
                        let monitor = self.desktop_layout().ok().and_then(|layout| {
                            Self::monitor_for_raw_rect(layout.placed(), rect)
                                .map(|placed| placed.monitor.monitor_rect)
                        });
                        self.read_fullscreen(h, rect, monitor)
                    }
                    Err(_) => Observed::Unknown(Unobserved::Unread),
                };
                BackendEvent::WindowStateChanged {
                    window: h.to_window_id(),
                    state: window_state(
                        shown == ShowState::Minimized,
                        shown == ShowState::Maximized,
                        fullscreen,
                        self.client
                            .window_desktop(h)
                            .map_or(Observed::Unknown(Unobserved::Unread), sticky_of),
                    ),
                }
            }
            WinEvent::Uncloaked(h) => {
                ShellEvent::Entered(h.to_window_id()).into_backend_event(epoch)
            }
            WinEvent::Renamed(h) => {
                ShellEvent::Retitled(h.to_window_id()).into_backend_event(epoch)
            }
            WinEvent::DisplayChanged => {
                *self.monitors_cache.borrow_mut() = None;
                ShellEvent::DisplayChanged.into_backend_event(epoch)
            }
            WinEvent::Hotkey(id) => {
                let action = self.hotkeys.borrow().iter().find(|(i, _)| *i == id)?.1;
                BackendEvent::ShortcutTriggered(action)
            }
            WinEvent::PickEnded(window) => {
                // A pick that already ended (its client was lost) owes nothing more.
                self.pick.take()?;
                self.pick_outcome(window)
            }
            WinEvent::Lost => {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::WINDOWS_SLUG,
                    &"the system reported lost hook events: the inventory is re-read",
                );
                self.held.borrow_mut().clear();
                *self.monitors_cache.borrow_mut() = None;
                ShellEvent::Lost.into_backend_event(epoch)
            }
            WinEvent::ShellRestarted => {
                tessera_backend::trace::log_integration_restored(
                    crate::adapter::WINDOWS_SLUG,
                    &"the shell restarted: a new session epoch, the inventory is re-read",
                );
                self.held.borrow_mut().clear();
                *self.monitors_cache.borrow_mut() = None;
                // A new epoch invalidates everything the app holds; the pipeline leads the next
                // drain with the restart and drops what the old shell queued.
                self.pipeline.restart();
                return None;
            }
        })
    }

    /// The one event that ends a pick: the click's window when it is one the session lists
    /// (visible, manageable, as `snapshot` would list it), else a cancel (a click on the desktop,
    /// the taskbar or a window Tessera leaves alone).
    fn pick_outcome(&self, clicked: Option<Hwnd>) -> BackendEvent {
        let listed = clicked.and_then(|hwnd| {
            let records = self.client.enum_windows().ok()?;
            records
                .into_iter()
                .find(|record| record.hwnd == hwnd && record.is_visible)
        });
        match listed {
            Some(record) => {
                let window = record.hwnd.to_window_id();
                // The app reads the class and title of the picked window right after the event.
                self.metadata_cache.borrow_mut().insert(
                    window,
                    metadata_of(&record, self.client.window_metadata(record.hwnd)),
                );
                BackendEvent::WindowPicked { window }
            }
            None => BackendEvent::PickCancelled,
        }
    }

    /// Asks the client to end a pick whose deadline passed; the client's `PickEnded` then reports
    /// the cancel. A click that already happened is in the queue ahead of it and wins. Returns
    /// whether the client could not be asked (its pump died without `WinEvent::Lost`), which then
    /// never reports the end.
    fn end_expired_pick(&self) -> bool {
        self.pick
            .get()
            .is_some_and(|deadline| deadline.has_passed(self.clock.now()))
            && self.client.cancel_pick().is_err()
    }

    /// After `WinEvent::Lost`: whether the running pick ended with its client, which then never
    /// reports it. A client that still answers ends the pick itself with `PickEnded(None)`.
    fn pick_lost_with_its_client(&self) -> bool {
        self.pick.get().is_some()
            && self.client.cancel_pick().is_err()
            && self.pick.take().is_some()
    }
}
