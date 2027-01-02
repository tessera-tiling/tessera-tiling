// SPDX-License-Identifier: GPL-3.0-or-later
//! The [`AxClient`] implementation of [`MockAxClient`].

use std::collections::HashSet;
use std::time::Instant;

use crate::client::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxObservation, AxSink, AxWindowSnapshot, PickSink,
    ScreenWindow,
};
use crate::hotkeys::{HotkeyError, HotkeyRegistration, HotkeySink, KeyboardLayout, SystemHotkey};
use crate::{AxError, error::DisplayReadError};
use tessera_backend::WindowId;
use tessera_backend::facets::PickMachine;
use tessera_core::geometry::Rect;

use super::state::{DetachOnDrop, MockHotkey};
use super::{AxWriteAction, MockAxClient};

impl AxClient for MockAxClient {
    fn is_process_trusted(&self) -> bool {
        let mut guard = self.state();
        guard.trust_reads.pop_front().unwrap_or(guard.trusted)
    }

    fn supports_observation(&self) -> bool {
        self.state().observable
    }

    fn observe(&self, sink: AxSink) -> Option<AxObservation> {
        let mut guard = self.state();
        if !guard.observable {
            return None;
        }
        guard.sink.0 = Some(sink);
        Some(Box::new(DetachOnDrop(self.state.clone(), |state| {
            state.sink.0 = None;
        })))
    }

    fn left_button_down(&self) -> bool {
        self.state().pointer.0
    }

    fn any_button_down(&self) -> bool {
        self.state().any_button_down
    }

    fn pointer_location(&self) -> Option<(i32, i32)> {
        self.state().pointer.1
    }

    fn supports_pointer(&self) -> bool {
        self.state().pointer_supported
    }

    fn executable_path(&self, pid: u32) -> Option<String> {
        self.state().executable_paths.get(&pid).cloned()
    }

    fn screen_windows(&self) -> Option<Vec<ScreenWindow>> {
        self.state().screen_windows.clone()
    }

    fn supports_hotkeys(&self) -> bool {
        self.state().hotkeys_supported
    }

    fn register_hotkey(
        &self,
        key_code: u32,
        modifiers: u32,
        sink: HotkeySink,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        let mut guard = self.state();
        let held = guard.hotkeys_taken.contains(&(key_code, modifiers))
            || guard
                .hotkeys
                .live
                .iter()
                .any(|&(_, c, m, _)| (c, m) == (key_code, modifiers));
        if held {
            return Err(HotkeyError::Taken);
        }
        guard.hotkeys.next_id += 1;
        let id = guard.hotkeys.next_id;
        guard.hotkeys.live.push((id, key_code, modifiers, sink));
        Ok(HotkeyRegistration::new(MockHotkey(self.state.clone(), id)))
    }

    fn system_hotkeys(&self) -> Option<Vec<SystemHotkey>> {
        self.state().system_hotkeys.clone()
    }

    fn keyboard_layout(&self) -> Option<KeyboardLayout> {
        self.state().keyboard_layout.clone()
    }

    fn watch_keyboard_layout(&self, sink: HotkeySink) -> Option<AxObservation> {
        self.state().layout_sink.0 = Some(sink);
        Some(Box::new(DetachOnDrop(self.state.clone(), |state| {
            state.layout_sink.0 = None;
        })))
    }

    fn supports_pick(&self) -> bool {
        self.state().pick_supported
    }

    fn stage_manager_enabled(&self) -> bool {
        self.state().stage_manager
    }

    fn native_drag_tiling_enabled(&self) -> bool {
        self.state().native_drag_tiling
    }

    fn begin_pick(&self, sink: PickSink) -> Result<(), AxError> {
        let mut slot = self.pick.lock().expect("mock pick lock");
        if slot.sink.is_some() {
            return Err(AxError::Failure);
        }
        slot.sink = Some(sink);
        slot.machine = PickMachine::default();
        Ok(())
    }

    fn cancel_pick(&self) {
        self.cancel_pick_at(Instant::now());
    }

