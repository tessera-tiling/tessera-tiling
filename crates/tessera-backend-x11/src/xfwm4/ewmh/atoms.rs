// SPDX-License-Identifier: GPL-3.0-or-later
//! EWMH/ICCCM property names and the atoms interned for them.

use super::*;
use crate::error::protocol_error;

pub const NET_SUPPORTED: &str = "_NET_SUPPORTED";

pub const NET_SUPPORTING_WM_CHECK: &str = "_NET_SUPPORTING_WM_CHECK";

pub const NET_WM_NAME: &str = "_NET_WM_NAME";

pub const NET_CLIENT_LIST: &str = "_NET_CLIENT_LIST";

pub const NET_CLIENT_LIST_STACKING: &str = "_NET_CLIENT_LIST_STACKING";

pub const NET_ACTIVE_WINDOW: &str = "_NET_ACTIVE_WINDOW";

pub const NET_CURRENT_DESKTOP: &str = "_NET_CURRENT_DESKTOP";

pub const NET_NUMBER_OF_DESKTOPS: &str = "_NET_NUMBER_OF_DESKTOPS";

pub const NET_DESKTOP_NAMES: &str = "_NET_DESKTOP_NAMES";

pub const NET_WM_DESKTOP: &str = "_NET_WM_DESKTOP";

pub const NET_WM_STATE: &str = "_NET_WM_STATE";

pub const NET_FRAME_EXTENTS: &str = "_NET_FRAME_EXTENTS";

pub const GTK_FRAME_EXTENTS: &str = "_GTK_FRAME_EXTENTS";

pub const NET_WM_STATE_FULLSCREEN: &str = "_NET_WM_STATE_FULLSCREEN";

pub const NET_WM_STATE_MAXIMIZED_HORZ: &str = "_NET_WM_STATE_MAXIMIZED_HORZ";

pub const NET_WM_STATE_MAXIMIZED_VERT: &str = "_NET_WM_STATE_MAXIMIZED_VERT";

pub const NET_WM_STATE_MODAL: &str = "_NET_WM_STATE_MODAL";

pub const NET_WM_STATE_STICKY: &str = "_NET_WM_STATE_STICKY";

pub const NET_WM_STATE_HIDDEN: &str = "_NET_WM_STATE_HIDDEN";

pub const NET_WM_STATE_ABOVE: &str = "_NET_WM_STATE_ABOVE";

pub const WM_STATE: &str = "WM_STATE";

/// ICCCM 4.1.4 client message that asks the window manager to change a window's state.
pub const WM_CHANGE_STATE: &str = "WM_CHANGE_STATE";

pub const NET_WM_STRUT_PARTIAL: &str = "_NET_WM_STRUT_PARTIAL";

pub const NET_WM_STRUT: &str = "_NET_WM_STRUT";

pub const NET_WM_WINDOW_TYPE: &str = "_NET_WM_WINDOW_TYPE";

pub const NET_WM_WINDOW_TYPE_DOCK: &str = "_NET_WM_WINDOW_TYPE_DOCK";

pub const WM_NORMAL_HINTS: &str = "WM_NORMAL_HINTS";

/// Motif decoration hints, applied by xfwm4-4.20.0 whenever a client changes
/// them (`src/events.c:1677-1682`).
pub const MOTIF_WM_HINTS: &str = "_MOTIF_WM_HINTS";

/// Tessera's copy of a window's original `_MOTIF_WM_HINTS`.
pub const TESSERA_SAVED_MOTIF_WM_HINTS: &str = "_TESSERA_SAVED_MOTIF_WM_HINTS";

/// Atom identities resolved to names, for pure `_NET_WM_STATE` decoding.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AtomTable {
    entries: Vec<(u32, String)>,
}

