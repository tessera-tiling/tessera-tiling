// SPDX-License-Identifier: GPL-3.0-or-later
//! One drain of the X11 event queue, folded into semantic events.

use super::*;
use tessera_backend::DragStep;
use tessera_backend::events::drag::{hover_may_be_considered, hover_may_focus};
use tessera_backend::events::drag::{moved_between, size_differs};

mod retention;

/// X11 can auto-repeat as presses alone or a release/press at the same time.
#[derive(Default)]
pub(super) struct GuideKey {
    down: Option<u8>,
    released: Option<(u8, u32)>,
}
impl GuideKey {
    fn press(&mut self, code: u8, time: u32) -> bool {
        let repeat = self.down == Some(code) || self.released == Some((code, time));
        self.down = Some(code);
        self.released = None;
        !repeat
    }

    fn press_action(
        &mut self,
        policy: Option<tessera_backend::HotkeyRepeatPolicy>,
        action: tessera_backend::ShortcutAction,
        code: u8,
        time: u32,
    ) -> bool {
        policy.is_none_or(|policy| !policy.suppresses(action)) || self.press(code, time)
    }
    fn release(&mut self, code: u8, time: u32) {
        if self.down == Some(code) {
            self.down = None;
            self.released = Some((code, time));
        }
    }
}

/// Tags a failed read with the observation stage it belongs to, so every
/// decoder error carries its own stage.
pub(crate) fn failed_at(
    stage: ObservationStage,
) -> impl FnOnce(BackendError) -> ObservationFailure {
    move |error| ObservationFailure {
        stage,
        detail: error.to_string(),
    }
}

/// Accumulator for one drain of the X11 event queue.
///
/// The drain owns the events handed back to the core, the deferred refresh
/// flag, the pointer and the protocol button mask.
/// Keeping them in the drain lets each event-family decoder borrow the session
/// state for the length of one notification instead of one whole drain.
#[derive(Default)]
#[doc(hidden)]
pub struct EventDrain {
    pub events: Vec<BackendEvent>,
    pub failures: Vec<ObservationFailure>,
    pub refresh: bool,
    pub button_mask: u16,
    /// Where the pointer was when the drain began.
    pub pointer: Option<(i32, i32)>,
}

