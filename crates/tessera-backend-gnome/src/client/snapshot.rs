// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot pages, their assembly into one snapshot, and the outputs the extension reports.

use super::*;

impl GnomeIpcClient {
    /// What the latest complete snapshot said about `window`; `None` for a window it did not list.
    pub fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata> {
        self.metadata.get(&window).cloned()
    }

    /// Fetches a single snapshot inventory page for `epoch`.
    pub(crate) fn fetch_snapshot_page(
        &mut self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<GnomeSnapshotPage>, GnomeIpcError> {
        if !self.is_connected() {
            return Err(GnomeIpcError::Fault(IpcFault::Disconnected));
        }
        let cmd = GnomeCommand::RequestSnapshotPage {
            epoch,
            page_index,
            include_titles: true,
            include_workspace_spans: true,
            include_workspace_keys: true,
        };
        match self.exchange(&cmd, "SnapshotPage", &|r| {
            matches!(r, GnomeResponse::SnapshotPage(_))
        })? {
            GnomeResponse::SnapshotPage(page) => Ok(Page {
                epoch: page.epoch,
                page_index: page.page_index,
                total_pages: page.total_pages,
                window_count: page.windows.len(),
                payload: page,
            }),
            other => Err(GnomeIpcError::Fault(IpcFault::Serialization(format!(
                "expected SnapshotPage, got {other:?}"
            )))),
        }
    }

    /// Assembles a complete [`Snapshot`] from validated pages and refreshes cached
    /// outputs, metadata, and frame gate state.
    pub(crate) fn assemble_snapshot(
        &mut self,
        pages: Vec<GnomeSnapshotPage>,
    ) -> Result<Snapshot, GnomeIpcError> {
        let mut all_windows = Vec::new();
        let mut metadata = HashMap::new();
        let mut outputs = Vec::new();
        let mut focused_window = None;
        let mut active_workspace = WorkspaceId::new(0);
        let mut workspaces_count = 1u32;
        let mut workspace_keys = Vec::new();

        for (current_page, page) in pages.into_iter().enumerate() {
            if current_page == 0 {
                if page.workspaces_count == 0 {
                    return Err(GnomeIpcError::Fault(IpcFault::Serialization(
                        "snapshot reported no workspaces".to_owned(),
                    )));
                }
                focused_window = page.focused_window.map(WindowId::new);
                active_workspace = WorkspaceId::new(page.active_workspace);
                workspaces_count = page.workspaces_count;
                workspace_keys = page.workspace_keys;
                self.outputs.clear();
                for o in page.outputs {
                    let Some(record) = output_record(o, &self.kernel_ports) else {
                        continue;
                    };
                    outputs.push(record.info.clone());
                    self.outputs.insert(record.info.output, record);
                }
            }
            for w in page.windows {
                // A window the Shell places on no workspace is on none Tessera can name; the
                // rest of the snapshot still stands.
                let workspace = w.workspace.map(WorkspaceId::new);
                let Some(frame) = w.frame.to_rect() else {
                    tessera_backend::trace::log_event_detail(
                        crate::adapter::GNOME_WAYLAND_SLUG,
                        &format_args!("skipping window with an invalid frame window={}", w.id),
                    );
                    continue;
                };
                let client = w.client_rect.and_then(|r| r.to_rect()).unwrap_or(frame);
                let (state, membership) = w.state.observe_on(
                    workspace.as_ref().map_or(
                        tessera_core::observed::Observed::Unknown(
                            tessera_core::observed::Unobserved::Unread,
                        ),
                        |workspace| {
                            tessera_core::observed::Observed::Known(std::slice::from_ref(workspace))
                        },
                    ),
                    active_workspace,
                );
                all_windows.push(WindowInfo {
                    window: WindowId::new(w.id),
                    frame,
                    client,
                    membership,
                    state,
                    extents: None,
                    output: w.output.as_deref().and_then(|connector| {
                        outputs
                            .iter()
                            .find(|output| output.connector.as_deref() == Some(connector))
                            .map(|output| output.output)
                    }),
                });
                metadata.insert(
                    WindowId::new(w.id),
                    WindowMetadata {
                        pid: w.pid,
                        parent: w.parent.into(),
                        minimum_size: w.min_size.map(|[width, height]| {
                            tessera_backend::facets::MinimumClientSize { width, height }
                        }),
                        maximum_size: w.max_size.map(|[width, height]| {
                            tessera_backend::facets::MaximumClientSize { width, height }
                        }),
                        ..WindowMetadata::from_app_id(w.title, w.app_id)
                    },
                );
            }
        }

        let screen_rect =
            Rect::bounding_box(outputs.iter().filter_map(|o| o.frame)).ok_or_else(|| {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::GNOME_WAYLAND_SLUG,
                    &format_args!("no valid display outputs in snapshot; tiling cannot proceed"),
                );
                self.gate.require_resnapshot();
                GnomeIpcError::NoValidMonitor
            })?;

        self.gate
            .replace_frames(all_windows.iter().map(|w| (w.window.raw(), w.frame)));
        self.metadata = metadata;
        self.gate.clear_resnapshot();

        let workspaces: Vec<WorkspaceId> = (0..workspaces_count).map(WorkspaceId::new).collect();
        Ok(Snapshot {
            screen: screen_rect,
            active_window: focused_window,
            windows: all_windows,
            workspace: active_workspace,
            workspaces,
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: Vec::new(),
            workspace_keys,
            outputs,
        })
    }

    /// Fetches all pages of window inventory, enforcing the 256 window per page limit.
    pub fn fetch_snapshot(&mut self) -> Result<Snapshot, GnomeIpcError> {
        let epoch = self.epoch;
        let pages = read_pages(epoch, |page_index| {
            self.fetch_snapshot_page(epoch, page_index)
        })?;
        self.assemble_snapshot(pages)
    }

    /// Queries output geometry records, updating the cached outputs from a fresh page 0.
    pub(crate) fn fetch_outputs(
        &mut self,
    ) -> Result<HashMap<OutputId, OutputGeometryRecord>, GnomeIpcError> {
        if !self.is_connected() {
            return Err(GnomeIpcError::Fault(IpcFault::Disconnected));
        }
        let cmd = GnomeCommand::RequestSnapshotPage {
            epoch: self.epoch,
            page_index: 0,
            include_titles: false,
            include_workspace_spans: true,
            include_workspace_keys: false,
        };
        let resp = self.exchange(&cmd, "SnapshotPage", &|r| {
            matches!(r, GnomeResponse::SnapshotPage(_))
        })?;

        match resp {
            GnomeResponse::SnapshotPage(page) => {
                if page.epoch != self.epoch {
                    return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                        command_epoch: page.epoch,
                        active_epoch: self.epoch,
                    }));
                }
                let records: HashMap<_, _> = page
                    .outputs
                    .into_iter()
                    .filter_map(|output| output_record(output, &self.kernel_ports))
                    .map(|record| (record.info.output, record))
                    .collect();
                self.outputs = records.clone();
                Ok(records)
            }
            other => Err(GnomeIpcError::Fault(IpcFault::Serialization(format!(
                "expected SnapshotPage, got {other:?}"
            )))),
        }
    }

    pub(crate) fn cached_outputs(&self) -> &HashMap<OutputId, OutputGeometryRecord> {
        &self.outputs
    }
}
