// SPDX-License-Identifier: GPL-3.0-or-later
//! The mouse drag of a window as a drain sees it: the frame changes that feed the drag
//! tracker, and the steps it answers with.

use super::*;
use tessera_backend::DragStep;
use tessera_backend::events::drag::{moved_between, size_differs};

impl Xfwm4Session {
    /// Surfaces the drop or the live resize once the last button is released.
    pub(super) fn finish_drag(
        &self,
        pointer: &x11rb::protocol::xproto::QueryPointerReply,
        drain: &mut EventDrain,
    ) {
        let button_held = mouse_filter::buttons_pressed(drain.button_mask);
        let mut inner = self.inner.borrow_mut();
        let inner = &mut *inner;
        let point = Some((i32::from(pointer.root_x), i32::from(pointer.root_y)));
        let step = inner
            .drag
            .poll(button_held, || point, &inner.frames, self.clock.now());
        match step {
            Some(DragStep::Dropped { window, .. }) => {
                drain.events.push(mouse_filter::dropped_at(window, pointer));
                drain.refresh = true;
            }
            Some(DragStep::ResizeEnded { window, notified }) => {
                // The notifications can trail the live resize: the frame the window has at the
                // release is the user's, and the last one notified is only the fallback.
                let reader = crate::client::controller::XSession {
                    connection: &self.connection,
                    root: self.root,
                    atoms: &self.atoms,
                };
                let reread = tessera_backend::confirm::FrameReader::read(&reader, window)
                    .ok()
                    .flatten()
                    .map(|observed| observed.frame);
                let frame = tessera_backend::events::drag::resize_end_frame(notified, reread);
                inner.frames.insert(window, frame);
                drain
                    .events
                    .push(BackendEvent::WindowResizedByMouse { window, frame });
                drain.refresh = true;
            }
            Some(live) => push_live_drag(live, drain),
            None => {}
        }
    }

    #[doc(hidden)]
    pub fn handle_configure_notify(
        &self,
        id: WindowId,
        configure: &x11rb::protocol::xproto::ConfigureNotifyEvent,
        drain: &mut EventDrain,
    ) {
        let is_managed = self.inner.borrow().observed.contains_key(&id);
        if !is_managed {
            return;
        }
        let is_frame_window = configure.window != (id.raw() as u32);
        let frame = Rect::new(
            i32::from(configure.x),
            i32::from(configure.y),
            u32::from(configure.width),
            u32::from(configure.height),
        );
        let mut inner = self.inner.borrow_mut();
        let inner = &mut *inner;
        // The window manager answering a request of Tessera's while the
        // button is down, even with a clamped frame, is not the user's drag:
        // only a change no request explains moves the window under the pointer.
        // The client window's configure carries the client area, never the
        // frame, so only the frame window's event can be a drag.
        let now = self.clock.now();
        let own = !is_frame_window
            || frame.is_some_and(|frame| inner.controller.is_own_change(id, frame, now));
        let button_held = mouse_filter::buttons_pressed(drain.button_mask) && !own;
        if !button_held {
            drain.refresh = true;
        }
        let Some(frame) = frame.filter(|_| is_frame_window) else {
            return;
        };
        let previous = inner.frames.insert(id, frame);
        if !button_held {
            return;
        }
        if previous.is_none_or(|before| moved_between(before, frame) || size_differs(before, frame))
            && !inner.drag.external_change(id, previous, frame)
        {
            drain.refresh = true;
        }
        // The held window is decided now, so a request for it is suppressed from here on.
        if let Some(step) = inner
            .drag
            .poll(true, || drain.pointer, &inner.frames, self.clock.now())
        {
            push_live_drag(step, drain);
        }
    }
}

/// A drag step reported while the button is down: the move previewed, the resize followed.
fn push_live_drag(step: DragStep, drain: &mut EventDrain) {
    match step {
        DragStep::Moving { window, frame } => {
            drain
                .events
                .push(BackendEvent::WindowDragged { window, frame });
        }
        DragStep::Resizing { window, frame } => {
            tessera_backend::trace::log_event_detail(
                crate::adapter::XFWM4_SLUG,
                &format_args!("mouse resize in progress window={}", window.raw()),
            );
            drain
                .events
                .push(BackendEvent::WindowResizedByMouse { window, frame });
        }
        DragStep::Clicked(_) | DragStep::Dropped { .. } | DragStep::ResizeEnded { .. } => {}
    }
}
