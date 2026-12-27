// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic [`Win32Client`] test double for the Windows adapter.

use std::collections::HashMap;

use crate::Hwnd;
use crate::client::{Win32Client, WindowDesktop};
use crate::error::Win32CallError;
use crate::types::{
    DesktopGuid, MonitorInfoRecord, RawRect, ShowState, Win32WindowRecord, WinEvent,
};
use tessera_core::geometry::Point;
use tessera_core::observed::Observed;

/// The wake signal the session installs on the client.
#[derive(Clone)]
struct FakeWaker(std::sync::Arc<dyn Fn() + Send + Sync>);

impl std::fmt::Debug for FakeWaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FakeWaker")
    }
}

/// Deterministic in-memory test double for `Win32Client`.
#[derive(Clone, Debug, Default)]
pub struct FakeWin32Client {
    pub hidden: std::sync::Arc<std::sync::Mutex<Vec<Hwnd>>>,
    /// Open windows that neither `enum_windows` nor `window_desktops` lists at the moment, as one
    /// that shows again between the two calls.
    pub unlisted: std::sync::Arc<std::sync::Mutex<Vec<Hwnd>>>,
    pub desktop_read_failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub windows: std::sync::Arc<std::sync::Mutex<HashMap<Hwnd, Win32WindowRecord>>>,
    pub monitors: std::sync::Arc<std::sync::Mutex<Vec<MonitorInfoRecord>>>,
    /// User32 remembers the previous placement separately from the current show state.
    restore_maximized: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<Hwnd>>>,
    pub foreground: std::sync::Arc<std::sync::Mutex<Option<Hwnd>>>,
    pub hotkeys: std::sync::Arc<std::sync::Mutex<HashMap<i32, (u32, u32)>>>,
    pub repeat_suppressed: std::sync::Arc<std::sync::Mutex<HashMap<i32, bool>>>,
    /// Windows `is_hung` reports as not responding.
    pub hung: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<Hwnd>>>,
    /// Windows owned by an elevated process: every mutating call on them is refused.
    pub elevated: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<Hwnd>>>,
    /// When set, the next `set_window_pos` lands with invisible margins this much larger, as a
    /// window whose DPI changed with the move.
    pub margin_shift: std::sync::Arc<std::sync::Mutex<Option<i32>>>,
    button_down: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub events: std::sync::Arc<std::sync::Mutex<Vec<WinEvent>>>,
    /// When set, `set_window_pos` applies this rectangle instead of the requested one.
    pub clamp: std::sync::Arc<std::sync::Mutex<Option<RawRect>>>,
    /// Desktops whose windows another desktop cloaked: `enum_windows` omits them, but
    /// `window_desktops` names them.
    pub cloaked_desktops: std::sync::Arc<std::sync::Mutex<Vec<DesktopGuid>>>,
    /// Where the pointer is, in physical pixels.
    pub cursor: std::sync::Arc<std::sync::Mutex<Point>>,
    /// Image path by process id (`executable_path` reads it), so a test names the owning
    /// process of its windows.
    pub process_images: std::sync::Arc<std::sync::Mutex<HashMap<u32, String>>>,
    /// Window style bits by window (`window_style` reads, `set_window_style` writes);
    /// a window with no entry reads the standard overlapped style.
    pub styles: std::sync::Arc<std::sync::Mutex<HashMap<Hwnd, u32>>>,
    // Call tracking
    pub set_window_pos_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// Number of `enum_windows` calls, so a test can prove a path does not enumerate every window.
    pub enum_windows_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub set_foreground_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub enum_monitors_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// When set, `show_window_*` succeeds without changing anything (a window that ignores it).
    pub ignore_show_window: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, `set_window_style` succeeds without changing anything (a window that keeps
    /// its style).
    pub ignore_style_writes: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, `enum_windows` fails (the system refused to enumerate).
    pub enumeration_fails: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, `unregister_hotkey` fails (the event pump timed out or cancelled).
    pub unregister_fails: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Whether a pick by click runs (between `begin_pick` and its end).
    pub pick_running: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, the client has no pick (`supports_pick` is false).
    pub pick_unsupported: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, `begin_pick` fails (another hook refused, the event pump timed out).
    pub pick_refused: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When set, `cancel_pick` fails (the event pump is gone, so is the pick).
    pub pick_cancel_fails: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Set when a session installs its wake signal: the hook thread would wake the loop.
    pub waker_installed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The signal a session installed; `push_event` fires it.
    waker: std::sync::Arc<std::sync::Mutex<Option<FakeWaker>>>,
}

impl FakeWin32Client {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_window(&self, record: Win32WindowRecord) {
        self.windows.lock().unwrap().insert(record.hwnd, record);
    }

