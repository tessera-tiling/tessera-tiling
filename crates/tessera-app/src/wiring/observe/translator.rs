// SPDX-License-Identifier: GPL-3.0-or-later
//! Translates backend snapshots and invalidation events into core
//! [`ObservedChange`] values and owns the `BackendOutputId -> OutputId` map.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tessera_backend::facets::OutputGeometry;
use tessera_backend::facets::normalize::{
    NormalizedOutputGeometry, OutputProvenance, normalize_output_geometry,
};
use tessera_backend::{
    BackendSession, EdidIdentity, ObservationStage, OutputId as BackendOutputId, OutputInfo,
    OutputStorageKey, Snapshot, WorkAreaSource,
};
use tessera_core::geometry::{CoordinateSpace, Insets, RationalScale, Rect};
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;
use tessera_core::model::TopologyKey;
use tessera_core::observed::{
    Observed, ObservedChange, ObservedSnapshot, ObservedWindow, Output, ParentRelation, Unobserved,
    Window, WindowIdentity, WindowMembership, Workspace,
};
use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};
use tessera_core::{OutputId, OutputKey, WorkspaceId as CoreWorkspaceId};
use tessera_i18n::Localizer;

use crate::wiring::Diagnostics;
use crate::wiring::observe::outputs::{
    OutputIdentitySpaceExhausted, distinct_labels, reconcile_output_ids,
};

/// What happened to a known output since it was last listed, when something did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::wiring) enum MonitorChange {
    /// The same monitor has another key, because an equal one came or went.
    Renamed,
    /// The same monitor has an EDID now, or has none now, or it was on another output meanwhile.
    Facts,
    /// Another monitor.
    Other,
}

/// The last monitor seen on an output, also while the output is away.
#[derive(Debug)]
struct KnownMonitor {
    key: String,
    handle: String,
    /// The last EDID, also while the system gives none.
    identity: Option<EdidIdentity>,
    has_edid: bool,
}

impl KnownMonitor {
    fn change(&self, now: &Self) -> Option<MonitorChange> {
        let other = match (&self.identity, &now.identity) {
            (Some(before), Some(now)) => before.key() != now.key(),
            _ => false,
        };
        if other || self.handle != now.handle {
            Some(MonitorChange::Other)
        } else if self.has_edid != now.has_edid {
            Some(MonitorChange::Facts)
        } else {
            (self.key != now.key).then_some(MonitorChange::Renamed)
        }
    }
}

#[derive(Debug)]
struct KnownWindowNames {
    pid: Option<u32>,
    class: String,
    instance: String,
    name: Option<Arc<str>>,
    executable: Option<Arc<str>>,
}

/// Translates backend state into protocol-neutral [`ObservedChange`] values.
///
/// Owns the runtime `BackendOutputId -> OutputId` identity bridge so nothing
/// outside observation indexes by backend output ids.
#[derive(Debug, Default)]
pub(in crate::wiring) struct ObservationTranslator {
    output_ids: BTreeMap<BackendOutputId, OutputId>,
    output_names: BTreeMap<OutputId, String>,
    output_connectors: BTreeMap<OutputId, String>,
    output_keys: BTreeMap<OutputId, OutputStorageKey>,
    workspace_names: Vec<String>,
    pub(in crate::wiring) identities: identities::Identities,
    pub(in crate::wiring) workspace_keys: BTreeMap<String, CoreWorkspaceId>,
    /// Whether the numbers of the workspaces come from the file, and are kept there by key.
    pub(in crate::wiring) numbers_from_file: bool,
    /// The outputs connected at the last translation, in order.
    topology: Vec<BackendOutputId>,
    /// Each output's last fresh geometry with the frame it was read in; cleared
    /// when the connected outputs change.
    last_known: BTreeMap<BackendOutputId, (Option<Rect>, NormalizedOutputGeometry)>,
    /// The output each window was last attributed to.
    window_outputs: BTreeMap<WindowId, OutputId>,
    /// Resolved application names and executable names for listed windows.
    window_names: BTreeMap<WindowId, KnownWindowNames>,
    monitors: BTreeMap<OutputId, KnownMonitor>,
    /// What the last translation found on the outputs that it lists.
    changes: BTreeMap<OutputId, MonitorChange>,
    /// The earlier and the present key of each output that kept its monitor.
    renamed: Vec<(String, String)>,
    /// The last set of outputs that was not empty, with its key.
    set: Option<(BTreeSet<OutputId>, TopologyKey)>,
    renamed_set: Option<TopologyKey>,
    /// The output where each key was last.
    seats: BTreeMap<String, OutputId>,
}

