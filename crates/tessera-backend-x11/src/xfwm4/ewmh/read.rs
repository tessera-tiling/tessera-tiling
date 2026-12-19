// SPDX-License-Identifier: GPL-3.0-or-later
//! Property reads: the live connection or a collected batch, and the readers over them.

use super::*;
use crate::error::malformed;
use crate::error::protocol_error;
use crate::error::window_failure;

/// The `long_length` every `GetProperty` here asks for, in 32-bit units.
pub const GET_PROPERTY_MAX_LONGS: u32 = 16_384;

/// Property value read from the server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Property {
    pub type_: Atom,
    pub format: u8,
    pub bytes: Vec<u8>,
}

/// Turns a `GetProperty` reply into a [`Property`], `None` when it is absent.
pub fn property_from_reply(reply: GetPropertyReply) -> Result<Option<Property>, BackendError> {
    if reply.type_ == 0 || reply.format == 0 {
        return Ok(None);
    }
    let bytes = match reply.format {
        8 => reply.value,
        32 => reply
            .value32()
            .ok_or_else(|| {
                BackendError::malformed("property", "format-32 value decoder rejected the reply")
            })?
            .flat_map(u32::to_ne_bytes)
            .collect(),
        format => {
            return Err(BackendError::malformed(
                "property",
                format!("unsupported property format {format}"),
            ));
        }
    };
    if reply.bytes_after != 0 {
        return Err(BackendError::malformed(
            "property",
            format!(
                "property reply truncated with {} bytes remaining",
                reply.bytes_after
            ),
        ));
    }
    Ok(Some(Property {
        type_: reply.type_,
        format: reply.format,
        bytes,
    }))
}

/// The bytes of a `WM_NORMAL_HINTS` value, which ICCCM stores as format 32.
fn normal_hints_bytes(property: &Property) -> Result<&[u8], BackendError> {
    if property.format != 32 {
        return Err(BackendError::malformed(
            WM_NORMAL_HINTS,
            "expected format 32",
        ));
    }
    Ok(&property.bytes)
}

/// Reads one property, returning `None` when it is absent.
///
/// `BadWindow` means the client went away between two requests: that is
/// [`BackendError::WindowGone`], which callers forget or treat as transient,
/// not a fatal protocol failure.
pub fn read_property(
    connection: &RustConnection,
    window: Window,
    property: Atom,
) -> Result<Option<Property>, BackendError> {
    connection
        .get_property(
            false,
            window,
            property,
            AtomEnum::ANY,
            0,
            GET_PROPERTY_MAX_LONGS,
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowInspect,
        ))?
        .reply()
        .map_err(|error| {
            window_failure(
                window,
                tessera_backend::BackendOperation::WindowInspect,
                error,
            )
        })
        .and_then(property_from_reply)
}

/// Where the per-window readers get their properties and atom names: the live
/// connection, or the replies of a batch already collected.
pub trait PropertySource {
    /// One property of one window, `None` when it is absent.
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError>;

    /// The name of an atom; a refusal is a protocol error.
    fn atom_name(&self, atom: Atom) -> Result<String, BackendError>;

    /// The name of an atom a client wrote into `_NET_WM_WINDOW_TYPE`: a
    /// refused atom is that client's malformed property, not a server fault.
    /// Sources that cannot tell the two apart keep this default.
    fn window_type_name(&self, atom: Atom) -> Result<String, BackendError> {
        self.atom_name(atom)
    }
}

impl PropertySource for RustConnection {
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError> {
        read_property(self, window, property)
    }

    fn atom_name(&self, atom: Atom) -> Result<String, BackendError> {
        let name = self
            .get_atom_name(atom)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowInspect,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowInspect,
            ))?;
        Ok(String::from_utf8_lossy(&name.name).into_owned())
    }

    fn window_type_name(&self, atom: Atom) -> Result<String, BackendError> {
        let name = self
            .get_atom_name(atom)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowInspect,
            ))?
            .reply()
            .map_err(atom_name_failure)?;
        Ok(String::from_utf8_lossy(&name.name).into_owned())
    }
}

