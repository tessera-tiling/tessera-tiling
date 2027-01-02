// SPDX-License-Identifier: GPL-3.0-or-later
//! Client messages to the window manager and how they are sent.

use super::*;
use crate::client::raw_window;
use crate::error::malformed;
use crate::error::protocol_error;

/// Builds a `_NET_WM_DESKTOP` client message event to request moving a window to a workspace.
///
/// Under EWMH 1.5:
/// - `window`: the window to be affected
/// - `net_wm_desktop`: the interned `_NET_WM_DESKTOP` atom (message type)
/// - `format`: 32
/// - `data32[0]`: target desktop index
/// - `data32[1]`: source indication (2 = pager / direct user action controller)
///
/// xfwm4-4.20.0 consumes it in `src/events.c:1913` and applies it in
/// `clientUpdateNetWmDesktop` (`src/netwm.c:286-319`).
pub fn build_net_wm_desktop_client_message(
    window: u32,
    net_wm_desktop: Atom,
    desktop_index: u32,
) -> ClientMessageEvent {
    ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window,
        type_: net_wm_desktop,
        data: ClientMessageData::from([desktop_index, 2, 0, 0, 0]),
    }
}

/// A root-window `SendEvent` request carrying one EWMH client message.
#[derive(Debug, Clone)]
pub struct ClientMessageDispatch {
    /// Window the event is sent to: the root for EWMH requests, the client
    /// window for the ICCCM `WM_DELETE_WINDOW` handshake.
    pub destination: Window,
    /// Event mask the destination selected for this event type.
    pub event_mask: x11rb::protocol::xproto::EventMask,
    /// The client message itself.
    pub event: ClientMessageEvent,
}

/// Wraps `event` for delivery to the root window with the EWMH-mandated
/// `SubstructureRedirect | SubstructureNotify` mask.
pub fn root_dispatch(root: Window, event: ClientMessageEvent) -> ClientMessageDispatch {
    use x11rb::protocol::xproto::EventMask;
    ClientMessageDispatch {
        destination: root,
        event_mask: EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    }
}

/// Builds the ICCCM 4.1.4 `WM_CHANGE_STATE` client message requesting `IconicState`.
///
/// - `window`: the client window to iconify
/// - `wm_change_state`: the interned `WM_CHANGE_STATE` atom (message type)
/// - `format`: 32
/// - `data32[0]`: `IconicState` (3)
pub fn build_change_state_client_message(
    window: Window,
    wm_change_state: Atom,
) -> ClientMessageEvent {
    ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window,
        type_: wm_change_state,
        data: ClientMessageData::from([ICONIC_STATE, 0, 0, 0, 0]),
    }
}

/// Wraps the `WM_CHANGE_STATE` request for delivery to the root window.
///
/// ICCCM 4.1.4 sends it to the root with `SubstructureRedirect | SubstructureNotify`,
/// so the window manager, not the client, performs the iconification.
pub fn change_state_dispatch(
    root: Window,
    window: Window,
    wm_change_state: Atom,
) -> ClientMessageDispatch {
    root_dispatch(
        root,
        build_change_state_client_message(window, wm_change_state),
    )
}

/// The `_NET_WM_STATE` atoms of `window`; empty when the property is unset.
fn read_wm_states(
    connection: &RustConnection,
    window: Window,
    atoms: &Atoms,
) -> Result<Vec<u32>, BackendError> {
    match read_property(connection, window, atoms.net_wm_state)? {
        Some(property) => {
            cardinals("_NET_WM_STATE", &property.bytes).map_err(malformed("_NET_WM_STATE"))
        }
        None => Ok(Vec::new()),
    }
}

/// Removes maximization from a window before the core places it. A maximized
/// client ignores the tile frame, so tiling never leaves one
/// maximized (`_NET_WM_STATE` remove, EWMH 1.3 client message action 0).
pub fn clear_maximized(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    let states = read_wm_states(connection, window, atoms)?;
    let horz = atoms.net_wm_state_maximized_horz;
    let vert = atoms.net_wm_state_maximized_vert;
    if !states.iter().any(|&state| state == horz || state == vert) {
        return Ok(false);
    }
    send_client_message(
        connection,
        root,
        window,
        atoms.net_wm_state,
        [0, horz, vert, 2, 0],
    )?;
    Ok(true)
}