impl ObservationTranslator {
    pub(in crate::wiring) fn output_id(&self, backend: BackendOutputId) -> Option<OutputId> {
        self.output_ids.get(&backend).copied()
    }

    pub(in crate::wiring) fn output_names(&self) -> &BTreeMap<OutputId, String> {
        &self.output_names
    }

    #[cfg(test)]
    pub(in crate::wiring) fn output_ids_mut(&mut self) -> &mut BTreeMap<BackendOutputId, OutputId> {
        &mut self.output_ids
    }

    #[cfg(test)]
    pub(in crate::wiring) fn output_names_mut(&mut self) -> &mut BTreeMap<OutputId, String> {
        &mut self.output_names
    }

    pub(in crate::wiring) fn output_keys(&self) -> &BTreeMap<OutputId, OutputStorageKey> {
        &self.output_keys
    }

    /// The physical connector of each output the backend observed; only outputs whose
    /// platform exposes one have an entry.
    pub(in crate::wiring) fn output_connectors(&self) -> &BTreeMap<OutputId, String> {
        &self.output_connectors
    }

    /// Compares the monitors of `now` with the last ones on the same outputs.
    fn follow_monitors(&mut self, now: BTreeMap<OutputId, KnownMonitor>) {
        self.changes.clear();
        self.renamed.clear();
        let set: BTreeSet<OutputId> = now.keys().copied().collect();
        let key = TopologyKey::from_outputs(now.values().map(|it| OutputKey::new(&it.key)));
        let last = self.set.as_ref().map(|(outputs, _)| outputs.clone());
        let last = last.unwrap_or_default();
        for (output, mut monitor) in now {
            if let Some(before) = self.monitors.remove(&output) {
                let back = !last.contains(&output)
                    && self.seats.get(&monitor.key).is_some_and(|it| *it != output);
                let change = match before.change(&monitor) {
                    // The user could choose something for the monitor on the other output.
                    None | Some(MonitorChange::Renamed) if back => Some(MonitorChange::Facts),
                    change => change,
                };
                self.changes.extend(change.map(|change| (output, change)));
                if change != Some(MonitorChange::Other) {
                    monitor.identity = monitor.identity.or(before.identity);
                    if before.key != monitor.key {
                        self.renamed.push((before.key, monitor.key.clone()));
                    }
                }
            }
            self.seats.insert(monitor.key.clone(), output);
            self.monitors.insert(output, monitor);
        }
        self.renamed_set = None;
        if set.is_empty() {
            return;
        }
        let before = self.set.replace((set.clone(), key.clone()));
        if let Some((outputs, before)) = before
            && outputs == set
            && before != key
            && !self.changes.values().any(|it| *it == MonitorChange::Other)
        {
            self.renamed_set = Some(before);
        }
    }

    pub(in crate::wiring) fn workspace_names(&self) -> &[String] {
        &self.workspace_names
    }

    pub(in crate::wiring) fn translate_invalidation(&self, reason: &str) -> ObservedChange {
        ObservedChange::Invalidate(reason.to_owned())
    }