impl AtomTable {
    pub fn new(entries: impl IntoIterator<Item = (u32, String)>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
        }
    }

    pub fn name(&self, atom: u32) -> Option<&str> {
        self.entries
            .iter()
            .find(|(candidate, _)| *candidate == atom)
            .map(|(_, name)| name.as_str())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub const WM_TRANSIENT_FOR: &str = "WM_TRANSIENT_FOR";

pub const WM_HINTS: &str = "WM_HINTS";

pub const WM_CLASS: &str = "WM_CLASS";

pub const NET_WM_PID: &str = "_NET_WM_PID";

pub const NET_MOVERESIZE_WINDOW: &str = "_NET_MOVERESIZE_WINDOW";

pub const WM_PROTOCOLS: &str = "WM_PROTOCOLS";

pub const WM_DELETE_WINDOW: &str = "WM_DELETE_WINDOW";

pub const WM_TAKE_FOCUS: &str = "WM_TAKE_FOCUS";

pub const EDID: &str = "EDID";

/// Declares each atom once: the struct field, its name and the interning order cannot drift apart.
macro_rules! atoms {
    ($($(#[$meta:meta])* $field:ident => $name:expr,)*) => {
        /// Atom handles interned once per session.
        #[derive(Clone, Debug, Default, Eq, PartialEq)]
        pub struct Atoms {
            $($(#[$meta])* pub $field: Atom,)*
        }

        impl Atoms {
            /// Interns every property name this adapter reads.
            pub fn intern(connection: &RustConnection) -> Result<Self, BackendError> {
                const NAMES: &[&str] = &[$($name),*];
                // Two phases: send every request, then read the replies, so the whole
                // table costs one round trip instead of one per atom.
                let cookies = NAMES
                    .iter()
                    .map(|name| {
                        connection
                            .intern_atom(false, name.as_bytes())
                            .map_err(protocol_error(
                                tessera_backend::BackendOperation::WindowInspect,
                            ))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let mut replies = cookies.into_iter();
                let mut intern = || -> Result<Atom, BackendError> {
                    replies
                        .next()
                        .expect("one cookie per name")
                        .reply()
                        .map(|reply| reply.atom)
                        .map_err(protocol_error(
                            tessera_backend::BackendOperation::WindowInspect,
                        ))
                };
                Ok(Self {
                    $($field: intern()?,)*
                })
            }
        }
    };
}

atoms! {
    net_supported => NET_SUPPORTED,
    net_supporting_wm_check => NET_SUPPORTING_WM_CHECK,
    net_wm_name => NET_WM_NAME,
    net_client_list => NET_CLIENT_LIST,
    net_client_list_stacking => NET_CLIENT_LIST_STACKING,
    net_active_window => NET_ACTIVE_WINDOW,
    net_current_desktop => NET_CURRENT_DESKTOP,
    net_number_of_desktops => NET_NUMBER_OF_DESKTOPS,
    net_desktop_names => NET_DESKTOP_NAMES,
    net_wm_desktop => NET_WM_DESKTOP,
    net_wm_state => NET_WM_STATE,
    net_frame_extents => NET_FRAME_EXTENTS,
    gtk_frame_extents => GTK_FRAME_EXTENTS,
    net_wm_state_fullscreen => NET_WM_STATE_FULLSCREEN,
    net_wm_state_modal => NET_WM_STATE_MODAL,
    net_wm_state_sticky => NET_WM_STATE_STICKY,
    net_wm_state_hidden => NET_WM_STATE_HIDDEN,
    net_wm_state_above => NET_WM_STATE_ABOVE,
    wm_state => WM_STATE,
    utf8_string => UTF8_STRING,
    net_wm_strut_partial => NET_WM_STRUT_PARTIAL,
    net_wm_strut => NET_WM_STRUT,
    net_wm_window_type => NET_WM_WINDOW_TYPE,
    net_wm_window_type_dock => NET_WM_WINDOW_TYPE_DOCK,
    wm_normal_hints => WM_NORMAL_HINTS,
    wm_transient_for => WM_TRANSIENT_FOR,
    wm_hints => WM_HINTS,
    wm_class => WM_CLASS,
    /// `_NET_WM_PID`, the process the client says owns the window.
    net_wm_pid => NET_WM_PID,
    net_moveresize_window => NET_MOVERESIZE_WINDOW,
    net_wm_state_maximized_horz => NET_WM_STATE_MAXIMIZED_HORZ,
    net_wm_state_maximized_vert => NET_WM_STATE_MAXIMIZED_VERT,
    wm_protocols => WM_PROTOCOLS,
    wm_delete_window => WM_DELETE_WINDOW,
    wm_take_focus => WM_TAKE_FOCUS,
    wm_change_state => WM_CHANGE_STATE,
    motif_wm_hints => MOTIF_WM_HINTS,
    tessera_saved_motif_wm_hints => TESSERA_SAVED_MOTIF_WM_HINTS,
    /// RandR's `EDID` output property: the only one the monitor identity reads.
    edid => EDID,
}

impl Atoms {
    /// Atom table for the `_NET_WM_STATE` decoder.
    pub fn table(&self) -> AtomTable {
        AtomTable::new([
            (
                self.net_wm_state_fullscreen,
                NET_WM_STATE_FULLSCREEN.to_owned(),
            ),
            (self.net_wm_state_modal, NET_WM_STATE_MODAL.to_owned()),
            (self.net_wm_state_sticky, NET_WM_STATE_STICKY.to_owned()),
            (self.net_wm_state_hidden, NET_WM_STATE_HIDDEN.to_owned()),
            (
                self.net_wm_state_maximized_horz,
                NET_WM_STATE_MAXIMIZED_HORZ.to_owned(),
            ),
            (
                self.net_wm_state_maximized_vert,
                NET_WM_STATE_MAXIMIZED_VERT.to_owned(),
            ),
        ])
    }
}

pub const UTF8_STRING: &str = "UTF8_STRING";
