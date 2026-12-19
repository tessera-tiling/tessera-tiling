// SPDX-License-Identifier: GPL-3.0-or-later
//! Which top-level windows the Win32 client reports.
//!
//! `EnumWindows` lists every top-level window: the desktop host, tool palettes, IME helpers, and
//! the windows another virtual desktop cloaked. Tessera manages what the taskbar and Alt+Tab show
//! as an application window. The rule lives in `tessera_core::rules::ManageabilityFacts`; this
//! module names the Win32 flags the Windows-only `system` module fills from the window styles, and
//! maps them to the facts the rule takes, so the mapping is tested off Windows.

use tessera_core::rules::{ManageabilityFacts, TitleKnowledge, WindowType};

/// What the system says about one top-level window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowTraits {
    /// `IsWindowVisible`.
    pub visible: bool,
    /// `DWMWA_CLOAKED` is nonzero: the shell (another virtual desktop) or the app hid the window.
    pub cloaked: bool,
    /// `WS_EX_TOOLWINDOW`: a palette or helper, no taskbar button.
    pub tool_window: bool,
    /// `WS_EX_APPWINDOW`: the window asks for a taskbar button whatever else it is.
    pub app_window: bool,
    /// `WS_EX_NOACTIVATE`: never takes focus (on-screen keyboards, overlays).
    pub no_activate: bool,
    /// `GetWindow(GW_OWNER)` is not null: a dialog or popup of another window.
    pub owned: bool,
    /// `WS_POPUP`: with an owner, a dialog of that window.
    pub popup: bool,
    /// The window's process outranks Tessera (elevated while Tessera is not): UIPI refuses every
    /// move, so tiling it can only fail.
    pub outranks_us: bool,
    /// The window is `GetShellWindow`, the desktop.
    pub shell: bool,
    /// Whether the title is empty, or could not be read yet.
    pub title: TitleKnowledge,
}

impl WindowTraits {
    /// The facts the core inventory rule judges these flags by.
    #[must_use]
    pub const fn facts(self) -> ManageabilityFacts {
        ManageabilityFacts {
            visible: self.visible,
            hidden_by_shell: self.cloaked,
            helper: self.tool_window,
            requests_listing: self.app_window,
            never_focuses: self.no_activate,
            owned: self.owned,
            desktop: self.shell,
            title: self.title,
            // A tool window is a helper above; an owned popup is a dialog, never tiled even
            // when it asks for a taskbar button.
            window_type: Some(if self.owned && self.popup {
                WindowType::Dialog
            } else {
                WindowType::Normal
            }),
            transient: false,
            outranks_caller: self.outranks_us,
        }
    }
}
