// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 client trait seam.

use tessera_core::geometry::Point;
use tessera_core::observed::Observed;

use crate::error::Win32CallError;

use crate::types::{
    DesktopGuid, Hwnd, MonitorInfoRecord, RawRect, ShowState, Win32WindowMetadata,
    Win32WindowRecord, WinEvent,
};

/// A known absent GUID means pinned. An unread GUID leaves the desktop walk incomplete.
pub type WindowDesktop = (Hwnd, Observed<Option<DesktopGuid>>);

/// Abstract seam over Win32 User32, DWM, and IVirtualDesktopManager APIs.
pub trait Win32Client: Send + Sync {
    /// Enumerate all top-level windows (`EnumWindows`).
    fn enum_windows(&self) -> Result<Vec<Win32WindowRecord>, Win32CallError>;

    /// Read window metadata not included in the geometric enumeration.
    fn window_metadata(&self, _hwnd: Hwnd) -> Win32WindowMetadata {
        Win32WindowMetadata::default()
    }

    /// The full path of the image `pid` runs. The adapter's executable and display names read
    /// this one seam, never the raw API: what the system refuses reads as absent, never an error.
    fn executable_path(&self, pid: u32) -> Option<String> {
        let _ = pid;
        None
    }

    /// The virtual desktop of every top-level window the system lists as an application window,
    /// the ones another desktop cloaked included (`enum_windows` leaves those out); pinned
    /// windows name none.
    fn window_desktops(&self) -> Result<Vec<WindowDesktop>, Win32CallError>;

    /// The virtual desktop of one window: `Known(None)` when pinned, unread when the system
    /// cannot say.
    fn window_desktop(&self, hwnd: Hwnd) -> Result<Observed<Option<DesktopGuid>>, Win32CallError>;

    /// Get current foreground window (`GetForegroundWindow`).
    fn get_foreground_window(&self) -> Result<Option<Hwnd>, Win32CallError>;

    /// Request transferring foreground to target window (`SetForegroundWindow`).
    fn set_foreground_window(&self, hwnd: Hwnd) -> Result<bool, Win32CallError>;

    /// Read raw window rectangle (`GetWindowRect`).
    fn get_window_rect(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError>;

    /// Read extended frame bounds (`DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)`).
    fn get_dwm_extended_frame_bounds(&self, hwnd: Hwnd) -> Result<RawRect, Win32CallError>;

    /// Whether a move-size loop still has a mouse button down at observation time.
    fn mouse_button_down(&self) -> bool;

    /// Whether desktop composition runs (`DwmIsCompositionEnabled`): the DWM then names itself
    /// the window manager.
    fn composition_enabled(&self) -> bool;

    /// Read the show state (`IsIconic`, `IsZoomed`).
    fn get_window_show_state(&self, hwnd: Hwnd) -> Result<ShowState, Win32CallError>;

    /// Set window position and size (`SetWindowPos`).
    fn set_window_pos(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError>;
    /// Read the window style bits (`GetWindowLongPtrW(GWL_STYLE)`), as `u32`.
    fn window_style(&self, hwnd: Hwnd) -> Result<u32, Win32CallError>;

    /// Replace the window style bits (`SetWindowLongPtrW(GWL_STYLE)`); the caller
    /// re-places the frame with `set_window_frame_topmost` so the change takes effect.
    fn set_window_style(&self, hwnd: Hwnd, style: u32) -> Result<(), Win32CallError>;

    /// Place the window at `bounds` at the top of the Z order, keeping activation
    /// (`SetWindowPos(HWND_TOP, SWP_FRAMECHANGED | SWP_NOACTIVATE)`): the call that
    /// applies a style change and covers the taskbar.
    fn set_window_frame_topmost(&self, hwnd: Hwnd, bounds: RawRect) -> Result<(), Win32CallError>;

    /// Whether the window stopped answering messages (`IsHungAppWindow`); a window that no longer
    /// exists is not hung.
    fn is_hung(&self, hwnd: Hwnd) -> bool;

    /// Minimize window (`ShowWindow(hwnd, SW_MINIMIZE)`).
    fn show_window_minimize(&self, hwnd: Hwnd) -> Result<(), Win32CallError>;

    /// Maximize window (`ShowWindow(hwnd, SW_MAXIMIZE)`).
    fn show_window_maximize(&self, hwnd: Hwnd) -> Result<(), Win32CallError>;

    /// Restore window from minimized/maximized (`ShowWindow(hwnd, SW_RESTORE)`).
    fn show_window_restore(&self, hwnd: Hwnd) -> Result<(), Win32CallError>;

    /// Enumerate monitors (`EnumDisplayMonitors`).
    fn enum_monitors(&self) -> Result<Vec<MonitorInfoRecord>, Win32CallError>;

    /// The pointer's position in physical pixels, the space of the monitor rectangles
    /// (`GetCursorPos`; the client requires per-monitor DPI awareness, so it is never virtualized).
    fn cursor_pos(&self) -> Result<Point, Win32CallError>;

    /// Register global hotkey (`RegisterHotKey`).
    fn register_hotkey(
        &self,
        id: i32,
        modifiers: u32,
        vk: u32,
        suppress_repeat: bool,
    ) -> Result<(), Win32CallError>;

    /// Unregister global hotkey (`UnregisterHotKey`).
    fn unregister_hotkey(&self, id: i32) -> Result<(), Win32CallError>;

    /// Takes the events the system reported since the last call (`SetWinEventHook`,
    /// `WM_HOTKEY`, `WM_DISPLAYCHANGE`). Never blocks.
    /// Takes the events the system reported since the last call (`SetWinEventHook`,
    /// `WM_HOTKEY`, `WM_DISPLAYCHANGE`). Never blocks.
    fn drain_events(&self) -> Result<Vec<WinEvent>, Win32CallError>;

    /// Installs the wake signal the client runs after it queues hook events, so a
    /// readiness-driven loop sleeps instead of polling. The default ignores it: a polled
    /// client has no hook thread to wake anyone.
    fn set_waker(&self, _waker: impl Fn() + Send + Sync + 'static) {}

    /// Whether [`Self::begin_pick`] can run on this client.
    fn supports_pick(&self) -> bool;

    /// Starts a pick by click and returns once it listens (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`):
    /// the click is swallowed, never delivered to the window under it. It ends with exactly one
    /// `WinEvent::PickEnded`. While one runs this changes nothing. `Err` when the pick cannot
    /// start, and no event follows.
    fn begin_pick(&self) -> Result<(), Win32CallError>;

    /// Ends the running pick, which then reports `PickEnded(None)`: at once, or on the release of
    /// a button pressed under the pick (that release never reaches the window below); nothing
    /// happens (and nothing is reported) without one.
    fn cancel_pick(&self) -> Result<(), Win32CallError>;
}