    pub fn insert_monitor(&self, monitor: MonitorInfoRecord) {
        self.monitors.lock().unwrap().push(monitor);
    }

    pub fn set_cursor(&self, point: Point) {
        *self.cursor.lock().unwrap() = point;
    }

    pub fn set_foreground(&self, hwnd: Option<Hwnd>) {
        *self.foreground.lock().unwrap() = hwnd;
    }

    /// Queues `event` and signals the installed waker, as the hook thread does for a real one.
    pub fn push_event(&self, event: WinEvent) {
        match event {
            WinEvent::DragStarted(_) | WinEvent::DragStartedAt(..) => self
                .button_down
                .store(true, std::sync::atomic::Ordering::SeqCst),
            WinEvent::DragEnded(_) => self
                .button_down
                .store(false, std::sync::atomic::Ordering::SeqCst),
            _ => {}
        }
        self.events.lock().unwrap().push(event);
        let waker = self.waker.lock().unwrap().clone();
        if let Some(FakeWaker(wake)) = waker {
            wake();
        }
    }

    /// Ends the running fake pick as a click on `window` (`None`: on no window). Returns whether a
    /// pick was running.
    pub fn end_pick(&self, window: Option<Hwnd>) -> bool {
        let was_running = self
            .pick_running
            .swap(false, std::sync::atomic::Ordering::SeqCst);
        if was_running {
            self.push_event(WinEvent::PickEnded(window));
        }
        was_running
    }

    /// Makes the next `set_window_pos` calls land on `bounds`, as a window that refuses a size.
    pub fn clamp_set_window_pos_to(&self, bounds: RawRect) {
        *self.clamp.lock().unwrap() = Some(bounds);
    }

    /// Names the image `pid` runs, as a system that answers `executable_path` would.
    pub fn set_process_image(&self, pid: u32, path: impl Into<String>) {
        self.process_images.lock().unwrap().insert(pid, path.into());
    }

    fn apply_show_window(
        &self,
        hwnd: Hwnd,
        minimized: bool,
        maximized: bool,
    ) -> Result<(), Win32CallError> {
        let mut windows = self.windows.lock().unwrap();
        let win = windows
            .get_mut(&hwnd)
            .ok_or(Win32CallError::WindowGone(hwnd))?;
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }
        if self
            .ignore_show_window
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(());
        }
        let mut saved = self.restore_maximized.lock().unwrap();
        if minimized {
            if win.is_maximized {
                saved.insert(hwnd);
            }
            win.is_maximized = false;
        } else {
            let was_maximized = saved.remove(&hwnd);
            win.is_maximized = maximized || (win.is_minimized && was_maximized);
        }
        win.is_minimized = minimized;
        Ok(())
    }
}

impl Win32Client for FakeWin32Client {
    fn executable_path(&self, pid: u32) -> Option<String> {
        self.process_images.lock().unwrap().get(&pid).cloned()
    }

