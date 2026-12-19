// SPDX-License-Identifier: GPL-3.0-or-later
//! The X11 and xfwm4 protocol: EWMH properties and atoms, RandR outputs, XKB keyboards,
//! decorations, the debug inspection reads and the drag filter.

pub mod debug;
pub mod decorations;
pub mod ewmh;
pub mod keyboard;
pub mod mouse_filter;
pub mod randr;

use tessera_backend::BackendError;
use tessera_backend::capabilities::has_logical_outputs;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::rust_connection::RustConnection;

use crate::error::protocol_error;

/// The RandR `(major, minor)` version that introduces logical monitors
/// (`GetMonitors`). Older servers fall back to physical outputs.
pub(crate) const LOGICAL_MONITORS_RANDR: (u32, u32) = (1, 5);

/// The RandR `(major, minor)` version that introduces physical output
/// enumeration; older servers are refused.
pub(crate) const PHYSICAL_OUTPUTS_RANDR: (u32, u32) = (1, 2);

/// Whether a negotiated RandR `(major, minor)` version has logical monitors.
pub(crate) fn has_logical_monitors(version: (u32, u32)) -> bool {
    has_logical_outputs(version, LOGICAL_MONITORS_RANDR)
}

/// The RandR `(major, minor)` version the server negotiates for `QueryVersion`.
pub(crate) fn randr_version(connection: &RustConnection) -> Result<(u32, u32), BackendError> {
    let reply = connection
        .randr_query_version(1, 5)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::OutputEnumerate,
        ))?
        .reply()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::OutputEnumerate,
        ))?;
    Ok((reply.major_version, reply.minor_version))
}

#[cfg(test)]
mod logical_monitor_tests {
    use super::*;

    #[test]
    fn logical_monitors_begin_at_randr_1_5() {
        assert!(!has_logical_monitors((1, 1)));
        assert!(!has_logical_monitors((1, 4)));
        assert!(has_logical_monitors((1, 5)));
        assert!(has_logical_monitors((2, 0)));
    }
}
