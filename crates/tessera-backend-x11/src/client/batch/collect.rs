// SPDX-License-Identifier: GPL-3.0-or-later
//! The plan of a tick and the collection of its replies.

use super::*;

/// The properties every window publishes, in the order the sequential
/// readers asked for them.
///
/// The order is the contract: a reply is attributed to the request that was
/// sent for it, so the plan and the collection must walk the same list.
pub(crate) fn property_plan(atoms: &Atoms) -> Vec<Atom> {
    vec![
        atoms.net_wm_state,
        atoms.wm_state,
        atoms.wm_normal_hints,
        atoms.net_wm_desktop,
        atoms.net_wm_window_type,
        atoms.net_wm_name,
        AtomEnum::WM_NAME.into(),
        atoms.wm_class,
        atoms.wm_transient_for,
        atoms.net_wm_pid,
        atoms.wm_hints,
        atoms.net_frame_extents,
        atoms.gtk_frame_extents,
    ]
}

/// The requests one tick sends.
pub struct Plan<'a> {
    /// The root window, the reference point of every client position.
    pub root: Window,
    /// The interned property names.
    pub atoms: &'a Atoms,
    /// The clients of the tick, in the order of the client list.
    pub clients: Vec<Window>,
}

/// The replies of one tick.
#[derive(Default)]
pub struct Collected {
    /// The parent of every client whose tree query the server answered.
    pub parents: HashMap<Window, Window>,
    /// The per-window replies.
    pub windows: Prefetch,
    /// The metadata of every client the tick could read.
    ///
    /// The snapshot already reads the properties the metadata is made of, so
    /// the session answers the metadata from here instead of asking the
    /// server again for every window of every tick.
    pub metadata: HashMap<WindowId, WindowMetadata>,
    /// The event masks the server refused, so the events of those clients
    /// are not delivered. A refused client is asked again on the next tick.
    pub mask_failures: Vec<BackendError>,
}

/// The replies of one tick, addressed by the window they belong to.
#[derive(Default)]
pub struct Prefetch {
    root: Window,
    pub(crate) windows: HashMap<Window, WindowReplies>,
    atom_names: HashMap<Atom, Result<String, BackendError>>,
}

/// The replies of one window.
#[derive(Clone, Debug, Default)]
pub(crate) struct WindowReplies {
    pub(crate) properties: HashMap<Atom, Result<Option<Property>, BackendError>>,
    pub(crate) geometry: Option<Result<(u16, u16), BackendError>>,
    pub(crate) translate: Option<Result<(i16, i16), BackendError>>,
}

impl Prefetch {
    /// The root window the tick measured the clients against.
    pub fn root(&self) -> Window {
        self.root
    }

    /// How many windows the tick collected replies for.
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Whether the tick collected no window at all.
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// The collected reply of one property, `None` when it was not collected.
    pub fn property_of(
        &self,
        window: Window,
        property: Atom,
    ) -> Option<&Result<Option<Property>, BackendError>> {
        self.windows
            .get(&window)
            .and_then(|replies| replies.properties.get(&property))
    }
}

impl ewmh::PropertySource for Prefetch {
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError> {
        match self.property_of(window, property) {
            Some(Ok(value)) => Ok(value.clone()),
            Some(Err(error)) => Err(error.clone()),
            None => Err(not_collected("property")),
        }
    }

    fn atom_name(&self, atom: Atom) -> Result<String, BackendError> {
        match self.atom_names.get(&atom) {
            Some(Ok(name)) => Ok(name.clone()),
            Some(Err(error)) => Err(error.clone()),
            None => Err(not_collected("atom name")),
        }
    }
}

impl ewmh::FrameSource for Prefetch {
    fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError> {
        match self
            .windows
            .get(&window)
            .and_then(|replies| replies.geometry.as_ref())
        {
            Some(read) => ewmh::forget_gone(read.clone()),
            None => Ok(None),
        }
    }

    fn translate(&self, window: Window, _root: Window) -> Result<Option<(i16, i16)>, BackendError> {
        match self
            .windows
            .get(&window)
            .and_then(|replies| replies.translate.as_ref())
        {
            Some(read) => ewmh::forget_gone(read.clone()),
            None => Ok(None),
        }
    }
}

fn not_collected(what: &str) -> BackendError {
    BackendError::fault(
        tessera_backend::BackendOperation::WindowInspect,
        tessera_backend::FaultKind::Unavailable,
        format!("the {what} was not collected in this tick"),
    )
}

/// What a tick still has to ask the server for one client.
#[derive(Default)]
struct Wanted {
    mask: bool,
    properties: Vec<Atom>,
    geometry: bool,
    translate: bool,
}

/// Sends every request of the tick and reads the replies in as few bursts as
/// the server allows.
///
/// This is the full read: nothing is remembered between calls. The session
/// reads through [`collect_cached`]; this one is the reference the cached
/// read must always equal, and the first tick of a cache.
pub fn collect<T: Transport>(
    transport: &mut T,
    plan: &Plan<'_>,
    atom_names: &mut HashMap<Atom, String>,
) -> Result<Collected, BackendError> {
    collect_cached(
        transport,
        plan,
        atom_names,
        &mut ReadCache::with_refresh(Duration::ZERO),
        Instant::now(),
    )
}