    /// Translates `snapshot`'s outputs into core [`Output`] values and updates
    /// the localized output labels and storage keys.
    ///
    /// Returns `(outputs, new_output_ids, new_output_names, new_output_keys, outputs_changed)`.
    pub(in crate::wiring) fn translate_outputs(
        &mut self,
        snapshot: &Snapshot,
        backend: &BackendSession,
        localizer: &Localizer,
        diagnostics: &mut Diagnostics,
    ) -> Result<(Vec<Output>, bool), OutputIdentitySpaceExhausted> {
        let (output_ids, connected) =
            reconcile_output_ids(&self.output_ids, &snapshot.outputs, snapshot.screen)?;
        let builtin_backend = backend.builtin_output();
        let geometry = backend.output_geometry();
        let topology: Vec<BackendOutputId> = connected.iter().map(|output| output.output).collect();
        if topology != self.topology {
            self.last_known.clear();
        }

        let mut output_names = BTreeMap::new();
        let mut output_connectors = BTreeMap::new();
        let mut output_keys = BTreeMap::new();
        let mut monitors = BTreeMap::new();
        let mut outputs = Vec::with_capacity(connected.len());

        let handles: Vec<_> = connected
            .iter()
            .map(|output| (*output, backend.output_handle(output)))
            .collect();
        let storage_keys = tessera_backend::output_storage_keys(&handles);

        for ((output, handle), storage_key) in handles.into_iter().zip(storage_keys) {
            let core_id = output_ids[&output.output];
            let localized_name = tessera_ui::preferences::monitor_display_name(
                localizer,
                output.output.raw(),
                &output.name,
            );
            output_names.insert(core_id, localized_name.clone());
            if let Some(connector) = &output.connector {
                output_connectors.insert(core_id, connector.clone());
            }

            let key = OutputKey::new(storage_key.key.clone());
            monitors.insert(
                core_id,
                KnownMonitor {
                    key: storage_key.key.clone(),
                    handle: handle.handle,
                    identity: output.identity.clone(),
                    has_edid: output.identity.is_some(),
                },
            );
            output_keys.insert(core_id, storage_key);

            let (normalized, failure) = match &geometry {
                Err(error) => {
                    self.last_known.remove(&output.output);
                    let failure = if backend
                        .capabilities()
                        .is_available(tessera_backend::BackendOperation::OutputGeometryRead)
                    {
                        Some(output_failure_text(localizer, output.output, error))
                    } else {
                        None
                    };
                    (None, failure)
                }
                Ok(facet) => match facet.normalized_geometry(output) {
                    Ok(normalized) => {
                        self.last_known
                            .insert(output.output, (output.frame, normalized.clone()));
                        (Some(normalized), None)
                    }
                    Err(error) => (
                        self.last_known_geometry(*facet, output),
                        Some(output_failure_text(localizer, output.output, &error)),
                    ),
                },
            };
            if let Some(detail) = failure {
                diagnostics.record_observation_failure(
                    ObservationStage::WorkArea,
                    detail,
                    localizer,
                );
            }

            let reported_work_area = normalized.as_ref().map(|n| n.work_area());
            let work_area_provenance = normalized.as_ref().map(|n| n.provenance());
            let (scale, rotation) = normalized.map_or((None, None), |n| (n.scale(), n.rotation()));

            outputs.push(Output {
                id: core_id,
                key,
                name: localized_name,
                connector: output.connector.clone(),
                frame: output.frame,
                reported_work_area,
                work_area_provenance,
                scale,
                rotation,
                physical_size: output.physical_size,
                primary: output.primary,
                builtin: builtin_backend == Some(output.output),
            });
        }

        distinct_labels(&mut output_names);
        let labels_changed =
            self.output_names != output_names || self.output_connectors != output_connectors;
        self.output_ids = output_ids;
        self.output_names = output_names;
        self.output_connectors = output_connectors;
        self.output_keys = output_keys;
        self.follow_monitors(monitors);
        self.workspace_names = snapshot.workspace_names.clone();
        self.topology = topology;

        Ok((outputs, labels_changed))
    }

    /// `output`'s last fresh geometry, marked stale, while its frame, scale and
    /// rotation still match it; an area read in another coordinate space is
    /// forgotten instead.
    fn last_known_geometry(
        &mut self,
        facet: &dyn OutputGeometry,
        output: &OutputInfo,
    ) -> Option<NormalizedOutputGeometry> {
        let (frame, known) = self.last_known.get(&output.output)?;
        let scale = facet.scale(output.output).ok();
        let rotation = facet.rotation(output.output).ok();
        if *frame != output.frame || known.scale() != scale || known.rotation() != rotation {
            self.last_known.remove(&output.output);
            return None;
        }
        normalize_output_geometry(
            output,
            known.work_area(),
            scale,
            rotation,
            OutputProvenance::Stale,
        )
        .ok()
    }

    /// The number of each workspace of the last inventory, by its key.
    pub(in crate::wiring) fn workspace_numbers(&self) -> BTreeMap<String, u32> {
        let keys = self.workspace_keys.iter();
        keys.map(|(key, id)| (key.clone(), id.raw())).collect()
    }