/// Maximizes a window through the EWMH `_NET_WM_STATE` client message, in both
/// directions. Xfwm4-4.20.0 handles the message in `src/netwm.c:410-463` and
/// advertises both state atoms in `_NET_SUPPORTED` (`src/hints.c:403-404`); a
/// window already maximized costs one read and no message.
///
/// A window maximized in one direction is sent a TOGGLE (action 2) of the
/// missing atom alone. An ADD of both atoms de-maximizes it, which the live
/// contract test observes: `FLAG_TEST` returns the masked bits
/// (`src/client.h:214`), so `src/netwm.c:417-430` seeds `mode` with the
/// direction the window already has and completes it to both, and
/// `clientNewMaxState` reads that on a maximized window as a full de-maximize
/// (`src/client.c:3229-3246`). A TOGGLE builds `mode` from the message's atoms
/// only (`src/netwm.c:447-461`), and `clientNewMaxState` sets the direction the
/// window lacks (`src/client.c:3248-3286`).
pub fn request_maximized(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    let horz = atoms.net_wm_state_maximized_horz;
    let vert = atoms.net_wm_state_maximized_vert;
    let states = read_wm_states(connection, window, atoms)?;
    let data = match (states.contains(&horz), states.contains(&vert)) {
        (true, true) => return Ok(false),
        (false, false) => [1, horz, vert, 2, 0],
        (true, false) => [2, vert, 0, 2, 0],
        (false, true) => [2, horz, 0, 2, 0],
    };
    send_client_message(connection, root, window, atoms.net_wm_state, data)?;
    Ok(true)
}

/// The pixel value of `rgb` in a TrueColor or DirectColor visual: each channel scaled to its
/// mask. `None` for a palette visual, which has no such value.
pub fn visual_pixel(
    class: x11rb::protocol::xproto::VisualClass,
    masks: [u32; 3],
    rgb: [u8; 3],
) -> Option<u32> {
    use x11rb::protocol::xproto::VisualClass;
    if !matches!(class, VisualClass::TRUE_COLOR | VisualClass::DIRECT_COLOR) {
        return None;
    }
    Some(
        masks
            .into_iter()
            .zip(rgb)
            .filter(|(mask, _)| *mask != 0)
            .fold(0, |pixel, (mask, channel)| {
                let top = (1u64 << mask.count_ones()) - 1;
                let scaled = (u64::from(channel) * top + 127) / 255;
                pixel | ((scaled as u32) << mask.trailing_zeros())
            }),
    )
}

/// Sets the background pixel of `window` to `rgb` (`ChangeWindowAttributes`, `CWBackPixel`),
/// which the server paints into the window until the client draws. Core-protocol requests
/// are checked: the server's error, if any, is returned. `Ok(false)` is a window whose visual
/// has no pixel for `rgb` (a palette); nothing was sent.
pub fn set_background_rgb(
    connection: &RustConnection,
    window: Window,
    rgb: [u8; 3],
) -> Result<bool, BackendError> {
    use x11rb::protocol::xproto::ChangeWindowAttributesAux;
    let visual = connection
        .get_window_attributes(window)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowInspect,
        ))?
        .reply()
        .map_err(|error| {
            crate::error::window_failure(
                window,
                tessera_backend::BackendOperation::WindowInspect,
                error,
            )
        })?
        .visual;
    let pixel = {
        use x11rb::connection::Connection;
        connection
            .setup()
            .roots
            .iter()
            .flat_map(|screen| &screen.allowed_depths)
            .flat_map(|depth| &depth.visuals)
            .find(|candidate| candidate.visual_id == visual)
            .and_then(|found| {
                visual_pixel(
                    found.class,
                    [found.red_mask, found.green_mask, found.blue_mask],
                    rgb,
                )
            })
    };
    let Some(pixel) = pixel else {
        return Ok(false);
    };
    connection
        .change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new().background_pixel(pixel),
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?
        .check()
        .map_err(|error| {
            crate::error::window_failure(
                window,
                tessera_backend::BackendOperation::WindowObserve,
                error,
            )
        })?;
    Ok(true)
}

