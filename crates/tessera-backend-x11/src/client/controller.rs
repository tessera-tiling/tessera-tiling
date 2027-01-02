// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry request encoding and reconciliation, and the window lifecycle debounce.

mod geometry_controller;

// `focus` is private: the pointer-warp tests reach this helper through here.
pub use crate::contracts::focus::calculate_warp_coordinates;
pub use geometry_controller::{GeometryController, encode_frame_request};

use std::time::Instant;

use tessera_backend::operation::{Clock, OperationId};
use tessera_backend::{BackendError, GeometryOutcome, WindowId};
use tessera_core::geometry::Rect;
use x11rb::protocol::xproto::{ConfigureWindowAux, Window};
use x11rb::rust_connection::RustConnection;

/// The X connection, root and atoms borrowed together for a session request.
#[derive(Clone, Copy)]
pub struct XSession<'a> {
    pub connection: &'a RustConnection,
    pub root: Window,
    pub atoms: &'a crate::xfwm4::ewmh::Atoms,
}
