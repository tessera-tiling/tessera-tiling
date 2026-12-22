// SPDX-License-Identifier: GPL-3.0-or-later
//! The managed-client inventory and the root reads of a tick.

use super::*;
use crate::client::batch::Prefetch;
use tessera_backend::events::drag::modal_blocks_hover;
use tessera_core::rules::UnmanagedReason;

/// The root geometry and root properties one tick read, so the snapshot and
/// every work area of the tick share one read of each. Pattern: none; a
/// tick-scoped cache.
///
/// The tick starts empty, and an event that changes a value forgets it: a
/// root `PropertyNotify` forgets that property, and an output change
/// (`changes_outputs`) forgets the geometry.
#[derive(Default)]
pub(crate) struct RootReads {
    pub(crate) geometry: Option<Rect>,
    pub(crate) properties: HashMap<x11rb::protocol::xproto::Atom, Option<ewmh::Property>>,
}

/// The root properties through the tick's [`RootReads`]; every other window
/// is read from the connection.
pub(crate) struct RootSource<'a>(pub(crate) &'a Xfwm4Session);

/// Selects the client list for window inventory, prioritizing the bottom-to-top
/// stacking order from `_NET_CLIENT_LIST_STACKING` when present and non-empty,
/// and falling back to `_NET_CLIENT_LIST` if absent or empty.
pub fn select_client_list<F>(
    stacking: Option<Vec<WindowId>>,
    fallback: F,
) -> Result<Vec<WindowId>, BackendError>
where
    F: FnOnce() -> Result<Vec<WindowId>, BackendError>,
{
    match stacking {
        Some(clients) if !clients.is_empty() => Ok(clients),
        _ => fallback(),
    }
}

impl Xfwm4Session {
    /// The observed clients of the tick, bottom to top when the stacking list
    /// is published ([`select_client_list`]).
    pub(crate) fn client_list(&self) -> Result<Vec<WindowId>, BackendError> {
        let source = RootSource(self);
        select_client_list(
            ewmh::read_client_list_stacking(&source, self.root, &self.atoms)?,
            || ewmh::read_client_list(&source, self.root, &self.atoms),
        )
    }

