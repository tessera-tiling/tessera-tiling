// SPDX-License-Identifier: GPL-3.0-or-later
//! `Win32Client` over the live system.
use tessera_core::geometry::Point;
use tessera_core::observed::{Observed, Unobserved};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetCursorPos, GetForegroundWindow, GetShellWindow, GetWindowLongPtrW, HWND_TOP,
    IsHungAppWindow, SET_WINDOW_POS_FLAGS, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
};

use super::SystemWin32Client;
use super::conv::*;
use super::monitors::*;
use super::pick_hooks::*;
use crate::client::{Win32Client, WindowDesktop};
use crate::error::Win32CallError;
use crate::types::{
    DesktopGuid, Hwnd, MonitorInfoRecord, RawRect, ShowState, Win32WindowMetadata,
    Win32WindowRecord, WinEvent,
};
use tessera_core::rules::Eligibility;

impl Win32Client for SystemWin32Client {
    fn enum_windows(&self) -> Result<Vec<Win32WindowRecord>, Win32CallError> {
        // Only the windows Tessera lists seed the tracker, so the destroy of a menu or a tooltip
        // is dropped as unknown, as its show was. One whose title did not answer is not listed
        // yet, but is asked again at the next drain.
        let mut undecided = Vec::new();
        let manageable = self
            .sink
            .enumerate(
                || {
                    top_level_windows().map(|all| {
                        all.into_iter()
                            .filter(|&h| match eligibility(h) {
                                Eligibility::Manageable => true,
                                Eligibility::Undecided => {
                                    undecided.push(h);
                                    false
                                }
                                Eligibility::Ineligible(_) => false,
                            })
                            .collect::<Vec<HWND>>()
                    })
                },
                from_hwnd,
                |window| is_live_top_level(to_hwnd(window)),
            )
            .map_err(|e| fail_without_window(&e))?;
        for window in undecided.into_iter().map(from_hwnd) {
            self.sink.defer(window, WinEvent::Created(window));
        }
        let desktops = self
            .desktop_ids(&manageable)
            .unwrap_or_else(|_| vec![Observed::Unknown(Unobserved::Unread); manageable.len()]);
        Ok(manageable
            .into_iter()
            .zip(desktops)
            .filter_map(|(raw, desktop)| Self::record(raw, desktop))
            .collect())
    }

    fn executable_path(&self, pid: u32) -> Option<String> {
        crate::system::executable_path(pid)
    }

    fn window_metadata(&self, hwnd: Hwnd) -> Win32WindowMetadata {
        window_metadata(to_hwnd(hwnd))
    }

    fn window_desktops(&self) -> Result<Vec<WindowDesktop>, Win32CallError> {
        // Not through the sink: the cloaked windows listed here are not ones Tessera announces.
        let handles = top_level_windows().map_err(|e| fail_without_window(&e))?;
        // SAFETY: `GetShellWindow` has no preconditions.
        let shell = unsafe { GetShellWindow() };
        // The visible windows' desktops are already in the snapshot: ask only for the ones the
        // shell cloaked because they sit on another desktop.
        let placed: Vec<HWND> = handles
            .into_iter()
            .filter(|&h| window_traits(h, shell).facts().is_on_other_desktop())
            .collect();
        Ok(self
            .desktop_ids(&placed)?
            .into_iter()
            .zip(placed)
            .map(|(desktop, handle)| (from_hwnd(handle), desktop))
            .collect())
    }

    fn window_desktop(&self, hwnd: Hwnd) -> Result<Observed<Option<DesktopGuid>>, Win32CallError> {
        Ok(self
            .desktop_ids(&[to_hwnd(hwnd)])?
            .pop()
            .unwrap_or(Observed::Unknown(Unobserved::Unread)))
    }

    fn get_foreground_window(&self) -> Result<Option<Hwnd>, Win32CallError> {
        // SAFETY: `GetForegroundWindow` has no preconditions.
        let foreground = unsafe { GetForegroundWindow() };
        Ok((!foreground.is_invalid()).then(|| from_hwnd(foreground)))
    }

    fn set_foreground_window(&self, hwnd: Hwnd) -> Result<bool, Win32CallError> {
        let raw = to_hwnd(hwnd);
        if !window_exists(raw) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        // SAFETY: `SetForegroundWindow` accepts any handle value; it returns false when the
        // foreground policy refuses, and the session confirms by rereading the foreground window.
        Ok(unsafe { SetForegroundWindow(raw) }.as_bool())
    }

