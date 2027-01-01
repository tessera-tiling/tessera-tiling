// SPDX-License-Identifier: GPL-3.0-or-later
//! The faults a test switches on in the fake backend: failures it makes the
//! backend raise, answers it makes it refuse, and facets it hides.

use std::sync::Mutex;

use tessera_backend::WindowId;

/// Every fault of the fake backend, all off by default. A test sets one with
/// `*fx.shared.faults.fail_x.lock().unwrap() = true`.
#[derive(Default)]
pub struct Faults {
    /// Makes every inventory read fail, as a lost connection would.
    pub fail_snapshot: Mutex<bool>,
    /// Answers every inventory read with `NoInventory`, as a backend does that waits for its
    /// integration or sees no display.
    pub no_inventory: Mutex<bool>,
    pub fail_focus: Mutex<bool>,
    pub fail_geometry_window: Mutex<Option<WindowId>>,
    pub fail_geometry_connection: Mutex<bool>,
    /// Answers a frame request for this window with `Denied` (a hung or
    /// elevated window), logged as `geometry-denied:<id>`.
    pub deny_geometry_window: Mutex<Option<WindowId>>,
    pub fail_minimize: Mutex<bool>,
    /// Makes `set_window_sticky` fail with a protocol error.
    pub fail_sticky: Mutex<bool>,
    /// Makes the workspace move of this window fail with a protocol error, after logging it.
    pub fail_workspace_move: Mutex<Option<WindowId>>,
    /// Makes `focus` fail with a protocol error, not a vanished window.
    pub fail_focus_protocol: Mutex<bool>,
    pub unsupported_minimize: Mutex<bool>,
    /// Makes the pointer facet fail to read, not report itself unsupported.
    pub fail_pointer_read: Mutex<bool>,
    /// Hides the sticky facet, as a backend without the operation does.
    pub hide_sticky: Mutex<bool>,
    /// Hides the hotkey facets, as an extension backend does while its script is gone.
    pub hide_hotkeys: Mutex<bool>,
    /// Keep the facet visible while its transport is down.
    pub unsupported_hotkeys: Mutex<bool>,
    /// Hides the workspace-activation facet, as a backend without the operation does.
    pub hide_workspace_activation: Mutex<bool>,
    /// Hides the minimize facet, as a backend without the operation does.
    pub hide_minimize: Mutex<bool>,
    /// Hides the focus-request facet, as a backend without the operation does.
    pub hide_focus_request: Mutex<bool>,
    /// Hides the geometry-request facet (`WindowMove` needs either geometry
    /// facet), as a backend without the operation does.
    pub hide_geometry_request: Mutex<bool>,
    /// Hides the geometry-submit facet (`WindowMove` needs either geometry facet).
    pub hide_geometry_submit: Mutex<bool>,
    /// Answers an unmaximize request with `Denied` after logging it, as a
    /// window manager that refuses the change does.
    pub deny_unmaximize: Mutex<bool>,
    /// Answers an unmaximize request with `Unsupported` (rich outcome).
    pub unsupported_unmaximize: Mutex<bool>,
    /// Answers an unmaximize request with the retired `Err(UnsupportedOperation)`.
    pub err_unsupported_unmaximize: Mutex<bool>,
    /// Answers a minimize request with `Denied` after logging it.
    pub deny_minimize: Mutex<bool>,
    pub shortcut_confirmation_timeout: Mutex<bool>,
    pub fail_shortcut_register: Mutex<bool>,
    pub fail_shortcut_register_once: Mutex<bool>,
    pub fail_shortcut_unregister: Mutex<bool>,
    pub shortcut_collision: Mutex<bool>,
    pub shortcut_poll_failure: Mutex<bool>,
}
