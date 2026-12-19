// SPDX-License-Identifier: GPL-3.0-or-later
//! The transport a tick's requests travel on: the live connection, or a fake in the tests.

use super::*;
use crate::error::protocol_error;
use crate::error::window_failure;

/// One request the session sends to the X server.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request {
    /// Selects the events the session needs from one client window.
    Mask { window: Window },
    /// The parent of a client window, which is the frame that holds it.
    Tree { window: Window },
    /// One property of one window.
    Property { window: Window, property: Atom },
    /// The size of a client window.
    Geometry { window: Window },
    /// The position of a client window relative to the root window.
    Translate { window: Window, root: Window },
    /// The name of an atom.
    AtomName { atom: Atom },
}

/// The answer to one request, in the order the requests were sent.
#[derive(Debug)]
pub enum Reply {
    /// Whether the server accepted the event mask of a client window.
    Mask(Result<(), BackendError>),
    /// The parent of a window and its children.
    Tree(Result<(Window, Vec<Window>), BackendError>),
    /// One property of one window.
    Property(Result<Option<Property>, BackendError>),
    /// The width and the height of a window.
    Geometry(Result<(u16, u16), BackendError>),
    /// The position of a window relative to the root window.
    Translate(Result<(i16, i16), BackendError>),
    /// The name of an atom.
    AtomName(Result<String, BackendError>),
}

/// A connection that answers the requests of a tick in one burst.
///
/// The transport is generic so the inventory can be exercised without an X
/// server: the test transport counts the round trips a tick costs.
pub trait Transport {
    /// Sends one request. Its reply is read by [`Transport::resolve`].
    fn send(&mut self, request: Request) -> Result<(), BackendError>;

    /// Reads the reply of every request sent so far, in request order.
    fn resolve(&mut self) -> Vec<Reply>;
}

/// The X11 connection behind a [`Transport`].
pub struct X11Transport<'a> {
    connection: &'a RustConnection,
    pending: Vec<Pending<'a>>,
}

/// A request that the X server has not answered yet.
enum Pending<'a> {
    Mask(Window, VoidCookie<'a, RustConnection>),
    Tree(Window, Cookie<'a, RustConnection, QueryTreeReply>),
    Property(Window, Cookie<'a, RustConnection, GetPropertyReply>),
    Geometry(Window, Cookie<'a, RustConnection, GetGeometryReply>),
    Translate(
        Window,
        Cookie<'a, RustConnection, TranslateCoordinatesReply>,
    ),
    AtomName(Cookie<'a, RustConnection, GetAtomNameReply>),
}

impl<'a> X11Transport<'a> {
    /// Binds the transport to the connection the requests travel on.
    pub fn new(connection: &'a RustConnection) -> Self {
        Self {
            connection,
            pending: Vec::new(),
        }
    }
}

impl Transport for X11Transport<'_> {
    fn send(&mut self, request: Request) -> Result<(), BackendError> {
        let pending = match request {
            Request::Mask { window } => Pending::Mask(
                window,
                self.connection
                    .change_window_attributes(
                        window,
                        &ChangeWindowAttributesAux::new().event_mask(
                            EventMask::PROPERTY_CHANGE
                                | EventMask::STRUCTURE_NOTIFY
                                | EventMask::ENTER_WINDOW
                                | EventMask::LEAVE_WINDOW,
                        ),
                    )
                    .map_err(protocol_error(
                        tessera_backend::BackendOperation::WindowObserve,
                    ))?,
            ),
            Request::Tree { window } => Pending::Tree(
                window,
                self.connection.query_tree(window).map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowEnumerate,
                ))?,
            ),
            Request::Property { window, property } => Pending::Property(
                window,
                self.connection
                    .get_property(
                        false,
                        window,
                        property,
                        x11rb::protocol::xproto::AtomEnum::ANY,
                        0,
                        ewmh::GET_PROPERTY_MAX_LONGS,
                    )
                    .map_err(protocol_error(
                        tessera_backend::BackendOperation::WindowInspect,
                    ))?,
            ),
            Request::Geometry { window } => Pending::Geometry(
                window,
                self.connection
                    .get_geometry(window)
                    .map_err(protocol_error(
                        tessera_backend::BackendOperation::WindowGeometryRead,
                    ))?,
            ),
            Request::Translate { window, root } => Pending::Translate(
                window,
                self.connection
                    .translate_coordinates(window, root, 0, 0)
                    .map_err(protocol_error(
                        tessera_backend::BackendOperation::WindowGeometryRead,
                    ))?,
            ),
            Request::AtomName { atom } => {
                Pending::AtomName(self.connection.get_atom_name(atom).map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowInspect,
                ))?)
            }
        };
        self.pending.push(pending);
        Ok(())
    }

    fn resolve(&mut self) -> Vec<Reply> {
        self.pending
            .drain(..)
            .map(|pending| match pending {
                Pending::Mask(window, cookie) => Reply::Mask(cookie.check().map_err(|error| {
                    window_failure(
                        window,
                        tessera_backend::BackendOperation::WindowObserve,
                        error,
                    )
                })),
                Pending::Tree(window, cookie) => Reply::Tree(
                    cookie
                        .reply()
                        .map(|reply| (reply.parent, reply.children))
                        .map_err(|error| {
                            window_failure(
                                window,
                                tessera_backend::BackendOperation::WindowEnumerate,
                                error,
                            )
                        }),
                ),
                Pending::Property(window, cookie) => Reply::Property(
                    cookie
                        .reply()
                        .map_err(|error| {
                            window_failure(
                                window,
                                tessera_backend::BackendOperation::WindowInspect,
                                error,
                            )
                        })
                        .and_then(ewmh::property_from_reply),
                ),
                Pending::Geometry(window, cookie) => Reply::Geometry(
                    cookie
                        .reply()
                        .map(|reply| (reply.width, reply.height))
                        .map_err(|error| {
                            window_failure(
                                window,
                                tessera_backend::BackendOperation::WindowGeometryRead,
                                error,
                            )
                        }),
                ),
                Pending::Translate(window, cookie) => Reply::Translate(
                    cookie
                        .reply()
                        .map(|reply| (reply.dst_x, reply.dst_y))
                        .map_err(|error| {
                            window_failure(
                                window,
                                tessera_backend::BackendOperation::WindowGeometryRead,
                                error,
                            )
                        }),
                ),
                Pending::AtomName(cookie) => Reply::AtomName(
                    cookie
                        .reply()
                        .map(|reply| String::from_utf8_lossy(&reply.name).into_owned())
                        .map_err(crate::xfwm4::ewmh::atom_name_failure),
                ),
            })
            .collect()
    }
}