/// A refused `GetAtomName` for an atom a client wrote into
/// `_NET_WM_WINDOW_TYPE`: `BadAtom` is that client's malformed property
/// (skipped per window), not a server fault. Monitor-name reads do not use it.
pub(crate) fn atom_name_failure(error: x11rb::errors::ReplyError) -> BackendError {
    match &error {
        x11rb::errors::ReplyError::X11Error(x11)
            if x11.error_kind == x11rb::protocol::ErrorKind::Atom =>
        {
            BackendError::malformed(NET_WM_WINDOW_TYPE, error.to_string())
        }
        _ => BackendError::fault(
            tessera_backend::BackendOperation::WindowInspect,
            crate::error::XFault::fault_kind(&error),
            error.to_string(),
        ),
    }
}

/// Where the size and the position of a client come from: the live
/// connection, or the replies a batch already collected.
///
/// `Ok(None)` is a client that went away; any other refusal is an error, so a
/// server fault never makes a window disappear from the inventory.
pub trait FrameSource {
    /// The size of a window.
    fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError>;

    /// The position of a window relative to the root window.
    fn translate(&self, window: Window, root: Window) -> Result<Option<(i16, i16)>, BackendError>;
}

/// `Ok(None)` for a vanished window, the error otherwise.
pub fn forget_gone<T>(read: Result<T, BackendError>) -> Result<Option<T>, BackendError> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(BackendError::WindowGone { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

impl FrameSource for RustConnection {
    fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError> {
        forget_gone(
            self.get_geometry(window)
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowGeometryRead,
                ))?
                .reply()
                .map(|reply| (reply.width, reply.height))
                .map_err(|error| {
                    window_failure(
                        window,
                        tessera_backend::BackendOperation::WindowGeometryRead,
                        error,
                    )
                }),
        )
    }

    fn translate(&self, window: Window, root: Window) -> Result<Option<(i16, i16)>, BackendError> {
        forget_gone(
            self.translate_coordinates(window, root, 0, 0)
                .map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowGeometryRead,
                ))?
                .reply()
                .map(|reply| (reply.dst_x, reply.dst_y))
                .map_err(|error| {
                    window_failure(
                        window,
                        tessera_backend::BackendOperation::WindowGeometryRead,
                        error,
                    )
                }),
        )
    }
}

