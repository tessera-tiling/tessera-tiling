// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-neutral event production: what the hook thread does with each `SetWinEventHook`
//! callback and window message, apart from the Win32 calls that observe them.
//!
//! `system` (Windows only) turns raw event codes into [`HookEvent`] and asks the OS whether a
//! handle is a top-level window; everything decided from those answers lives here and runs on
//! the host: which [`WinEvent`] a callback becomes, which window messages mean a display
//! change, and how the bounded, coalescing [`EventSink`] queues events between two drains.

#![cfg_attr(not(windows), allow(dead_code))]
use tessera_backend::{Lifecycle, SinkEvent};

use crate::types::{Hwnd, WinEvent};
use tessera_core::rules::Eligibility;

/// `WM_DISPLAYCHANGE`: the display resolution or arrangement changed.
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
/// `WM_DPICHANGED`: the effective DPI of a window's monitor changed.
pub const WM_DPICHANGED: u32 = 0x02E0;
/// `WM_SETTINGCHANGE`: a system-wide setting changed; `wParam` names it.
pub const WM_SETTINGCHANGE: u32 = 0x001A;
/// `SPI_SETWORKAREA`: the `WM_SETTINGCHANGE` `wParam` of a work-area (taskbar) resize.
pub const SPI_SETWORKAREA: usize = 0x002F;

/// The `SetWinEventHook` event codes Tessera subscribes to, by meaning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookEvent {
    /// `EVENT_SYSTEM_FOREGROUND`
    Foreground,
    /// `EVENT_SYSTEM_MOVESIZESTART`
    MoveSizeStart,
    /// `EVENT_SYSTEM_MOVESIZEEND`
    MoveSizeEnd,
    /// `EVENT_OBJECT_SHOW`
    Show,
    /// `EVENT_OBJECT_DESTROY`
    Destroy,
    /// `EVENT_OBJECT_HIDE`
    Hide,
    /// `EVENT_OBJECT_LOCATIONCHANGE`
    LocationChange,
    /// `EVENT_SYSTEM_MINIMIZESTART`
    MinimizeStart,
    /// `EVENT_SYSTEM_MINIMIZEEND`
    MinimizeEnd,
    /// `EVENT_OBJECT_CLOAKED`
    Cloaked,
    /// `EVENT_OBJECT_UNCLOAKED`
    Uncloaked,
    /// `EVENT_OBJECT_NAMECHANGE`
    NameChange,
}

/// What a window-level hook callback leads to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hooked {
    /// Report this event now.
    Report(WinEvent),
    /// The window qualifies but its title could not be read yet: report `event` once a later
    /// [`EventSink::settle`] finds it manageable. The Show of a window is announced once, so
    /// dropping it here would lose the window until the next resync.
    Recheck { window: Hwnd, event: WinEvent },
}

/// What a window-level hook callback reports, if anything. `handle_is_valid` is false
/// for a null handle; `top_level` asks the OS whether the window is its own root and `manageable`
/// whether Tessera would list it (menus and tooltips are top-level windows it never lists). Both
/// are only called when the answer decides the event, `manageable` only for a top-level window.
pub fn win_event(
    kind: HookEvent,
    window: Hwnd,
    handle_is_valid: bool,
    top_level: impl Fn() -> bool,
    manageable: impl Fn() -> Eligibility,
) -> Option<Hooked> {
    let top = |event| (handle_is_valid && top_level()).then_some(Hooked::Report(event));
    let listed = |event| {
        if !(handle_is_valid && top_level()) {
            return None;
        }
        match manageable() {
            Eligibility::Manageable => Some(Hooked::Report(event)),
            Eligibility::Undecided => Some(Hooked::Recheck { window, event }),
            Eligibility::Ineligible(_) => None,
        }
    };
    match kind {
        HookEvent::Foreground => Some(Hooked::Report(WinEvent::Foreground(
            (handle_is_valid && top_level()).then_some(window),
        ))),
        // A destroyed window has no ancestor to check, so every window-level destroy is
        // forwarded and `EventSink::push` drops the ones that were never a known top-level
        // window.
        HookEvent::Destroy | HookEvent::Hide => {
            handle_is_valid.then_some(Hooked::Report(WinEvent::Destroyed(window)))
        }
        HookEvent::Show => listed(WinEvent::Created(window)),
        HookEvent::MoveSizeStart => top(WinEvent::DragStarted(window)),
        HookEvent::MoveSizeEnd => top(WinEvent::DragEnded(window)),
        HookEvent::LocationChange => top(WinEvent::Moved(window)),
        HookEvent::MinimizeStart | HookEvent::MinimizeEnd => top(WinEvent::StateChanged(window)),
        HookEvent::Cloaked => top(WinEvent::Cloaked(window)),
        HookEvent::Uncloaked => listed(WinEvent::Uncloaked(window)),
        HookEvent::NameChange => listed(WinEvent::Renamed(window)),
    }
}