    fn enum_windows(&self) -> Result<Vec<Win32WindowRecord>, Win32CallError> {
        self.enum_windows_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self
            .enumeration_fails
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(Win32CallError::ApiError {
                code: 1,
                message: "enumeration refused".into(),
            });
        }
        let windows = self.windows.lock().unwrap();
        // A HashMap iterates in random order; a real enumeration is stable, so the fake is too.
        // Like the system client, never list a window of a process that outranks us: UIPI refuses
        // every move of it.
        let elevated = self.elevated.lock().unwrap();
        let mut records: Vec<_> = windows
            .values()
            .filter(|record| record.is_visible && !elevated.contains(&record.hwnd))
            .cloned()
            .collect();
        records.sort_by_key(|record| record.hwnd);
        Ok(records)
    }

    fn window_desktops(&self) -> Result<Vec<WindowDesktop>, Win32CallError> {
        let windows = self.windows.lock().unwrap();
        let mut records: Vec<_> = windows.values().collect();
        records.sort_by_key(|record| record.hwnd);
        if self
            .desktop_read_failed
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            return Err(Win32CallError::AccessDenied);
        }
        let mut desktops: Vec<_> = records
            .into_iter()
            .filter(|r| !r.is_visible)
            .map(|r| (r.hwnd, r.desktop_id))
            .collect();
        desktops.extend(
            self.cloaked_desktops
                .lock()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, g)| (Hwnd::new(9000 + i as u64), Observed::Known(Some(*g)))),
        );
        desktops.extend(
            self.hidden
                .lock()
                .unwrap()
                .iter()
                .map(|&h| (h, Observed::Known(None))),
        );
        Ok(desktops)
    }

    fn window_desktop(&self, hwnd: Hwnd) -> Result<Observed<Option<DesktopGuid>>, Win32CallError> {
        let windows = self.windows.lock().unwrap();
        windows
            .get(&hwnd)
            .map(|record| record.desktop_id)
            .ok_or(Win32CallError::WindowGone(hwnd))
    }

    fn get_foreground_window(&self) -> Result<Option<Hwnd>, Win32CallError> {
        Ok(*self.foreground.lock().unwrap())
    }

    fn set_foreground_window(&self, hwnd: Hwnd) -> Result<bool, Win32CallError> {
        self.set_foreground_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let windows = self.windows.lock().unwrap();
        if !windows.contains_key(&hwnd) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }
        drop(windows);
        *self.foreground.lock().unwrap() = Some(hwnd);
        Ok(true)
    }

    fn get_window_rect(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError> {
        if self.unlisted.lock().unwrap().contains(&hwnd) {
            return Ok(RawRect::default());
        }
        let windows = self.windows.lock().unwrap();
        let win = windows.get(&hwnd).ok_or(Win32CallError::WindowGone(hwnd))?;
        Ok(win.window_rect)
    }

    fn mouse_button_down(&self) -> bool {
        self.button_down.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn get_dwm_extended_frame_bounds(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError> {
        let windows = self.windows.lock().unwrap();
        let win = windows.get(&hwnd).ok_or(Win32CallError::WindowGone(hwnd))?;
        Ok(win.extended_frame_bounds)
    }

    fn composition_enabled(&self) -> bool {
        true
    }

    fn is_hung(&self, hwnd: Hwnd) -> bool {
        self.hung.lock().unwrap().contains(&hwnd)
    }

    fn set_window_pos(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError> {
        self.set_window_pos_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut windows = self.windows.lock().unwrap();
        let win = windows
            .get_mut(&hwnd)
            .ok_or(Win32CallError::WindowGone(hwnd))?;
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }

        // Compute difference between raw rect and dwm bounds to simulate frame retention
        let shift = self.margin_shift.lock().unwrap().take().unwrap_or(0);
        let dwm_left_inset = win.extended_frame_bounds.left - win.window_rect.left + shift;
        let dwm_top_inset = win.extended_frame_bounds.top - win.window_rect.top + shift;
        let dwm_right_inset = win.window_rect.right - win.extended_frame_bounds.right + shift;
        let dwm_bottom_inset = win.window_rect.bottom - win.extended_frame_bounds.bottom + shift;

        let bounds = self.clamp.lock().unwrap().unwrap_or(bounds);
        win.window_rect = bounds;
        win.extended_frame_bounds = RawRect {
            left: bounds.left + dwm_left_inset,
            top: bounds.top + dwm_top_inset,
            right: bounds.right - dwm_right_inset,
            bottom: bounds.bottom - dwm_bottom_inset,
        };

        Ok(())
    }

    fn show_window_minimize(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.apply_show_window(hwnd, true, false)
    }

    fn show_window_maximize(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.apply_show_window(hwnd, false, true)
    }

    fn show_window_restore(&self, hwnd: Hwnd) -> Result<(), Win32CallError> {
        self.apply_show_window(hwnd, false, false)
    }
    fn get_window_show_state(&self, hwnd: Hwnd) -> Result<ShowState, Win32CallError> {
        let windows = self.windows.lock().unwrap();
        let win = windows.get(&hwnd).ok_or(Win32CallError::WindowGone(hwnd))?;
        Ok(if win.is_minimized {
            ShowState::Minimized
        } else if win.is_maximized {
            ShowState::Maximized
        } else {
            ShowState::Normal
        })
    }
    fn window_style(&self, hwnd: Hwnd) -> Result<u32, Win32CallError> {
        if !self.windows.lock().unwrap().contains_key(&hwnd) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }
        Ok(self
            .styles
            .lock()
            .unwrap()
            .get(&hwnd)
            .copied()
            .unwrap_or(crate::types::OVERLAPPED_STYLE))
    }

    fn set_window_style(&self, hwnd: Hwnd, style: u32) -> Result<(), Win32CallError> {
        if !self.windows.lock().unwrap().contains_key(&hwnd) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }
        if self
            .ignore_style_writes
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(());
        }
        self.styles.lock().unwrap().insert(hwnd, style);
        Ok(())
    }

    fn set_window_frame_topmost(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError> {
        self.set_window_pos_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut windows = self.windows.lock().unwrap();
        let win = windows
            .get_mut(&hwnd)
            .ok_or(Win32CallError::WindowGone(hwnd))?;
        if self.elevated.lock().unwrap().contains(&hwnd) {
            return Err(Win32CallError::AccessDenied);
        }
        // A borderless window has no invisible margins: the frame is the bounds.
        let borderless = self
            .styles
            .lock()
            .unwrap()
            .get(&hwnd)
            .copied()
            .is_some_and(|style| style == crate::types::BORDERLESS_STYLE);
        if borderless {
            win.window_rect = bounds;
            win.extended_frame_bounds = bounds;
        } else {
            win.window_rect = bounds;
        }
        Ok(())
    }

    fn enum_monitors(&self) -> Result<Vec<MonitorInfoRecord>, Win32CallError> {
        self.enum_monitors_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let monitors = self.monitors.lock().unwrap();
        Ok(monitors.clone())
    }

    fn cursor_pos(&self) -> Result<Point, Win32CallError> {
        Ok(*self.cursor.lock().unwrap())
    }

    fn register_hotkey(
        &self,
        id: i32,
        modifiers: u32,
        vk: u32,
        suppress_repeat: bool,
    ) -> Result<(), Win32CallError> {
        let mut hotkeys = self.hotkeys.lock().unwrap();
        if hotkeys.values().any(|&(m, v)| m == modifiers && v == vk) {
            return Err(Win32CallError::ApiError {
                code: crate::types::ERROR_HOTKEY_ALREADY_REGISTERED,
                message: "hotkey already registered".into(),
            });
        }
        hotkeys.insert(id, (modifiers, vk));
        self.repeat_suppressed
            .lock()
            .unwrap()
            .insert(id, suppress_repeat);
        Ok(())
    }

    fn unregister_hotkey(&self, id: i32) -> Result<(), Win32CallError> {
        if self
            .unregister_fails
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(Win32CallError::from_code(0, "event thread did not answer"));
        }
        let mut hotkeys = self.hotkeys.lock().unwrap();
        hotkeys.remove(&id);
        self.repeat_suppressed.lock().unwrap().remove(&id);
        Ok(())
    }

    fn drain_events(&self) -> Result<Vec<WinEvent>, Win32CallError> {
        Ok(std::mem::take(&mut *self.events.lock().unwrap()))
    }

    fn set_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        *self.waker.lock().unwrap() = Some(FakeWaker(std::sync::Arc::new(waker)));
        self.waker_installed
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn supports_pick(&self) -> bool {
        !self
            .pick_unsupported
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn begin_pick(&self) -> Result<(), Win32CallError> {
        if self.pick_refused.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Win32CallError::from_code(0, "pick hooks refused"));
        }
        self.pick_running
            .store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), Win32CallError> {
        if self
            .pick_cancel_fails
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(Win32CallError::from_code(0, "event thread did not answer"));
        }
        self.end_pick(None);
        Ok(())
    }
}