    pub(crate) fn resolve_client_id(&self, raw: Window) -> WindowId {
        if let Some(id) = self.inner.borrow().frame_to_client.get(&raw).copied() {
            return id;
        }
        if let Ok(cookie) = self.connection.query_tree(raw)
            && let Ok(reply) = cookie.reply()
            && let Ok(clients) = ewmh::read_client_list(&self.connection, self.root, &self.atoms)
        {
            for child in reply.children {
                let child_id = WindowId::new(u64::from(child));
                if clients.contains(&child_id) {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.frame_to_client.insert(raw, child_id);
                        inner.frame_to_client.insert(child, child_id);
                    }
                    return child_id;
                }
            }
        }
        WindowId::new(u64::from(raw))
    }

    /// The id of the window a `MapNotify` or `ConfigureNotify` is about.
    ///
    /// An override-redirect window (menu, tooltip, drag icon) is never framed,
    /// so it is its own id: resolving it would cost a `QueryTree` and a
    /// `GetProperty` per event, at pointer speed for a drag icon. xfwm4's
    /// frames are not override-redirect (`src/client.c:1914`), and the other
    /// notifications carry no such flag.
    pub(crate) fn resolve_notified_id(&self, raw: Window, override_redirect: bool) -> WindowId {
        if override_redirect {
            WindowId::new(u64::from(raw))
        } else {
            self.resolve_client_id(raw)
        }
    }

    fn window_infos(
        &self,
        active: WorkspaceId,
        outputs: &[OutputInfo],
    ) -> Result<Vec<WindowInfo>, BackendError> {
        let clients = self.client_list()?;
        let mut frame_map = HashMap::new();
        let mut raw_clients = Vec::new();
        for id in &clients {
            let Ok(window) = u32::try_from(id.raw()) else {
                continue;
            };
            frame_map.insert(window, *id);
            raw_clients.push((window, *id));
        }
        // Every request of the tick is sent before the first reply is read, so
        // the server answers the whole inventory in one burst instead of one
        // round trip per window and per property.
        let plan = batch::Plan {
            root: self.root,
            atoms: &self.atoms,
            clients: raw_clients.iter().map(|(window, _)| *window).collect(),
        };
        // The cache leaves the session state for the read, like the output
        // cache: no session borrow is held while the server answers.
        let mut collected = {
            let mut atom_names = self.atom_names.borrow_mut();
            let mut cache = std::mem::take(&mut self.inner.borrow_mut().read_cache);
            let collected = batch::collect_cached(
                &mut batch::X11Transport::new(&self.connection),
                &plan,
                &mut atom_names,
                &mut cache,
                Instant::now(),
            );
            self.inner.borrow_mut().read_cache = cache;
            collected?
        };
        // A refused event mask is reported with the tick's failures, not
        // dropped: the client stays unsubscribed and is asked again.
        if !collected.mask_failures.is_empty() {
            let failures = std::mem::take(&mut collected.mask_failures);
            self.inner.borrow_mut().observation_failures.extend(
                failures
                    .into_iter()
                    .map(|error| failed_at(ObservationStage::WindowMetadata)(error)),
            );
        }
        for (window, id) in &raw_clients {
            let Some(parent) = collected.parents.get(window) else {
                continue;
            };
            if *parent != self.root && *parent != 0 {
                frame_map.insert(*parent, *id);
            }
        }
        self.inner.borrow_mut().frame_to_client = frame_map;

        let mut result = Vec::new();
        let mut modal_holds_input = false;
        for (_, id) in raw_clients {
            match read_client(
                &collected.windows,
                &collected.metadata,
                id,
                active,
                outputs,
                &self.atoms,
            )? {
                ClientRead::Listed(info) => result.push(info),
                ClientRead::HoldsInput(info) => {
                    modal_holds_input = true;
                    result.push(info);
                }
                ClientRead::Skipped => {}
            }
        }
        // The metadata of every client the tick read is kept: asking the
        // server again for every window of every tick is what made the
        // observation cost one round trip per window and per property.
        {
            let mut inner = self.inner.borrow_mut();
            inner.metadata = collected.metadata;
            inner.modal_holds_input = modal_holds_input;
        }
        Ok(result)
    }
}

pub use tessera_backend::inventory_events;

impl Xfwm4Session {
    /// The inventory, with the root read through the tick's [`RootReads`].
    pub(crate) fn read_snapshot(&self) -> Result<Snapshot, BackendError> {
        let screen = self.root_rect()?;
        let (workspace, workspaces, workspace_names) = self.workspace_data(&RootSource(self))?;
        let outputs = if self.outputs_enabled {
            self.output_snapshot(screen)?
        } else {
            Vec::new()
        };
        let windows = self.window_infos(workspace, &outputs)?;
        let active_window = ewmh::read_active_window(&RootSource(self), self.root, &self.atoms)?;
        // The inventory is whole again: the app waits for this after an invalidation.
        self.inner.borrow().pipeline.snapshot_read();
        Ok(Snapshot {
            screen,
            active_window,
            windows,
            workspace,
            workspaces,
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names,
            workspace_keys: Vec::new(),
            outputs,
        })
    }
}