    fn warp_pointer(&self, x: i32, y: i32) -> Result<(), AxError> {
        let mut guard = self.state();
        guard.pointer_warp_calls += 1;
        if guard.fail_warp {
            return Err(AxError::Failure);
        }
        guard.pointer.1 = Some((x, y));
        Ok(())
    }

    fn displays(&self) -> Result<Vec<AxDisplaySnapshot>, DisplayReadError> {
        let mut guard = self.state();
        guard.displays_calls += 1;
        Ok(guard.displays.clone())
    }

    fn windows(&self) -> Result<Vec<AxWindowSnapshot>, AxError> {
        let hook = self.windows_hook.lock().expect("windows hook lock").clone();
        match hook {
            Some(hook) => (hook.0)(&|| self.read_windows()),
            None => self.read_windows(),
        }
    }

    fn foreign_windows_unreadable(&self) -> bool {
        self.state().foreign_unreadable
    }

    fn stale_windows(&self) -> HashSet<WindowId> {
        self.state().stale.clone()
    }

    fn tracked_windows(&self) -> Option<Vec<WindowId>> {
        let guard = self.state();
        Some(
            guard
                .windows
                .keys()
                .chain(&guard.unlisted)
                .copied()
                .collect(),
        )
    }

    fn window(&self, id: WindowId) -> Result<AxWindowSnapshot, AxError> {
        let mut guard = self.state();
        *guard.window_reads.entry(id).or_insert(0) += 1;
        guard.land_pending(id);
        guard
            .windows
            .get(&id)
            .cloned()
            .ok_or(AxError::InvalidUiElement)
    }

    fn is_attribute_settable(&self, id: WindowId, attr: AxAttribute) -> Result<bool, AxError> {
        let guard = self.state();
        if guard.main_query_fails && attr == AxAttribute::Main {
            return Err(AxError::CannotComplete);
        }
        let win = guard.windows.get(&id).ok_or(AxError::InvalidUiElement)?;
        Ok(win.settable_attributes.contains(&attr))
    }

    fn set_position(&self, id: WindowId, x: i32, y: i32) -> Result<(), AxError> {
        let mut guard = self.state();
        if !guard.trusted {
            return Err(AxError::ApiDisabled);
        }
        if let Some(error) = guard.fail_position {
            return Err(error);
        }
        let win = guard.windows.get(&id).ok_or(AxError::InvalidUiElement)?;
        if !win.settable_attributes.contains(&AxAttribute::Position) {
            return Err(AxError::AttributeUnsupported);
        }
        let current = guard.current_frame(id).ok_or(AxError::InvalidUiElement)?;
        let (w, h) = (current.width(), current.height());
        let new_frame = Rect::new(x, y, w, h).ok_or(AxError::IllegalArgument)?;
        guard
            .write_history
            .push(AxWriteAction::SetPosition { window: id, x, y });
        guard.commit(id, new_frame);
        Ok(())
    }

    fn set_size(&self, id: WindowId, mut width: u32, mut height: u32) -> Result<(), AxError> {
        let mut guard = self.state();
        if guard.panic_on_size {
            // Unlock first: the unwinding guard still writes through this mock.
            drop(guard);
            panic!("simulated panic in set_size");
        }
        if !guard.trusted {
            return Err(AxError::ApiDisabled);
        }
        let nth = guard.size_writes;
        guard.size_writes += 1;
        if guard.fail_size_write == Some(nth) {
            return Err(AxError::Failure);
        }
        let win = guard.windows.get(&id).ok_or(AxError::InvalidUiElement)?;
        if !win.settable_attributes.contains(&AxAttribute::Size) {
            return Err(AxError::AttributeUnsupported);
        }
        let current = guard.current_frame(id).ok_or(AxError::InvalidUiElement)?;
        let (x, y) = (current.x(), current.y());

        // Apply clamping constraints to simulate app minimum/maximum size enforcement
        if let Some(&(min_w, min_h)) = guard.min_size.get(&id) {
            width = width.max(min_w);
            height = height.max(min_h);
        }
        if let Some(&(max_w, max_h)) = guard.max_size.get(&id) {
            width = width.min(max_w);
            height = height.min(max_h);
        }

        let new_frame = Rect::new(x, y, width, height).ok_or(AxError::IllegalArgument)?;
        guard.write_history.push(AxWriteAction::SetSize {
            window: id,
            width,
            height,
        });
        guard.commit(id, new_frame);
        Ok(())
    }