/// True if a window message reports a display or work-area change: display reconfiguration
/// (`WM_DISPLAYCHANGE`), monitor DPI shifts (`WM_DPICHANGED`), and taskbar / shell work-area
/// resizes (`WM_SETTINGCHANGE` with `SPI_SETWORKAREA`).
pub fn is_display_change_message(message: u32, wparam: usize) -> bool {
    message == WM_DISPLAYCHANGE
        || message == WM_DPICHANGED
        || (message == WM_SETTINGCHANGE && wparam == SPI_SETWORKAREA)
}

/// True if a window message is the `TaskbarCreated` broadcast the shell sends when it restarts.
/// `taskbar_created` is the id `RegisterWindowMessage` gave it, `0` when that failed.
pub const fn is_shell_restart_message(message: u32, taskbar_created: u32) -> bool {
    taskbar_created != 0 && message == taskbar_created
}

/// Events waiting for the next drain; shared by the hook thread and the client. The queueing
/// rules live in [`tessera_backend::EventSink`]; [`WinEvent`] only says how it classifies itself.
#[cfg(windows)]
pub(crate) type EventSink = tessera_backend::EventSink<WinEvent>;

fn backend_event_kind(event: &WinEvent) -> tessera_backend::events::BackendEventKind {
    use tessera_backend::events::BackendEventKind as Kind;

    match event {
        WinEvent::Moved(_) => Kind::WindowMovement,
        WinEvent::Renamed(_) => Kind::WindowRename,
        WinEvent::PickEnded(_) => Kind::PickCompletion,
        WinEvent::Hotkey(_) => Kind::Shortcut,
        WinEvent::ShellRestarted => Kind::ShellRestart,
        WinEvent::Created(_)
        | WinEvent::Destroyed(_)
        | WinEvent::Foreground(_)
        | WinEvent::DragStarted(_)
        | WinEvent::DragStartedAt(_, _, _)
        | WinEvent::DragEnded(_)
        | WinEvent::StateChanged(_)
        | WinEvent::Cloaked(_)
        | WinEvent::Uncloaked(_)
        | WinEvent::DisplayChanged
        | WinEvent::Lost => Kind::Other,
    }
}

impl SinkEvent for WinEvent {
    type Key = Hwnd;

    fn lifecycle(&self) -> Lifecycle<Hwnd> {
        match *self {
            Self::Created(window) => Lifecycle::Shown(window),
            Self::Uncloaked(window) => Lifecycle::Uncloaked(window),
            Self::Renamed(window) => Lifecycle::Renamed(window),
            Self::Destroyed(window) | Self::Cloaked(window) => Lifecycle::Left(window),
            _ => Lifecycle::Other,
        }
    }

    fn shown(window: Hwnd) -> Self {
        Self::Created(window)
    }

    fn coalesces(&self) -> bool {
        backend_event_kind(self).coalesces()
    }

    fn survives_flood(&self) -> bool {
        backend_event_kind(self).survives_flood()
    }

    fn lost() -> Self {
        Self::Lost
    }
}