/// Marks `window`, a window of this process, as one that takes no focus: `WM_HINTS` refuses the
/// input and `WM_PROTOCOLS` does not offer `WM_TAKE_FOCUS` (ICCCM 4.1.7, the "No Input" model).
/// Everything else the two properties hold stays. A window that is marked already is left alone.
pub fn refuse_focus(
    connection: &RustConnection,
    window: Window,
    atoms: &Atoms,
) -> Result<(), BackendError> {
    use x11rb::protocol::xproto::PropMode;
    use x11rb::wrapper::ConnectionExt as _;
    const INPUT_HINT: u32 = 1;
    const WM_HINTS_ELEMENTS: usize = 9;

    let items = |property, name| -> Result<Vec<u32>, BackendError> {
        read_property(connection, window, property)?.map_or_else(
            || Ok(Vec::new()),
            |read| parse_cardinals(name, &read.bytes).map_err(malformed(name)),
        )
    };
    let write = |property: Atom, type_: Atom, items: &[u32]| {
        let operation = tessera_backend::BackendOperation::WindowObserve;
        connection
            .change_property32(PropMode::REPLACE, window, property, type_, items)
            .map_err(protocol_error(operation))?
            .check()
            .map_err(|error| crate::error::window_failure(window, operation, error))
    };
    let mut hints = items(atoms.wm_hints, WM_HINTS)?;
    let refuses = |hints: &[u32]| matches!(hints, [flags, 0, ..] if flags & INPUT_HINT != 0);
    if !refuses(&hints) {
        hints.resize(WM_HINTS_ELEMENTS, 0);
        hints[0] |= INPUT_HINT;
        hints[1] = 0;
        write(atoms.wm_hints, atoms.wm_hints, &hints)?;
    }
    let mut protocols = items(atoms.wm_protocols, WM_PROTOCOLS)?;
    if protocols.contains(&atoms.wm_take_focus) {
        protocols.retain(|&protocol| protocol != atoms.wm_take_focus);
        write(atoms.wm_protocols, AtomEnum::ATOM.into(), &protocols)?;
    }
    Ok(())
}

/// Asks the window manager to keep `window` above the others (`_NET_WM_STATE_ADD` of
/// `_NET_WM_STATE_ABOVE`, source indication 2: a pager/tool). The change is the window
/// manager's to make; [`window_is_above`] reads it back.
pub fn request_above(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<(), BackendError> {
    send_client_message(
        connection,
        root,
        window,
        atoms.net_wm_state,
        [1, atoms.net_wm_state_above, 0, 2, 0],
    )
}

/// Whether `_NET_WM_STATE` of `window` currently lists `_NET_WM_STATE_ABOVE`.
pub fn window_is_above(
    connection: &RustConnection,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    Ok(read_wm_states(connection, window, atoms)?.contains(&atoms.net_wm_state_above))
}
/// Builds the `_NET_WM_STATE` client message event placing `window` in, or
/// taking it out of, real fullscreen.
///
/// Under EWMH 1.3 `data32` carries the action (1 = ADD, 0 = REMOVE), the
/// `_NET_WM_STATE_FULLSCREEN` atom, no second atom, and source indication 2
/// (a pager/tool). Delivery matches every other state message here: to the
/// root with `SubstructureRedirect | SubstructureNotify` (see
/// xfwm4-4.20.0 `src/events.c:1913-1941`), so the window manager performs it.
pub fn fullscreen_dispatch(
    root: Window,
    window: Window,
    net_wm_state: Atom,
    fullscreen: Atom,
    enable: bool,
) -> ClientMessageDispatch {
    let action = u32::from(enable);
    root_dispatch(
        root,
        ClientMessageEvent::new(32, window, net_wm_state, [action, fullscreen, 0, 2, 0]),
    )
}

/// Asks xfwm4 to place `window` in real fullscreen (`_NET_WM_STATE` ADD of
/// `_NET_WM_STATE_FULLSCREEN`); a window already fullscreen costs one read
/// and no message.
pub fn request_fullscreen(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    if window_is_fullscreen(connection, window, atoms)? {
        return Ok(false);
    }
    send_dispatch(
        connection,
        fullscreen_dispatch(
            root,
            window,
            atoms.net_wm_state,
            atoms.net_wm_state_fullscreen,
            true,
        ),
    )?;
    Ok(true)
}

/// Asks xfwm4 to take `window` out of real fullscreen (`_NET_WM_STATE`
/// REMOVE of `_NET_WM_STATE_FULLSCREEN`); a window not fullscreen costs one
/// read and no message.
pub fn clear_fullscreen(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    if !window_is_fullscreen(connection, window, atoms)? {
        return Ok(false);
    }
    send_dispatch(
        connection,
        fullscreen_dispatch(
            root,
            window,
            atoms.net_wm_state,
            atoms.net_wm_state_fullscreen,
            false,
        ),
    )?;
    Ok(true)
}

/// Whether `_NET_WM_STATE` of `window` currently lists
/// `_NET_WM_STATE_FULLSCREEN`.
pub fn window_is_fullscreen(
    connection: &RustConnection,
    window: Window,
    atoms: &Atoms,
) -> Result<bool, BackendError> {
    Ok(read_wm_states(connection, window, atoms)?.contains(&atoms.net_wm_state_fullscreen))
}

/// Only a client message asks the WM to perform an operation; setting the
/// observed property directly does not. See xfwm4-4.20.0 `src/events.c:1913-1941`.
pub fn send_client_message(
    connection: &RustConnection,
    root: Window,
    window: Window,
    atom: Atom,
    data: [u32; 5],
) -> Result<(), BackendError> {
    send_dispatch(
        connection,
        root_dispatch(root, ClientMessageEvent::new(32, window, atom, data)),
    )
}

/// Sends a prepared [`ClientMessageDispatch`] and flushes the connection.
pub fn send_dispatch(
    connection: &RustConnection,
    dispatch: ClientMessageDispatch,
) -> Result<(), BackendError> {
    use x11rb::connection::Connection;
    connection
        .send_event(
            false,
            dispatch.destination,
            dispatch.event_mask,
            dispatch.event,
        )
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?
        .check()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowObserve,
        ))?;
    connection.flush().map_err(protocol_error(
        tessera_backend::BackendOperation::WindowObserve,
    ))
}

