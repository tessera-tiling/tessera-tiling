// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads and writes of the `_MOTIF_WM_HINTS` property Tessera saves and restores.

use super::*;

/// Whether the window still carries a value Tessera wrote over `saved`: its
/// hidden value ([`SavedMotifHints::hidden`]), or the shown value of a
/// restore that timed out ([`SavedMotifHints::shown`]). Both follow from the memento alone, so a later
/// session recognises them after a crash.
pub(super) fn holds_tessera_hints(
    connection: &RustConnection,
    raw: Window,
    saved: &SavedMotifHints,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    let Some(property) = ewmh::read_property(connection, raw, atoms.motif_wm_hints)? else {
        return Ok(false);
    };
    if property.type_ != atoms.motif_wm_hints || property.format != 32 {
        return Ok(false);
    }
    let items = ewmh::parse_cardinals(MOTIF_WM_HINTS, &property.bytes)
        .map_err(malformed(MOTIF_WM_HINTS))?;
    Ok(items == saved.hidden(atoms.motif_wm_hints) || items == saved.shown(atoms.motif_wm_hints))
}

/// Whether `_NET_FRAME_EXTENTS` reads non-zero (`shown`) or zero (hidden),
/// one read, no wait. Absent extents are neither: xfwm4 has not reported yet.
pub(super) fn frame_is(
    connection: &RustConnection,
    raw: Window,
    atoms: &Atoms,
    shown: bool,
) -> Result<bool, BackendError> {
    Ok(ewmh::read_frame_extents(connection, raw, atoms)?
        .is_some_and(|extents| has_frame(extents) == shown))
}

/// Whether any side of the frame is non-zero. Compared with the default, not
/// summed: each side is client-controlled and the `u32` sum can wrap to zero.
pub(super) fn has_frame(extents: tessera_backend::FrameExtents) -> bool {
    extents != tessera_backend::FrameExtents::default()
}

/// The memento of a window, `None` when Tessera never hid it.
pub(super) fn read_saved(
    connection: &RustConnection,
    raw: Window,
    atoms: &Atoms,
) -> Result<Option<SavedMotifHints>, BackendError> {
    match ewmh::read_property(connection, raw, atoms.tessera_saved_motif_wm_hints)? {
        None => Ok(None),
        Some(property) if property.format == 32 => {
            SavedMotifHints::decode(&property.bytes).map(Some)
        }
        Some(property) => Err(BackendError::malformed(
            TESSERA_SAVED_MOTIF_WM_HINTS,
            format!("expected format 32, got {}", property.format),
        )),
    }
}

/// Replaces one property of the window and waits for the server to accept
/// it.
pub(super) fn write(
    connection: &RustConnection,
    raw: Window,
    property: Atom,
    type_: Atom,
    items: &[u32],
) -> Result<(), BackendError> {
    connection
        .change_property32(PropMode::REPLACE, raw, property, type_, items)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::DecorationSet,
        ))?
        .check()
        .map_err(|error| {
            window_failure(raw, tessera_backend::BackendOperation::DecorationSet, error)
        })
}

/// Deletes one property of the window and waits for the server to accept it.
pub(super) fn delete(
    connection: &RustConnection,
    raw: Window,
    property: Atom,
) -> Result<(), BackendError> {
    connection
        .delete_property(raw, property)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::DecorationSet,
        ))?
        .check()
        .map_err(|error| {
            window_failure(raw, tessera_backend::BackendOperation::DecorationSet, error)
        })
}