impl Xfwm4Session {
    pub(crate) fn refresh_window_events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let snapshot = self.read_snapshot()?;
        // One borrow of the session state for the whole reconciliation: the
        // observed inventory, the drag frames and the controller move
        // together, so a partial update cannot be observed.
        let mut inner = self.inner.borrow_mut();
        let mut events = inventory_events(&inner.observed, &snapshot.windows);
        if inner.drag.held_window().is_some() {
            // No retile while the user holds the mouse: it fights the drag.
            events.retain(|e| !matches!(e, BackendEvent::WindowFrameChanged { .. }));
        }
        // A size change seen only through the inventory is a `WindowFrameChanged`
        // (emitted above), never a pointer resize: the client may have resized
        // itself after a request settled — honouring its minimum size or its
        // resize increments — and treating that as the user's drag rewrote the
        // main-pane ratio, retiled every window and fed the next self-resize
        // back in a loop. Pointer drags come from the frame changes no request
        // explains under a held button (`handle_configure_notify`) alone.
        if inner.drag.held_window().is_none() {
            for info in &snapshot.windows {
                inner.frames.insert(info.window, info.frame);
            }
        }
        let now = self.clock.now();
        for info in &snapshot.windows {
            if let Some(before) = inner.observed.get(&info.window)
                && before.state.fullscreen.is_known_true()
                && info.state.fullscreen.is_known_false()
            {
                inner.controller.on_left_fullscreen(info.window, now);
            }
        }
        let removed = inner
            .observed
            .keys()
            .filter(|id| snapshot.window(**id).is_none())
            .copied()
            .collect::<Vec<_>>();
        for id in removed {
            inner.controller.clear_window(id);
            inner.frames.remove(&id);
        }
        inner.tick_snapshot = Some(snapshot.clone());
        inner.observed = snapshot
            .windows
            .into_iter()
            .map(|info| (info.window, info))
            .collect();
        Ok(events)
    }
}

impl RootReads {
    pub(crate) fn observe(
        &mut self,
        event: &x11rb::protocol::Event,
        root: Window,
        edid: x11rb::protocol::xproto::Atom,
    ) {
        if changes_outputs(event, root, edid) {
            self.geometry = None;
        }
        if let x11rb::protocol::Event::PropertyNotify(property) = event
            && property.window == root
        {
            self.properties.remove(&property.atom);
        }
    }
}

impl ewmh::PropertySource for RootSource<'_> {
    fn property(
        &self,
        window: Window,
        property: x11rb::protocol::xproto::Atom,
    ) -> Result<Option<ewmh::Property>, BackendError> {
        let session = self.0;
        if window != session.root {
            return ewmh::read_property(&session.connection, window, property);
        }
        if let Some(value) = session.inner.borrow().root_reads.properties.get(&property) {
            return Ok(value.clone());
        }
        if let Some(observer) = &session.observer {
            observer.on_root_read();
        }
        let value = ewmh::read_property(&session.connection, window, property)?;
        session
            .inner
            .borrow_mut()
            .root_reads
            .properties
            .insert(property, value.clone());
        Ok(value)
    }

    fn atom_name(&self, atom: x11rb::protocol::xproto::Atom) -> Result<String, BackendError> {
        ewmh::PropertySource::atom_name(&self.0.connection, atom)
    }

    fn window_type_name(
        &self,
        atom: x11rb::protocol::xproto::Atom,
    ) -> Result<String, BackendError> {
        ewmh::PropertySource::window_type_name(&self.0.connection, atom)
    }
}

/// What one client's replies make of it.
pub(crate) enum ClientRead {
    /// A managed window: an inventory entry.
    Listed(WindowInfo),
    /// A modal window that holds its application's input: listed like any observed
    /// window, and the pointer-focus guard must know it is there.
    HoldsInput(WindowInfo),
    /// A window with no readable entry (vanished or malformed), left out.
    Skipped,
}

/// Builds the inventory entry of one client from the collected replies.
///
/// The inventory lists every observed client window, managed or not (a modal or
/// transient window, a type that is never tiled, a fixed-size client, the window
/// manager panel); the core verdict decides tiling, not listing. A client that
/// vanished is dropped. A malformed property is written by the client itself,
/// so it costs that window alone its place in the inventory, never the
/// inventory of the others. Any other refusal is the server's, not the
/// client's: it fails the read instead of making the window disappear and come
/// back.
pub fn window_info(
    replies: &Prefetch,
    metadata: &HashMap<WindowId, WindowMetadata>,
    id: WindowId,
    active: WorkspaceId,
    outputs: &[OutputInfo],
    atoms: &Atoms,
) -> Result<Option<WindowInfo>, BackendError> {
    Ok(
        match read_client(replies, metadata, id, active, outputs, atoms)? {
            ClientRead::Listed(info) | ClientRead::HoldsInput(info) => Some(info),
            ClientRead::Skipped => None,
        },
    )
}

