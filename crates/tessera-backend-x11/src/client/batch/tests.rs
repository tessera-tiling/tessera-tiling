// SPDX-License-Identifier: GPL-3.0-or-later
//! The batch tests, one module per subject, over shared fakes.

mod cached_reader;
mod collect;
mod frames;
mod inventory;
mod live;
mod read_cache;

use super::*;
use tessera_backend::FrameExtents;
use tessera_backend::WindowInfo;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use x11rb::protocol::xproto::{
    ConfigureNotifyEvent, Property as PropertyState, PropertyNotifyEvent,
};

use std::collections::HashSet;

/// The root window every fake client is measured against.
const ROOT: Window = 1;
/// The atom of the `NORMAL` window type.
const NORMAL: Atom = 500;
/// The atom of the `DIALOG` window type.
const DIALOG: Atom = 501;

/// The atoms of a session, with the values the decoders read.
fn atoms() -> Atoms {
    Atoms {
        net_supported: 1,
        net_supporting_wm_check: 2,
        net_wm_name: 3,
        net_client_list: 4,
        net_client_list_stacking: 5,
        net_active_window: 6,
        net_current_desktop: 7,
        net_number_of_desktops: 8,
        net_desktop_names: 9,
        net_wm_desktop: 10,
        net_wm_state: 11,
        net_frame_extents: 12,
        gtk_frame_extents: 33,
        net_wm_state_fullscreen: 13,
        net_wm_state_modal: 14,
        net_wm_state_sticky: 15,
        net_wm_state_hidden: 16,
        net_wm_state_above: 37,
        wm_state: 17,
        utf8_string: 18,
        net_wm_strut_partial: 19,
        net_wm_strut: 20,
        net_wm_window_type: 21,
        net_wm_window_type_dock: 22,
        wm_normal_hints: 23,
        wm_transient_for: 24,
        wm_hints: 25,
        wm_class: 26,
        net_wm_pid: 90,
        net_moveresize_window: 27,
        net_wm_state_maximized_horz: 28,
        net_wm_state_maximized_vert: 29,
        wm_protocols: 30,
        wm_delete_window: 31,
        wm_take_focus: 33,
        wm_change_state: 32,
        motif_wm_hints: 34,
        tessera_saved_motif_wm_hints: 35,
        edid: 36,
    }
}

fn cardinals(values: &[u32]) -> Property {
    Property {
        type_: 6,
        format: 32,
        bytes: values
            .iter()
            .flat_map(|value| value.to_ne_bytes())
            .collect(),
    }
}

fn text(value: &str) -> Property {
    Property {
        type_: 31,
        format: 8,
        bytes: value.as_bytes().to_vec(),
    }
}

/// A transport that answers from canned values and counts the round trips.
struct FakeTransport {
    atoms: Atoms,
    properties: HashMap<(Window, Atom), Property>,
    atom_names: HashMap<Atom, String>,
    sizes: HashMap<Window, (u16, u16)>,
    positions: HashMap<Window, (i16, i16)>,
    parents: HashMap<Window, Window>,
    gone: HashSet<Window>,
    bad_properties: HashSet<(Window, Atom)>,
    /// Properties whose read fails with a refusal other than `BadWindow`.
    broken_properties: HashSet<(Window, Atom)>,
    /// Windows whose geometry and position reads fail with a refusal other
    /// than `BadWindow`.
    broken_frames: HashSet<Window>,
    /// Windows whose geometry and position reads fail with `BadWindow` while
    /// their properties still answer.
    gone_frames: HashSet<Window>,
    /// Windows whose position read alone fails with a refusal other than
    /// `BadWindow` (the geometry read answers).
    broken_positions: HashSet<Window>,
    /// Refuses every request, as a connection that broke does.
    refuse: bool,
    /// Windows whose event mask the server refuses with `BadAccess`.
    refused_masks: HashSet<Window>,
    pending: Vec<Request>,
    requests: Vec<Request>,
    round_trips: usize,
}

impl FakeTransport {
    fn new(atoms: Atoms) -> Self {
        let mut atom_names = HashMap::new();
        atom_names.insert(NORMAL, "_NET_WM_WINDOW_TYPE_NORMAL".to_owned());
        atom_names.insert(DIALOG, "_NET_WM_WINDOW_TYPE_DIALOG".to_owned());
        Self {
            atoms,
            properties: HashMap::new(),
            atom_names,
            sizes: HashMap::new(),
            positions: HashMap::new(),
            parents: HashMap::new(),
            gone: HashSet::new(),
            bad_properties: HashSet::new(),
            broken_properties: HashSet::new(),
            broken_frames: HashSet::new(),
            gone_frames: HashSet::new(),
            broken_positions: HashSet::new(),
            refuse: false,
            refused_masks: HashSet::new(),
            pending: Vec::new(),
            requests: Vec::new(),
            round_trips: 0,
        }
    }

    /// Publishes a normal, tileable window on its own desktop.
    fn normal_window(&mut self, window: Window, desktop: u32, class: &str) {
        self.properties
            .insert((window, self.atoms.net_wm_desktop), cardinals(&[desktop]));
        self.properties.insert(
            (window, self.atoms.net_wm_window_type),
            cardinals(&[NORMAL]),
        );
        self.properties.insert(
            (window, self.atoms.wm_class),
            text(&format!("instance\0{class}\0")),
        );
        self.properties.insert(
            (window, self.atoms.net_frame_extents),
            cardinals(&[1, 2, 3, 4]),
        );
        self.properties
            .insert((window, self.atoms.net_wm_name), text("window"));
        self.sizes.insert(window, (800, 600));
        self.positions.insert(window, (10, 20));
        self.parents.insert(window, ROOT);
    }