    fn set_focused(&self, id: WindowId, _raise_first: bool) -> Result<(), AxError> {
        let mut guard = self.state();
        if !guard.trusted {
            return Err(AxError::ApiDisabled);
        }
        if !guard.windows.contains_key(&id) {
            return Err(AxError::InvalidUiElement);
        }
        guard
            .write_history
            .push(AxWriteAction::SetFocused { window: id });
        // Activation alone cannot give a window in the Dock keyboard focus.
        if guard.windows[&id].minimized {
            return Ok(());
        }
        let (lags, refused) = (guard.activation_lags, guard.activation_refused);
        let pid = guard.windows[&id].pid;
        if !refused {
            guard.activated_pid = pid;
            if let Some(pid) = pid {
                guard.app_focused.insert(pid, id);
            }
        }
        for (w_id, win) in &mut guard.windows {
            if !lags && !refused {
                win.focused = *w_id == id;
            }
            // `AXFocused` is per app: a refused activation leaves other apps' key windows alone.
            if !refused || win.pid == pid {
                win.focused_in_app = *w_id == id;
            }
        }
        Ok(())
    }

    fn app_frontmost(&self, id: WindowId) -> Result<bool, AxError> {
        let guard = self.state();
        let pid = guard.windows.get(&id).ok_or(AxError::InvalidUiElement)?.pid;
        Ok(guard.activated_pid == pid || guard.windows.values().any(|w| w.focused && w.pid == pid))
    }
    fn app_focused_window_is(&self, id: WindowId) -> Result<bool, AxError> {
        let guard = self.state();
        if guard.focus_identity_fails {
            return Err(AxError::CannotComplete);
        }
        let pid = guard.windows.get(&id).ok_or(AxError::InvalidUiElement)?.pid;
        Ok(pid.is_some_and(|pid| guard.app_focused.get(&pid) == Some(&id)))
    }

    fn set_minimized(&self, id: WindowId, minimized: bool) -> Result<(), AxError> {
        let mut guard = self.state();
        if !guard.trusted {
            return Err(AxError::ApiDisabled);
        }
        let win = guard
            .windows
            .get_mut(&id)
            .ok_or(AxError::InvalidUiElement)?;
        if !win.settable_attributes.contains(&AxAttribute::Minimized) {
            return Err(AxError::AttributeUnsupported);
        }
        win.minimized = minimized;
        guard.write_history.push(AxWriteAction::SetMinimized {
            window: id,
            minimized,
        });
        Ok(())
    }

    fn set_fullscreen(&self, id: WindowId, fullscreen: bool) -> Result<(), AxError> {
        let mut guard = self.state();
        if !guard.trusted {
            return Err(AxError::ApiDisabled);
        }
        let win = guard
            .windows
            .get_mut(&id)
            .ok_or(AxError::InvalidUiElement)?;
        if !win.settable_attributes.contains(&AxAttribute::Fullscreen) {
            return Err(AxError::AttributeUnsupported);
        }
        win.fullscreen = fullscreen;
        guard.write_history.push(AxWriteAction::SetFullscreen {
            window: id,
            fullscreen,
        });
        Ok(())
    }

    fn enhanced_user_interface(&self, id: WindowId) -> Result<bool, AxError> {
        let guard = self.state();
        Ok(guard.enhanced_ui.get(&id).copied().unwrap_or(false))
    }

    fn set_enhanced_user_interface(&self, id: WindowId, enabled: bool) -> Result<(), AxError> {
        let mut guard = self.state();
        if enabled && guard.fail_restore_eui {
            return Err(AxError::Failure);
        }
        guard
            .write_history
            .push(AxWriteAction::SetEnhancedUserInterface {
                window: id,
                enabled,
            });
        guard.enhanced_ui.insert(id, enabled);
        Ok(())
    }
}