impl Xfwm4Session {
    /// Drains the connection queue once and folds it into semantic events.
    ///
    /// The queue is read to exhaustion in one pass, so no caller observes a
    /// half-drained connection; the pointer state is read once per drain.
    pub(crate) fn drain_event_queue(&self, drain: &mut EventDrain) -> Result<(), BackendError> {
        let pointer = self.query_pointer()?;
        drain.button_mask = pointer.mask.into();
        drain.pointer = Some((i32::from(pointer.root_x), i32::from(pointer.root_y)));

        loop {
            let peeked = self.peeked.borrow_mut().take();
            let event = match peeked {
                Some(event) => Some(event),
                None => self.connection.poll_for_event().map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowObserve,
                ))?,
            };
            let Some(event) = event else { break };
            // Before any decoder or the pick routing: a cached read must
            // never survive the event that changed it.
            {
                let mut inner = self.inner.borrow_mut();
                inner.read_cache.observe(&event);
                inner.root_reads.observe(&event, self.root, self.atoms.edid);
            }
            // Each decoder tags its own failed reads with their stage.
            let result = self.decode_event(event, drain);
            drain.record_stage(result);
        }
        self.expire_pick(drain);

        self.inner.borrow_mut().pressed_buttons = drain.button_mask;
        if !self
            .inner
            .borrow_mut()
            .lifecycle
            .poll(self.clock.now())
            .is_empty()
        {
            drain.refresh = true;
        }
        self.finish_drag(&pointer, drain);
        if drain.refresh {
            match self.refresh_window_events() {
                Ok(events) => drain.events.extend(events),
                Err(error) => drain
                    .failures
                    .push(failed_at(ObservationStage::WindowMetadata)(error)),
            }
        }
        let mut inner = self.inner.borrow_mut();
        let held = inner.drag.held_window();
        inner.controller.set_dragged(held);
        let settled =
            inner
                .controller
                .settle(&self.connection, self.root, &self.atoms, self.clock.now());
        drop(inner);
        match settled {
            Ok(settled) => drain
                .events
                .extend(settled.into_iter().map(BackendEvent::GeometryReconciled)),
            Err(error) => drain
                .failures
                .push(failed_at(ObservationStage::Settle)(error)),
        }
        self.focus_hovered_window(drain)?;
        Ok(())
    }

    /// Routes one notification to the decoder that owns its event family.
    fn decode_event(
        &self,
        event: x11rb::protocol::Event,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        use x11rb::protocol::Event as X11Event;
        // A pick in progress owns the pointer and Escape: what it consumes is
        // pick input, never a drag or a decoded event.
        if self.route_pick_event(&event, drain) {
            return Ok(());
        }
        self.inner
            .borrow_mut()
            .observe_event(&event, self.root, self.atoms.edid);
        match &event {
            X11Event::PropertyNotify(property) => self.decode_property_event(property, drain)?,
            X11Event::MapNotify(_) | X11Event::UnmapNotify(_) | X11Event::DestroyNotify(_) => {
                self.decode_lifecycle_event(&event, drain)?
            }
            X11Event::ConfigureNotify(configure) => {
                self.decode_configure_event(configure, drain)?
            }
            X11Event::EnterNotify(_)
            | X11Event::LeaveNotify(_)
            | X11Event::ButtonPress(_)
            | X11Event::ButtonRelease(_) => self.decode_pointer_event(&event, drain)?,
            X11Event::KeyRelease(key) => self
                .inner
                .borrow_mut()
                .guide_key
                .release(key.detail, key.time),
            X11Event::KeyPress(_)
            | X11Event::MappingNotify(_)
            | X11Event::XkbMapNotify(_)
            | X11Event::XkbNewKeyboardNotify(_)
            | X11Event::XkbStateNotify(_) => self.decode_keyboard_event(&event, drain)?,
            X11Event::RandrNotify(_) | X11Event::RandrScreenChangeNotify(_)
                if changes_outputs(&event, self.root, self.atoms.edid) =>
            {
                drain.events.push(BackendEvent::OutputsChanged)
            }
            _ => {}
        }
        Ok(())
    }

    /// A new window behind `_NET_SUPPORTING_WM_CHECK` is a restarted window manager: a new
    /// epoch, `SessionRestarted` leading this drain, and a re-read of every window.
    pub(crate) fn observe_wm_check(&self, drain: &mut EventDrain) -> Result<(), BackendError> {
        let Some(check) = ewmh::read_wm_check(&self.connection, self.root, &self.atoms)? else {
            return Ok(());
        };
        let mut inner = self.inner.borrow_mut();
        if inner.wm_check.observe(check).is_some() {
            inner.pipeline.restart();
            drain.events.extend(inner.pipeline.take_queued());
            drain.refresh = true;
        }
        Ok(())
    }

    /// Root EWMH properties and per-client metadata changes.
    fn decode_property_event(
        &self,
        property: &x11rb::protocol::xproto::PropertyNotifyEvent,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        if property.window == self.root {
            if property.atom == self.atoms.net_current_desktop {
                if let Some(index) =
                    ewmh::read_current_desktop(&self.connection, self.root, &self.atoms)
                        .map_err(failed_at(ObservationStage::WorkspaceData))?
                {
                    drain
                        .events
                        .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(index)));
                }
            } else if property.atom == self.atoms.net_active_window {
                let active = ewmh::read_active_window(&self.connection, self.root, &self.atoms)
                    .map_err(failed_at(ObservationStage::ActiveWindow))?;
                drain.events.push(BackendEvent::ActiveWindowChanged(active));
            } else if property.atom == self.atoms.net_client_list {
                drain.refresh = true;
            } else if property.atom == self.atoms.net_supporting_wm_check {
                self.observe_wm_check(drain)
                    .map_err(failed_at(ObservationStage::WorkspaceData))?;
            } else if property.atom == self.atoms.net_number_of_desktops
                || property.atom == self.atoms.net_desktop_names
            {
                let (workspace, _, _) = self
                    .workspace_data(&self.connection)
                    .map_err(failed_at(ObservationStage::WorkspaceData))?;
                drain.events.push(BackendEvent::WorkspaceChanged(workspace));
            }
            return Ok(());
        }

        // A window that becomes maximized keeps that state here: only the
        // application un-maximizes, for a window it is about to tile
        // (`WindowMaximize::unmaximize`).
        let id = WindowId::new(u64::from(property.window));
        let managed = {
            let mut inner = self.inner.borrow_mut();
            if inner.observed.contains_key(&id) {
                inner.controller.forget_rejection(id);
                if property.atom == self.atoms.gtk_frame_extents
                    || property.atom == self.atoms.net_frame_extents
                {
                    inner.controller.on_extents_changed(
                        &self.connection,
                        property.window,
                        id,
                        &self.atoms,
                        self.clock.now(),
                    );
                }
                true
            } else {
                false
            }
        };
        if managed && property.atom == self.atoms.net_wm_state {
            drain.refresh = true;
            // The snapshot's own read-back, so the event carries the state the snapshot reads.
            let current = ewmh::read_current_desktop(&self.connection, self.root, &self.atoms)
                .map_err(failed_at(ObservationStage::WorkspaceData))?;
            let active = tessera_core::workspace::active_workspace_or_first(current);
            match ewmh::read_window_state(
                &self.connection,
                property.window,
                &self.atoms,
                Some(active.raw()),
            ) {
                Ok(state) => drain
                    .events
                    .push(BackendEvent::WindowStateChanged { window: id, state }),
                // The destroy that follows reports a client gone mid-read.
                Err(BackendError::WindowGone { .. }) => {}
                Err(error) => return Err(failed_at(ObservationStage::WindowRead)(error)),
            }
        } else if managed {
            drain.refresh = true;
            drain.events.push(BackendEvent::WindowMetadataChanged(id));
        } else if property.atom == self.atoms.net_wm_window_type
            || property.atom == self.atoms.wm_normal_hints
        {
            // A filtered-out client may become manageable.
            drain.refresh = true;
        }
        // A dock is never tiled, so its struts arrive unmanaged; they still
        // move the work area of every output.
        if property.atom == self.atoms.net_wm_strut_partial
            || property.atom == self.atoms.net_wm_strut
        {
            drain.events.push(BackendEvent::OutputsChanged);
        }
        Ok(())
    }

    /// Map, unmap and destroy transitions; the debounce decides when they
    /// surface as semantic events.
    fn decode_lifecycle_event(
        &self,
        event: &x11rb::protocol::Event,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        match event {
            // Unmapping is not necessarily withdrawal: workspace switches and
            // minimization keep clients in _NET_CLIENT_LIST. The refresh is
            // deferred until the transition settles.
            x11rb::protocol::Event::MapNotify(map) => {
                let id = self.resolve_notified_id(map.window, map.override_redirect);
                self.inner
                    .borrow_mut()
                    .lifecycle
                    .on_map(id, self.clock.now());
            }
            x11rb::protocol::Event::UnmapNotify(unmap) => {
                let id = self.resolve_client_id(unmap.window);
                self.inner
                    .borrow_mut()
                    .lifecycle
                    .on_unmap(id, self.clock.now());
            }
            x11rb::protocol::Event::DestroyNotify(destroy) => {
                let id = self.resolve_client_id(destroy.window);
                let disappeared = {
                    let mut inner = self.inner.borrow_mut();
                    inner.lifecycle.on_destroy(id);
                    let disappeared = inner.observed.remove(&id).is_some();
                    inner.controller.clear_window(id);
                    inner.frames.remove(&id);
                    disappeared
                };
                if disappeared {
                    drain.events.push(BackendEvent::WindowDisappeared(id));
                }
                drain.refresh = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// Root resize notifications and per-client configure transitions.
    fn decode_configure_event(
        &self,
        configure: &x11rb::protocol::xproto::ConfigureNotifyEvent,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        if configure.window == self.root {
            drain.events.push(BackendEvent::OutputsChanged);
            return Ok(());
        }
        let id = self.resolve_notified_id(configure.window, configure.override_redirect);
        self.handle_configure_notify(id, configure, drain);
        Ok(())
    }

    /// Pointer notifications: hover candidates and button state.
    fn decode_pointer_event(
        &self,
        event: &x11rb::protocol::Event,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        match event {
            x11rb::protocol::Event::EnterNotify(enter)
                if enter.mode == x11rb::protocol::xproto::NotifyMode::NORMAL
                    && !mouse_filter::buttons_pressed(enter.state.into()) =>
            {
                let id = self.resolve_client_id(enter.event);
                self.inner
                    .borrow_mut()
                    .mouse
                    .should_focus(id, self.clock.now());
            }
            // `Inferior`: the pointer went into a child of this window, so it is
            // still over the client, and no `EnterNotify` will say so again.
            x11rb::protocol::Event::LeaveNotify(leave)
                if leave.detail != x11rb::protocol::xproto::NotifyDetail::INFERIOR =>
            {
                self.inner.borrow_mut().mouse.clear_hover();
            }
            x11rb::protocol::Event::ButtonPress(button) => drain.on_button_press(button.detail),
            x11rb::protocol::Event::ButtonRelease(button) => drain.on_button_release(button.detail),
            _ => {}
        }
        Ok(())
    }

    /// Shortcut chords and keyboard-layout changes.
    fn decode_keyboard_event(
        &self,
        event: &x11rb::protocol::Event,
        drain: &mut EventDrain,
    ) -> Result<(), ObservationFailure> {
        match event {
            x11rb::protocol::Event::KeyPress(key_press) => {
                let (capslock_mask, numlock_mask, scrolllock_mask) =
                    crate::hotkeys::keyboard_mapping(&self.connection)
                        .and_then(|mapping| {
                            crate::hotkeys::lock_modifier_masks(&self.connection, &mapping)
                        })
                        .map_err(failed_at(ObservationStage::LockModifierMasks))?;
                let clean_mods = keyboard::normalize_modifiers_with_caps(
                    u16::from(key_press.state),
                    capslock_mask,
                    numlock_mask,
                    scrolllock_mask,
                );
                let action = self
                    .inner
                    .borrow()
                    .grabs
                    .iter()
                    .find(|g| g.grab.keycode == key_press.detail && g.grab.modifiers == clean_mods)
                    .map(|g| g.grab.action);
                if let Some(action) = action {
                    if !self.inner.borrow_mut().guide_key.press_action(
                        tessera_backend::hotkey_repeat_policy(crate::adapter::XFWM4_SLUG),
                        action,
                        key_press.detail,
                        key_press.time,
                    ) {
                        return Ok(());
                    }
                    drain.events.push(BackendEvent::ShortcutTriggered(action));
                }
            }
            x11rb::protocol::Event::MappingNotify(_)
            | x11rb::protocol::Event::XkbMapNotify(_)
            | x11rb::protocol::Event::XkbNewKeyboardNotify(_) => {
                drain.events.push(BackendEvent::KeyboardLayoutChanged);
            }
            // The session selects GROUP_STATE alone; the bit check keeps the
            // arm correct should another state part be selected later.
            x11rb::protocol::Event::XkbStateNotify(state)
                if state
                    .changed
                    .contains(x11rb::protocol::xkb::StatePart::GROUP_STATE) =>
            {
                drain.events.push(BackendEvent::KeyboardLayoutChanged);
            }
            _ => {}
        }
        Ok(())
    }

    /// Surfaces the drop or the live resize once the last button is released.
    fn finish_drag(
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

    /// Emits the hover focus event when the pointer rested long enough.
    fn focus_hovered_window(&self, drain: &mut EventDrain) -> Result<(), BackendError> {
        let candidate = self.inner.borrow().mouse.candidate();
        let Some(window) = candidate else {
            return Ok(());
        };
        let (modal_blocks, observed) = {
            let inner = self.inner.borrow();
            (
                inner.modal_holds_input,
                inner.observed.contains_key(&window),
            )
        };
        let button_held = mouse_filter::buttons_pressed(drain.button_mask);
        if !hover_may_be_considered(modal_blocks, button_held, observed) {
            return Ok(());
        }
        // The hovered window can die between its EnterNotify and this read: it
        // stops being a hover target and the rest of the tick stands.
        let metadata = match self.window_metadata(window, None) {
            Ok(metadata) => metadata,
            Err(BackendError::WindowGone { .. }) => {
                self.inner.borrow_mut().mouse.clear_hover();
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        if metadata.is_some_and(|data| hover_may_focus(data.parent))
            && self
                .inner
                .borrow_mut()
                .mouse
                .should_focus(window, self.clock.now())
        {
            drain.events.push(BackendEvent::PointerEntered(window));
        }
        Ok(())
    }
}

impl Xfwm4Session {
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

#[cfg(test)]
mod guide_key_tests {
    #[test]
    fn shortcuts_panel_auto_repeat_is_not_a_second_press() {
        let mut key = super::GuideKey::default();
        assert!(key.press(61, 1));
        assert!(!key.press(61, 2));
        key.release(61, 3);
        assert!(!key.press(61, 3));
        key.release(61, 4);
        assert!(key.press(61, 16));
    }
    #[test]
    fn repeat_suppression_applies_only_to_the_shortcuts_guide() {
        let policy = tessera_backend::hotkey_repeat_policy(crate::adapter::XFWM4_SLUG);
        let mut key = super::GuideKey::default();

        assert!(key.press_action(
            policy,
            tessera_backend::ShortcutAction::ShowShortcuts,
            61,
            1,
        ));
        assert!(!key.press_action(
            policy,
            tessera_backend::ShortcutAction::ShowShortcuts,
            61,
            2,
        ));
        assert!(key.press_action(
            policy,
            tessera_backend::ShortcutAction::FocusClockwise,
            61,
            2,
        ));
        assert!(key.press_action(
            policy,
            tessera_backend::ShortcutAction::FocusClockwise,
            61,
            3,
        ));
    }
}