/// Reads the window `_NET_SUPPORTING_WM_CHECK` names on the root: the identity of the window
/// manager that runs. Another window after a restart (`xfwm4 --replace` publishes a new one).
pub fn read_wm_check(
    connection: &RustConnection,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<Window>, BackendError> {
    let Some(property) = read_property(connection, root, atoms.net_supporting_wm_check)? else {
        return Ok(None);
    };
    let check_window = parse_cardinal(NET_SUPPORTING_WM_CHECK, &property.bytes)
        .map_err(malformed(NET_SUPPORTING_WM_CHECK))?;
    Ok((check_window != 0).then_some(check_window))
}

/// Reads the window manager name Xfwm4 publishes through
/// `_NET_SUPPORTING_WM_CHECK` + `_NET_WM_NAME` (xfwm4-4.20.0
/// `src/hints.c:436-443`).
///
/// Probing only reads properties: it never selects an event mask or takes a
/// window-manager role.
pub fn read_wm_name(
    connection: &RustConnection,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<String>, BackendError> {
    let Some(property) = read_property(connection, root, atoms.net_supporting_wm_check)? else {
        return Ok(None);
    };
    let check_window = parse_cardinal(NET_SUPPORTING_WM_CHECK, &property.bytes)
        .map_err(malformed(NET_SUPPORTING_WM_CHECK))?;
    if check_window == 0 {
        return Ok(None);
    }
    let Some(name) = read_property(connection, check_window, atoms.net_wm_name)? else {
        return Ok(None);
    };
    Ok(Some(parse_text(&name.bytes)))
}

/// Reads the managed client list (`_NET_CLIENT_LIST`).
pub fn read_client_list<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<Vec<WindowId>, BackendError> {
    let Some(property) = source.property(root, atoms.net_client_list)? else {
        return Ok(Vec::new());
    };
    parse_window_list(NET_CLIENT_LIST, &property.bytes).map_err(malformed(NET_CLIENT_LIST))
}

pub(crate) fn decode_stacking_property(
    property: Option<&Property>,
) -> Result<Option<Vec<WindowId>>, BackendError> {
    let Some(property) = property else {
        return Ok(None);
    };
    if property.type_ != u32::from(AtomEnum::WINDOW) || property.format != 32 {
        return Err(BackendError::malformed(
            NET_CLIENT_LIST_STACKING,
            "expected WINDOW format 32",
        ));
    }
    parse_window_list(NET_CLIENT_LIST_STACKING, &property.bytes)
        .map(Some)
        .map_err(malformed(NET_CLIENT_LIST_STACKING))
}

/// Reads clients in bottom-to-top stacking order, or None if the property is absent.
pub fn read_client_list_stacking<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<Vec<WindowId>>, BackendError> {
    let property = source.property(root, atoms.net_client_list_stacking)?;
    decode_stacking_property(property.as_ref())
}

/// Reads `_NET_ACTIVE_WINDOW`.
pub fn read_active_window<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<WindowId>, BackendError> {
    let Some(property) = source.property(root, atoms.net_active_window)? else {
        return Ok(None);
    };
    parse_active_window(NET_ACTIVE_WINDOW, &property.bytes).map_err(malformed(NET_ACTIVE_WINDOW))
}

/// Reads `_NET_CURRENT_DESKTOP` (XFCE's single global desktop index).
pub fn read_current_desktop<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<Option<u32>, BackendError> {
    let Some(property) = source.property(root, atoms.net_current_desktop)? else {
        return Ok(None);
    };
    parse_cardinal(NET_CURRENT_DESKTOP, &property.bytes)
        .map(Some)
        .map_err(malformed(NET_CURRENT_DESKTOP))
}

/// The most desktops a root property may claim. Any X client can write
/// `_NET_NUMBER_OF_DESKTOPS`, and the count sizes the workspace list of every
/// snapshot; the EWMH spec sets no limit, so this is a sanity bound.
const MAX_DESKTOPS: u32 = 4096;

/// Reads `_NET_NUMBER_OF_DESKTOPS`.
pub fn read_desktop_count<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<u32, BackendError> {
    let Some(property) = source.property(root, atoms.net_number_of_desktops)? else {
        return Ok(1);
    };
    parse_cardinal(NET_NUMBER_OF_DESKTOPS, &property.bytes)
        .map_err(malformed(NET_NUMBER_OF_DESKTOPS))
        .and_then(|count| {
            if count > MAX_DESKTOPS {
                return Err(BackendError::malformed(
                    NET_NUMBER_OF_DESKTOPS,
                    format!("{count} desktops is above the limit of {MAX_DESKTOPS}"),
                ));
            }
            Ok(count)
        })
}

/// Reads the desktop names, for presentation only.
pub fn read_desktop_names<S: PropertySource + ?Sized>(
    source: &S,
    root: Window,
    atoms: &Atoms,
) -> Result<Vec<String>, BackendError> {
    let Some(property) = source.property(root, atoms.net_desktop_names)? else {
        return Ok(Vec::new());
    };
    Ok(parse_desktop_names(&property.bytes))
}

/// Reads one client's `_NET_WM_DESKTOP`.
pub fn read_window_desktop(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<Option<u32>, BackendError> {
    let Some(property) = source.property(window, atoms.net_wm_desktop)? else {
        return Ok(None);
    };
    parse_cardinal(NET_WM_DESKTOP, &property.bytes)
        .map(Some)
        .map_err(malformed(NET_WM_DESKTOP))
}

/// Reads one client's frame extents; `None` when the property is absent.
///
/// xfwm4 4.20.0 writes `_NET_FRAME_EXTENTS` for every framed client
/// (`clientFrame`, `src/client.c:2035`), with explicit zeros when the client
/// is undecorated (`src/hints.c:568-582`). An absent property is therefore not
/// "undecorated" (that is `Some` of zeros) but an anomaly, such as a race with
/// the framing, and the extents are unknown. Callers that need a number to
/// compute a geometry fall back to zero themselves; callers that report the
/// extents must keep the `None`.
pub fn read_frame_extents(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<Option<FrameExtents>, BackendError> {
    let Some(property) = source.property(window, atoms.net_frame_extents)? else {
        return Ok(None);
    };
    parse_frame_extents(&property.bytes)
        .map(Some)
        .map_err(malformed(NET_FRAME_EXTENTS))
}

/// Reads one client's state flags from `_NET_WM_STATE` and ICCCM `WM_STATE`. `current` is the
/// root's `_NET_CURRENT_DESKTOP` when the caller read it; without it off-space is unread.
pub fn read_window_state(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
    current: Option<u32>,
) -> Result<WindowState, BackendError> {
    let net_wm_state = source
        .property(window, atoms.net_wm_state)?
        .map(|property| parse_net_wm_state(&property.bytes, &atoms.table()))
        .transpose()
        .map_err(malformed(NET_WM_STATE))?;
    let icccm_iconic = source
        .property(window, atoms.wm_state)?
        .map(|property| parse_icccm_iconic(&property.bytes))
        .transpose()
        .map_err(malformed(WM_STATE))?;
    // An absent `WM_NORMAL_HINTS` sets no size bound: a known false.
    let fixed_size = match source.property(window, atoms.wm_normal_hints)? {
        Some(property) => parse_normal_hints_fixed_size(normal_hints_bytes(&property)?)
            .map_err(malformed(WM_NORMAL_HINTS))?,
        None => false,
    };
    let desktop = read_window_desktop(source, window, atoms)?;
    Ok(window_state(
        net_wm_state,
        icccm_iconic,
        Observed::Known(fixed_size),
        desktop,
        current,
    ))
}

/// Reads `_NET_WM_WINDOW_TYPE` only, in preference order.
pub fn read_window_types(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<Vec<WindowType>, BackendError> {
    let Some(property) = source.property(window, atoms.net_wm_window_type)? else {
        return Ok(Vec::new());
    };
    window_type_atoms(&property)?
        .into_iter()
        .map(|atom| Ok(window_type_from_name(&source.window_type_name(atom)?)))
        .collect()
}

/// The atoms a `_NET_WM_WINDOW_TYPE` property lists, in preference order.
pub fn window_type_atoms(property: &Property) -> Result<Vec<Atom>, BackendError> {
    cardinals(NET_WM_WINDOW_TYPE, &property.bytes).map_err(malformed(NET_WM_WINDOW_TYPE))
}

/// WM_CLASS (second field) of the XFCE panel process. Its plugin windows, such
/// as the workspace switcher, are NORMAL-typed clients that must never be tiled.
pub const XFCE_PANEL_CLASS: &str = "Xfce4-panel";

/// Reads real classification inputs on the existing session connection.
pub fn read_window_metadata(
    source: &(impl PropertySource + ?Sized),
    window: Window,
    atoms: &Atoms,
) -> Result<WindowMetadata, BackendError> {
    let mut metadata = WindowMetadata::default();
    let name_property = match source.property(window, atoms.net_wm_name)? {
        Some(property) => Some(property),
        None => source.property(window, AtomEnum::WM_NAME.into())?,
    };
    if let Some(property) = name_property {
        metadata.title = parse_property_text(property.type_, &property.bytes);
    }
    if let Some(property) = source.property(window, atoms.wm_class)? {
        let mut parts = property.bytes.split(|byte| *byte == 0);
        metadata.instance = parts
            .next()
            .map(|bytes| parse_property_text(property.type_, bytes))
            .unwrap_or_default();
        metadata.class = parts
            .next()
            .map(|bytes| parse_property_text(property.type_, bytes))
            .unwrap_or_default();
    }
    // A client may omit or lie about the pid, and a remote client names a process on another
    // host: the pid is a hint, so an unreadable property is no pid, not an error.
    if let Some(property) = source.property(window, atoms.net_wm_pid)? {
        metadata.pid = parse_cardinal("_NET_WM_PID", &property.bytes)
            .ok()
            .filter(|pid| *pid != 0);
    }
    // Xfwm4 4.20.0 `src/hints.c:650-675` reads WM_TRANSIENT_FOR.
    metadata.parent = parse_transient_for(
        source
            .property(window, atoms.wm_transient_for)?
            .as_ref()
            .map(|property| property.bytes.as_slice()),
    );
    if let Some(property) = source.property(window, atoms.wm_normal_hints)? {
        let bytes = normal_hints_bytes(&property)?;
        metadata.minimum_size =
            parse_normal_hints_minimum(bytes).map_err(malformed(WM_NORMAL_HINTS))?;
        metadata.maximum_size =
            parse_normal_hints_maximum(bytes).map_err(malformed(WM_NORMAL_HINTS))?;
    }
    metadata.window_types = read_window_types(source, window, atoms)?;
    if let Some(property) = source.property(window, atoms.wm_hints)? {
        let hints = cardinals(WM_HINTS, &property.bytes).map_err(malformed(WM_HINTS))?;
        if hints.first().is_some_and(|flags| flags & 1 != 0) {
            metadata.accepts_input = Some(
                *hints
                    .get(1)
                    .ok_or_else(|| BackendError::malformed(WM_HINTS, "missing input field"))?
                    != 0,
            );
        }
    }
    Ok(metadata)
}
