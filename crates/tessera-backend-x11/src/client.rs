// SPDX-License-Identifier: GPL-3.0-or-later
//! The X11 client seam: the window handle checks every request makes, the batched reads and the geometry controller.

pub mod batch;
pub mod controller;

use tessera_backend::{BackendError, WindowId};
use x11rb::protocol::xproto::Window;
use x11rb::rust_connection::RustConnection;

use crate::xfwm4::ewmh::{self, Atoms};

/// The X11 id of a window, or [`BackendError::WindowGone`] for an id no X
/// window can have.
pub(crate) fn raw_window(window: WindowId) -> Result<Window, BackendError> {
    u32::try_from(window.raw()).map_err(|_| BackendError::WindowGone { window })
}

/// [`BackendError::WindowGone`] unless `window` is in `_NET_CLIENT_LIST`.
pub(crate) fn ensure_client(
    connection: &RustConnection,
    root: Window,
    atoms: &Atoms,
    window: WindowId,
) -> Result<(), BackendError> {
    if ewmh::read_client_list(connection, root, atoms)?.contains(&window) {
        Ok(())
    } else {
        Err(BackendError::WindowGone { window })
    }
}