/// [`window_info`], keeping whether an unlisted modal window holds the input.
pub(crate) fn read_client(
    replies: &Prefetch,
    metadata: &HashMap<WindowId, WindowMetadata>,
    id: WindowId,
    active: WorkspaceId,
    outputs: &[OutputInfo],
    atoms: &Atoms,
) -> Result<ClientRead, BackendError> {
    match read_window_info(replies, metadata, id, active, outputs, atoms) {
        Err(BackendError::Malformed { property, detail }) => {
            tessera_backend::trace::log_event_detail(
                crate::adapter::XFWM4_SLUG,
                &format_args!(
                    "malformed property; window skipped window={} property={} detail={}",
                    id.raw(),
                    property,
                    detail
                ),
            );
            Ok(ClientRead::Skipped)
        }
        other => other,
    }
}

fn read_window_info(
    replies: &Prefetch,
    metadata: &HashMap<WindowId, WindowMetadata>,
    id: WindowId,
    active: WorkspaceId,
    outputs: &[OutputInfo],
    atoms: &Atoms,
) -> Result<ClientRead, BackendError> {
    let Ok(window) = u32::try_from(id.raw()) else {
        return Ok(ClientRead::Skipped);
    };
    let state = match ewmh::read_window_state(replies, window, atoms, Some(active.raw())) {
        Ok(state) => state,
        Err(BackendError::WindowGone { .. }) => return Ok(ClientRead::Skipped),
        Err(error) => return Err(error),
    };
    let types = match ewmh::read_window_types(replies, window, atoms) {
        Ok(types) => types,
        Err(BackendError::WindowGone { .. }) => return Ok(ClientRead::Skipped),
        Err(error) => return Err(error),
    };
    // The same verdict the inspection reports, kept only for the focus guard: every
    // observed window is listed, and a modal one still holds the input.
    let meta = metadata.get(&id);
    let holds_input = matches!(
        ewmh::unmanaged_reason_for(
            &types,
            &state,
            meta.is_some_and(|meta| meta.parent.is_transient()),
            meta.is_some_and(|meta| tessera_core::shell::is_panel_plugin_window(Some(&meta.class))),
        ),
        Some(UnmanagedReason::Modal)
    ) && modal_blocks_hover(state);
    let frame = match ewmh::client_frame(replies, replies, replies.root(), window, atoms) {
        Ok(Some(frame)) => frame,
        Ok(None) | Err(BackendError::WindowGone { .. }) => return Ok(ClientRead::Skipped),
        Err(error) => return Err(error),
    };
    let desktop = ewmh::read_window_desktop(replies, window, atoms)?;
    // `_NET_WM_DESKTOP` is always read, so whether the window is on every desktop is known even
    // when `_NET_WM_STATE` is absent: the state's sticky fact already folds in the marker.
    let membership = ewmh::window_membership(desktop, state.sticky.is_known_true(), active.raw());
    // The geometry below needs a number (zero when unknown), but the report
    // keeps `None` for an absent property: unknown is not undecorated.
    let (shape, extents) = ewmh::read_frame_shape_reporting(replies, window, atoms)?;
    let client = shape.client_of(frame).unwrap_or(frame);
    let output = tessera_backend::facets::assign_output(frame, outputs, None);
    let info = WindowInfo {
        window: id,
        frame,
        client,
        extents,
        state,
        membership,
        output,
    };
    if holds_input {
        Ok(ClientRead::HoldsInput(info))
    } else {
        Ok(ClientRead::Listed(info))
    }
}