    fn answer(&self, request: Request) -> Reply {
        match request {
            Request::Mask { window } => Reply::Mask(if self.refused_masks.contains(&window) {
                Err(BackendError::protocol(
                    tessera_backend::BackendOperation::WindowObserve,
                    "BadAccess",
                ))
            } else if self.gone.contains(&window) {
                Err(BackendError::WindowGone {
                    window: WindowId::new(u64::from(window)),
                })
            } else {
                Ok(())
            }),
            Request::Tree { window } => {
                if self.gone.contains(&window) {
                    return Reply::Tree(Err(BackendError::WindowGone {
                        window: WindowId::new(u64::from(window)),
                    }));
                }
                Reply::Tree(Ok((
                    *self.parents.get(&window).unwrap_or(&ROOT),
                    Vec::new(),
                )))
            }
            Request::Property { window, property } => {
                if self.broken_properties.contains(&(window, property)) {
                    return Reply::Property(Err(BackendError::protocol(
                        tessera_backend::BackendOperation::WindowInspect,
                        "BadAlloc",
                    )));
                }
                if self.gone.contains(&window) || self.bad_properties.contains(&(window, property))
                {
                    return Reply::Property(Err(BackendError::WindowGone {
                        window: WindowId::new(u64::from(window)),
                    }));
                }
                Reply::Property(Ok(self.properties.get(&(window, property)).cloned()))
            }
            Request::Geometry { window } => {
                if self.broken_frames.contains(&window) {
                    return Reply::Geometry(Err(BackendError::protocol(
                        tessera_backend::BackendOperation::WindowGeometryRead,
                        "BadAlloc",
                    )));
                }
                if self.gone.contains(&window) || self.gone_frames.contains(&window) {
                    return Reply::Geometry(Err(BackendError::WindowGone {
                        window: WindowId::new(u64::from(window)),
                    }));
                }
                Reply::Geometry(Ok(*self.sizes.get(&window).unwrap_or(&(0, 0))))
            }
            Request::Translate { window, .. } => {
                if self.broken_frames.contains(&window) || self.broken_positions.contains(&window) {
                    return Reply::Translate(Err(BackendError::protocol(
                        tessera_backend::BackendOperation::WindowGeometryRead,
                        "BadAlloc",
                    )));
                }
                if self.gone.contains(&window) || self.gone_frames.contains(&window) {
                    return Reply::Translate(Err(BackendError::WindowGone {
                        window: WindowId::new(u64::from(window)),
                    }));
                }
                Reply::Translate(Ok(*self.positions.get(&window).unwrap_or(&(0, 0))))
            }
            Request::AtomName { atom } => {
                Reply::AtomName(Ok(self.atom_names.get(&atom).cloned().unwrap_or_default()))
            }
        }
    }
}

impl Transport for FakeTransport {
    fn send(&mut self, request: Request) -> Result<(), BackendError> {
        if self.refuse {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowObserve,
                "the connection broke",
            ));
        }
        self.requests.push(request);
        self.pending.push(request);
        Ok(())
    }

    fn resolve(&mut self) -> Vec<Reply> {
        let pending = std::mem::take(&mut self.pending);
        if pending.is_empty() {
            // Nothing was asked, so nothing travels to the server.
            return Vec::new();
        }
        self.round_trips += 1;
        pending
            .into_iter()
            .map(|request| self.answer(request))
            .collect()
    }
}

fn plan(clients: Vec<Window>, atoms: &Atoms) -> Plan<'_> {
    Plan {
        root: ROOT,
        atoms,
        clients,
    }
}

/// The event the server sends when a property of `window` changes.
fn property_event(window: Window, atom: Atom) -> Event {
    Event::PropertyNotify(PropertyNotifyEvent {
        response_type: 28,
        sequence: 0,
        window,
        atom,
        time: 0,
        state: PropertyState::NEW_VALUE,
    })
}

/// The event the server sends when `window` is moved or resized.
fn configure_event(window: Window) -> Event {
    Event::ConfigureNotify(ConfigureNotifyEvent {
        response_type: 22,
        sequence: 0,
        event: window,
        window,
        above_sibling: 0,
        x: 0,
        y: 0,
        width: 1,
        height: 1,
        border_width: 0,
        override_redirect: false,
    })
}

/// One tick through the cache, from `now`.
fn cached_tick(
    transport: &mut FakeTransport,
    cache: &mut ReadCache,
    names: &mut HashMap<Atom, String>,
    clients: &[Window],
    now: Instant,
) -> Collected {
    let atoms = transport.atoms.clone();
    collect_cached(
        transport,
        &plan(clients.to_vec(), &atoms),
        names,
        cache,
        now,
    )
    .expect("cached tick")
}

fn world(count: usize) -> (FakeTransport, Vec<Window>, Atoms) {
    let atoms = atoms();
    let mut transport = FakeTransport::new(atoms.clone());
    let clients: Vec<Window> = (0..count as u32).map(|index| 100 + index).collect();
    for (index, client) in clients.iter().enumerate() {
        transport.normal_window(*client, index as u32 % 4, "Firefox");
    }
    (transport, clients, atoms)
}