/// Builds the root-window `SendEvent` that asks Xfwm4 to move `window` to
/// `workspace` (`_NET_WM_DESKTOP` client message, source indication 2).
///
/// xfwm4-4.20.0 handles it in `src/events.c:1913` and
/// `clientUpdateNetWmDesktop` (`src/netwm.c:286-319`).
pub fn workspace_throw_dispatch(
    root: Window,
    window: WindowId,
    net_wm_desktop: Atom,
    workspace: WorkspaceId,
) -> Result<ClientMessageDispatch, BackendError> {
    let raw = raw_window(window)?;
    Ok(root_dispatch(
        root,
        build_net_wm_desktop_client_message(raw, net_wm_desktop, workspace.raw()),
    ))
}

/// Sends `window` to `workspace` by dispatching `_NET_WM_DESKTOP` to the root.
pub fn send_window_to_workspace(
    connection: &RustConnection,
    root: Window,
    window: WindowId,
    net_wm_desktop: Atom,
    workspace: WorkspaceId,
) -> Result<(), BackendError> {
    send_dispatch(
        connection,
        workspace_throw_dispatch(root, window, net_wm_desktop, workspace)?,
    )
}

/// Builds the root-window `SendEvent` that asks Xfwm4 to mark `window` sticky
/// (`0xFFFFFFFF`) or pin it to `current_workspace` (`_NET_WM_DESKTOP` client message).
pub fn window_sticky_dispatch(
    root: Window,
    window: WindowId,
    net_wm_desktop: Atom,
    sticky: bool,
    current_workspace: WorkspaceId,
) -> Result<ClientMessageDispatch, BackendError> {
    let raw = raw_window(window)?;
    let target = if sticky {
        ALL_DESKTOPS
    } else {
        current_workspace.raw()
    };
    Ok(root_dispatch(
        root,
        build_net_wm_desktop_client_message(raw, net_wm_desktop, target),
    ))
}

/// Sets whether `window` is sticky across all workspaces by dispatching `_NET_WM_DESKTOP` to the root.
pub fn send_window_sticky(
    connection: &RustConnection,
    root: Window,
    window: WindowId,
    net_wm_desktop: Atom,
    sticky: bool,
    current_workspace: WorkspaceId,
) -> Result<(), BackendError> {
    send_dispatch(
        connection,
        window_sticky_dispatch(root, window, net_wm_desktop, sticky, current_workspace)?,
    )
}
