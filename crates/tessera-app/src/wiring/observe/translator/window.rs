// SPDX-License-Identifier: GPL-3.0-or-later

use super::{CoreWorkspaceId, KnownWindowNames, ObservationTranslator, OutputId};
use std::sync::Arc;
use tessera_backend::BackendSession;
use tessera_core::geometry::Insets;
use tessera_core::observed::{
    Observed, ObservedWindow, ParentRelation, Unobserved, WindowIdentity, WindowMembership,
};
use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};

impl ObservationTranslator {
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
}