    fn get_window_rect(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError> {
        let raw = to_hwnd(hwnd);
        window_rect_of(raw).map(raw_rect).map_err(|e| fail(raw, &e))
    }

    fn mouse_button_down(&self) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON,
        };
        // SAFETY: both are documented physical button codes, including for swapped buttons.
        unsafe {
            GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0
                || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0
        }
    }

    fn get_dwm_extended_frame_bounds(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError> {
        let raw = to_hwnd(hwnd);
        frame_bounds_of(raw)
            .map(raw_rect)
            .map_err(|e| fail(raw, &e))
    }

    fn composition_enabled(&self) -> bool {
        // SAFETY: `DwmIsCompositionEnabled` takes no arguments.
        unsafe { windows::Win32::Graphics::Dwm::DwmIsCompositionEnabled() }
            .is_ok_and(|enabled| enabled.as_bool())
    }

    fn get_window_show_state(&self, hwnd: Hwnd) -> Result<ShowState, Win32CallError> {
        let raw = to_hwnd(hwnd);
        if !window_exists(raw) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        Ok(show_state_of(raw))
    }
    fn window_style(&self, hwnd: Hwnd) -> Result<u32, Win32CallError> {
        let raw = to_hwnd(hwnd);
        if !window_exists(raw) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        // SAFETY: `GetWindowLongPtrW` reads the style of a live window synchronously.
        Ok(unsafe { GetWindowLongPtrW(raw, GWL_STYLE) } as u32)
    }

    fn set_window_style(&self, hwnd: Hwnd, style: u32) -> Result<(), Win32CallError> {
        let raw = to_hwnd(hwnd);
        if !window_exists(raw) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        // SAFETY: `SetWindowLongPtrW` writes the style of a live window synchronously;
        // UIPI refusal comes back as an error. The frame re-place applies it.
        unsafe { SetWindowLongPtrW(raw, GWL_STYLE, style as isize) };
        Ok(())
    }

    fn set_window_frame_topmost(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError> {
        let raw = to_hwnd(hwnd);
        let flags: SET_WINDOW_POS_FLAGS = SWP_FRAMECHANGED | SWP_NOACTIVATE;
        // SAFETY: `SetWindowPos` accepts any handle value; UIPI refusal comes back as an error.
        unsafe {
            SetWindowPos(
                raw,
                Some(HWND_TOP),
                bounds.left,
                bounds.top,
                bounds.right.saturating_sub(bounds.left),
                bounds.bottom.saturating_sub(bounds.top),
                flags,
            )
        }
        .map_err(|e| fail(raw, &e))
    }

    fn set_window_pos(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError> {
        let raw = to_hwnd(hwnd);
        let flags: SET_WINDOW_POS_FLAGS = SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: `SetWindowPos` accepts any handle value; UIPI refusal comes back as an error.
        unsafe {
            SetWindowPos(
                raw,
                None,
                bounds.left,
                bounds.top,
                bounds.right.saturating_sub(bounds.left),
                bounds.bottom.saturating_sub(bounds.top),
                flags,
            )
        }
        .map_err(|e| fail(raw, &e))
    }

    fn is_hung(&self, hwnd: Hwnd) -> bool {
        let raw = to_hwnd(hwnd);
        // A window that is gone is not hung: the call that follows reports it as gone.
        // SAFETY: `IsHungAppWindow` accepts any handle value and sends no message to the window.
        window_exists(raw) && unsafe { IsHungAppWindow(raw) }.as_bool()
    }

    fn show_window_minimize(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.show(hwnd, SW_MINIMIZE, ShowState::Minimized)
    }

    fn show_window_maximize(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.show(hwnd, SW_MAXIMIZE, ShowState::Maximized)
    }

    fn show_window_restore(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.show(hwnd, SW_RESTORE, ShowState::Normal)
    }

    fn enum_monitors(&self) -> Result<Vec<MonitorInfoRecord>, Win32CallError> {
        monitor_handles()
            .map_err(|e| fail_without_window(&e))?
            .into_iter()
            .map(monitor_record)
            .collect()
    }

    fn cursor_pos(&self) -> Result<Point, Win32CallError> {
        let mut at = POINT::default();
        // SAFETY: `at` is a live, writable POINT for the whole call.
        unsafe { GetCursorPos(&raw mut at) }.map_err(|e| fail_without_window(&e))?;
        Ok(Point::new(at.x, at.y))
    }

    fn register_hotkey(
        &self,
        id: i32,
        modifiers: u32,
        vk: u32,
        suppress_repeat: bool,
    ) -> Result<(), Win32CallError> {
        self.on_pump(move |state| {
            crate::pump::ensure_hotkey_id_free(&state.hotkeys, id)?;
            let mods = HOT_KEY_MODIFIERS(modifiers)
                | if suppress_repeat {
                    MOD_NOREPEAT
                } else {
                    HOT_KEY_MODIFIERS(0)
                };
            // SAFETY: a null window registers for this thread's queue, which is the hook thread.
            unsafe { RegisterHotKey(None, id, mods, vk) }.map_err(|e| fail_without_window(&e))?;
            state.hotkeys.push(id);
            Ok(())
        })
    }

    fn unregister_hotkey(&self, id: i32) -> Result<(), Win32CallError> {
        self.on_pump(move |state| {
            // SAFETY: only ids registered on the hook thread are ever unregistered.
            unsafe { UnregisterHotKey(None, id) }.map_err(|e| fail_without_window(&e))?;
            state.hotkeys.retain(|&known| known != id);
            Ok(())
        })
    }

    fn drain_events(&self) -> Result<Vec<WinEvent>, Win32CallError> {
        // Windows whose title did not answer when they showed up are asked again now.
        self.sink.settle(|window| eligibility(to_hwnd(window)));
        Ok(self.sink.take())
    }

    fn set_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        self.sink.set_waker(waker);
    }

    fn supports_pick(&self) -> bool {
        true
    }

    fn begin_pick(&self) -> Result<(), Win32CallError> {
        self.on_pump(|_| start_pick())
    }

    fn cancel_pick(&self) -> Result<(), Win32CallError> {
        let now = self.clock.now();
        self.on_pump(move |_| {
            cancel_pick_at(now);
            Ok(())
        })
    }
}