/// [`collect()`] that asks the server only for what the cache does not hold.
///
/// The atom names are cached for the whole session: a window type names the
/// same atoms every tick, so only the names that are new are asked for. A
/// steady tick, where no event invalidated anything, therefore sends no
/// request at all. A failed tick leaves nothing in the cache.
pub fn collect_cached<T: Transport>(
    transport: &mut T,
    plan: &Plan<'_>,
    atom_names: &mut HashMap<Atom, String>,
    cache: &mut ReadCache,
    now: Instant,
) -> Result<Collected, BackendError> {
    cache.begin_tick(now, &plan.clients);
    let collected = collect_with(transport, plan, atom_names, cache);
    if collected.is_err() {
        cache.invalidate_all();
    }
    collected
}

fn collect_with<T: Transport>(
    transport: &mut T,
    plan: &Plan<'_>,
    atom_names: &mut HashMap<Atom, String>,
    cache: &mut ReadCache,
) -> Result<Collected, BackendError> {
    let mut collected = Collected::default();
    collected.windows.root = plan.root;

    // The frame of every client: the parent of the client window.
    let unframed: Vec<Window> = plan
        .clients
        .iter()
        .copied()
        .filter(|client| cache.needs_parent(*client))
        .collect();
    for &client in &unframed {
        transport.send(Request::Tree { window: client })?;
    }
    for (client, reply) in unframed.iter().zip(transport.resolve()) {
        if let Reply::Tree(Ok((parent, _))) = reply {
            cache.set_parent(*client, parent);
        }
    }

    // The properties, the size and the position of every client that the
    // cache does not hold.
    let properties = property_plan(plan.atoms);
    let wanted: Vec<Wanted> = plan
        .clients
        .iter()
        .map(|client| {
            let replies = cache.replies(*client);
            Wanted {
                mask: !cache.is_masked(*client),
                properties: properties
                    .iter()
                    .copied()
                    .filter(|property| {
                        !replies.is_some_and(|replies| replies.properties.contains_key(property))
                    })
                    .collect(),
                geometry: replies.is_none_or(|replies| replies.geometry.is_none()),
                translate: replies.is_none_or(|replies| replies.translate.is_none()),
            }
        })
        .collect();
    for (&client, wanted) in plan.clients.iter().zip(&wanted) {
        if wanted.mask {
            transport.send(Request::Mask { window: client })?;
        }
        for &property in &wanted.properties {
            transport.send(Request::Property {
                window: client,
                property,
            })?;
        }
        if wanted.geometry {
            transport.send(Request::Geometry { window: client })?;
        }
        if wanted.translate {
            transport.send(Request::Translate {
                window: client,
                root: plan.root,
            })?;
        }
    }
    let mut replies = transport.resolve().into_iter();
    // What this tick read, kept apart from the cache: a failed read is part
    // of this tick's answer but never of the cache.
    let mut fresh: HashMap<Window, WindowReplies> = HashMap::new();
    for (&client, wanted) in plan.clients.iter().zip(&wanted) {
        let mut window = WindowReplies::default();
        if wanted.mask {
            // The client is marked as subscribed only when the server
            // accepted the mask; a refusal is reported and the next tick asks
            // again. A window that vanished meanwhile is not a failure.
            match replies.next() {
                Some(Reply::Mask(Ok(()))) => cache.set_masked(client),
                Some(Reply::Mask(Err(BackendError::WindowGone { .. }))) => {}
                Some(Reply::Mask(Err(error))) => collected.mask_failures.push(error),
                _ => {}
            }
        }
        for &property in &wanted.properties {
            if let Some(Reply::Property(result)) = replies.next() {
                window.properties.insert(property, result);
            }
        }
        if wanted.geometry
            && let Some(Reply::Geometry(result)) = replies.next()
        {
            window.geometry = Some(result);
        }
        if wanted.translate
            && let Some(Reply::Translate(result)) = replies.next()
        {
            window.translate = Some(result);
        }
        fresh.insert(client, window);
    }
    // Merge what the cache held with what this tick read, and keep the
    // replies that succeeded.
    for &client in &plan.clients {
        let (window, parent) = cache.merge(client, fresh.remove(&client).unwrap_or_default());
        if let Some(parent) = parent {
            collected.parents.insert(client, parent);
        }
        collected.windows.windows.insert(client, window);
    }

    // The window types name their atoms, and the names are the same for the
    // whole session, so only the names that are new are asked for.
    let mut missing = Vec::new();
    for &client in &plan.clients {
        let Some(Ok(Some(property))) = collected
            .windows
            .property_of(client, plan.atoms.net_wm_window_type)
        else {
            continue;
        };
        for atom in ewmh::window_type_atoms(property).unwrap_or_default() {
            if !atom_names.contains_key(&atom) && !missing.contains(&atom) {
                missing.push(atom);
            }
        }
    }
    for &atom in &missing {
        transport.send(Request::AtomName { atom })?;
    }
    for (atom, reply) in missing.iter().zip(transport.resolve()) {
        if let Reply::AtomName(result) = reply {
            if let Ok(name) = &result {
                atom_names.insert(*atom, name.clone());
            }
            collected.windows.atom_names.insert(*atom, result);
        }
    }
    for (atom, name) in atom_names {
        collected
            .windows
            .atom_names
            .entry(*atom)
            .or_insert_with(|| Ok(name.clone()));
    }

    // The metadata of every client, from the properties the tick already
    // read. A client whose metadata is malformed keeps no entry, exactly
    // like a metadata read that failed.
    for &client in &plan.clients {
        if let Ok(metadata) = ewmh::read_window_metadata(&collected.windows, client, plan.atoms) {
            collected
                .metadata
                .insert(WindowId::new(u64::from(client)), metadata);
        }
    }
    Ok(collected)
}