    /// The workspaces whose number changed since the last inventory, from the old id to the new.
    pub(in crate::wiring) fn renumbered_workspaces(
        &mut self,
        snapshot: &Snapshot,
    ) -> BTreeMap<CoreWorkspaceId, CoreWorkspaceId> {
        self.identities.observe(snapshot, self.numbers_from_file);
        let keys = snapshot.workspace_keys.iter().cloned();
        let ids = snapshot.workspaces.iter();
        let now: BTreeMap<_, _> = keys
            .zip(ids.map(|id| CoreWorkspaceId::new(id.raw())))
            .collect();
        let before = std::mem::replace(&mut self.workspace_keys, now);
        before
            .into_iter()
            .filter_map(|(key, old)| Some((old, *self.workspace_keys.get(&key)?)))
            .filter(|(old, new)| old != new)
            .collect()
    }

    /// Builds core [`Workspace`] entries and `count_known` from `snapshot`.
    pub(in crate::wiring) fn translate_workspaces(
        &self,
        snapshot: &Snapshot,
    ) -> (Vec<Workspace>, bool) {
        let count_known = !snapshot.workspaces.is_empty();
        let workspaces = snapshot
            .workspaces
            .iter()
            .enumerate()
            .map(|(index, ws)| Workspace {
                id: CoreWorkspaceId::new(ws.raw()),
                name: snapshot
                    .workspace_names
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("{}", index + 1)),
            })
            .collect();
        (workspaces, count_known)
    }

    /// Builds an [`ObservedSnapshot`] from translated outputs, workspaces and windows.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::wiring) fn build_snapshot(
        &self,
        backend: &BackendSession,
        snapshot: &Snapshot,
        outputs: Vec<Output>,
        workspaces: Vec<Workspace>,
        count_known: bool,
        windows: Vec<Window>,
        active_window: Option<WindowId>,
    ) -> ObservedChange {
        let geometry = backend.output_geometry().ok();
        let work_area_source = geometry
            .map_or(WorkAreaSource::PlatformEnforcedReservation, |geometry| {
                geometry.work_area_source()
            });
        let outputs_on_every_workspace = self
            .output_ids
            .iter()
            .filter(|(output, _)| geometry.is_some_and(|it| it.spans_workspaces(**output)))
            .map(|(_, output)| *output)
            .collect();
        let screen_space = Some(CoordinateSpace::from_output_with_rotation(
            snapshot.screen,
            RationalScale::ONE,
            None,
        ));
        ObservedChange::Rebuild(ObservedSnapshot {
            epoch: SessionEpoch::initial(),
            screen: Some(snapshot.screen),
            screen_space,
            work_area_source,
            class_field: backend.primary_identity_field(),
            outputs,
            workspaces,
            count_known,
            active_workspace: CoreWorkspaceId::new(snapshot.workspace.raw()),
            outputs_on_every_workspace,
            windows,
            active_window,
        })
    }

    /// Builds an [`ObservedWindow`] from backend data and optional metadata.
    /// `parent_workspace` is the workspace of its transient parent, when observed.
    pub(in crate::wiring) fn translate_window(
        &mut self,
        backend: &BackendSession,
        info: &tessera_backend::WindowInfo,
        output: OutputId,
        parent_workspace: Option<CoreWorkspaceId>,
        metadata: Option<&tessera_backend::WindowMetadata>,
    ) -> ObservedWindow {
        let naming = backend.application_name_provider();
        let class_field = backend.primary_identity_field();
        let identity = match metadata {
            Some(meta) => {
                let names =
                    self.window_names
                        .entry(info.window)
                        .or_insert_with(|| KnownWindowNames {
                            pid: meta.pid,
                            class: meta.class.clone(),
                            instance: meta.instance.clone(),
                            name: None,
                            executable: None,
                        });
                if names.pid != meta.pid
                    || names.class != meta.class
                    || names.instance != meta.instance
                {
                    *names = KnownWindowNames {
                        pid: meta.pid,
                        class: meta.class.clone(),
                        instance: meta.instance.clone(),
                        name: None,
                        executable: None,
                    };
                }
                let app_names = if meta.app_names.is_empty() {
                    let name = names.name.clone().or_else(|| {
                        [&meta.class, &meta.instance]
                            .into_iter()
                            .find_map(|id| {
                                naming.and_then(|provider| provider.application_name(meta.pid, id))
                            })
                            .map(Arc::<str>::from)
                            .filter(|name| !name.is_empty())
                    });
                    names.name.clone_from(&name);
                    name.map_or_else(Arc::default, |name| Arc::from([name]))
                } else {
                    Arc::from(
                        meta.app_names
                            .iter()
                            .map(|name| Arc::from(name.as_str()))
                            .collect::<Vec<_>>(),
                    )
                };
                let executable = names.executable.clone().or_else(|| {
                    meta.pid
                        .and_then(|pid| naming.and_then(|provider| provider.executable_name(pid)))
                        .map(Arc::<str>::from)
                });
                names.executable.clone_from(&executable);
                WindowIdentity {
                    instance: Arc::from(meta.instance.as_str()),
                    class: Arc::from(meta.class.as_str()),
                    app_names,
                    executable: executable.unwrap_or_default(),
                    class_field,
                }
            }
            None => WindowIdentity {
                class_field,
                ..WindowIdentity::default()
            },
        };
        let minimum_size = metadata.and_then(|meta| {
            let extents = info.extents.unwrap_or_default();
            meta.minimum_size.map(|min| LearnedMinimum {
                width: min
                    .width
                    .saturating_add(extents.left)
                    .saturating_add(extents.right),
                height: min
                    .height
                    .saturating_add(extents.top)
                    .saturating_add(extents.bottom),
            })
        });
        let maximum_size = metadata.and_then(|meta| {
            let extents = info.extents.unwrap_or_default();
            let add_axis = |limit: u32, before: u32, after: u32| {
                if limit == 0 {
                    0
                } else {
                    limit.saturating_add(before).saturating_add(after)
                }
            };
            meta.maximum_size.map(|max| LearnedMaximum {
                width: add_axis(max.width, extents.left, extents.right),
                height: add_axis(max.height, extents.top, extents.bottom),
            })
        });
        let membership = match parent_workspace {
            Some(parent) if !info.membership.is_sticky() => WindowMembership::One(parent),
            _ => info.membership.clone(),
        };
        ObservedWindow {
            id: info.window,
            output,
            membership,
            frame: Some(info.frame),
            client: Some(info.client),
            extents: info.extents.map(|e| Insets {
                top: e.top,
                right: e.right,
                bottom: e.bottom,
                left: e.left,
            }),
            identity,
            own_process: metadata.map_or(Observed::Unknown(Unobserved::Unread), |meta| {
                meta.own_process
            }),
            minimized: info.state.iconic,
            off_space: info.state.off_space,
            fullscreen: info.state.fullscreen,
            maximized: info.state.maximized,
            // Without metadata the parent was not read: unknown, never "none".
            parent: metadata.map_or(ParentRelation::Unknown, |meta| {
                tessera_core::rules::declared_parent(&meta.window_types, meta.parent)
            }),
            modal: info.state.modal,
            fixed_size: info.state.fixed_size,
            minimum_size,
            maximum_size,
        }
    }

    /// Resolves `window`'s backend output id to a core output id. When the id is
    /// absent, unknown or not in `outputs`, the window keeps the output it was last
    /// attributed to while that output is listed, and gets `fallback` otherwise.
    pub(in crate::wiring) fn resolve_output(
        &mut self,
        window: WindowId,
        backend_output: Option<BackendOutputId>,
        outputs: &[Output],
        fallback: OutputId,
    ) -> OutputId {
        let listed = |id: &OutputId| outputs.iter().any(|o| o.id == *id);
        let resolved = backend_output
            .and_then(|id| self.output_id(id))
            .filter(listed)
            .or_else(|| self.window_outputs.get(&window).copied().filter(listed))
            .unwrap_or(fallback);
        self.window_outputs.insert(window, resolved);
        resolved
    }

    /// Forgets output attribution and application names for windows absent from the latest snapshot.
    pub(in crate::wiring) fn retain_windows(&mut self, alive: impl Fn(&WindowId) -> bool) {
        self.window_outputs.retain(|window, _| alive(window));
        self.window_names.retain(|window, _| alive(window));
    }

    /// Chooses the fallback output id from `outputs` (primary, then first, else `OutputId(0)`).
    pub(in crate::wiring) fn fallback_output(outputs: &[Output]) -> OutputId {
        outputs
            .iter()
            .find(|o| o.primary)
            .or_else(|| outputs.first())
            .map_or(OutputId::new(0), |o| o.id)
    }
}

pub(super) fn output_failure_text(
    localizer: &Localizer,
    output: BackendOutputId,
    error: &dyn std::fmt::Display,
) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("id", output.raw().to_string());
    args.set("error", error.to_string());
    localizer.text_with(crate::message_ids::OBSERVATION_OUTPUT_FAILED, &args)
}

mod identities;
mod monitors;
