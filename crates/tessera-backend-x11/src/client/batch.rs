// SPDX-License-Identifier: GPL-3.0-or-later
//! Batched X11 requests.
//!
//! A tick reads the properties of every observed window. Asked one window at
//! a time, the server answers one request per round trip, so the tick waits as
//! many times as there are windows to read. The batch sends every request of
//! the tick before it reads a single reply: the server answers them in one
//! burst, so the number of round trips stops growing with the number of
//! windows.
//!
//! The requests keep the order the sequential reads had, so a reply always
//! answers the request that was sent for it, and the readers see the same
//! values they saw before, per window.
//!
//! The batch also stops asking for what has not changed. The [`ReadCache`]
//! keeps what the server answered for every client and forgets exactly what an
//! X event announces as changed, so a steady tick sends no per-window request
//! at all, whatever the number of windows.

mod collect;
mod read_cache;
mod transport;

pub use crate::session::driver::SETTLE_DEADLINE;
pub use crate::session::inventory::window_info;
pub use collect::{Collected, Plan, Prefetch, collect, collect_cached};
pub use read_cache::{CachedReader, ReadCache};
pub use transport::{Reply, Request, Transport, X11Transport};

use collect::WindowReplies;

use std::collections::HashMap;
use std::time::{Duration, Instant};
use x11rb::cookie::{Cookie, VoidCookie};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as XprotoExt, EventMask,
    GetAtomNameReply, GetGeometryReply, GetPropertyReply, QueryTreeReply,
    TranslateCoordinatesReply, Window,
};
use x11rb::rust_connection::RustConnection;

use tessera_backend::{BackendError, WindowId, WindowMetadata};

use crate::xfwm4::ewmh::{self, Atoms, Property};

#[cfg(test)]
mod tests;
