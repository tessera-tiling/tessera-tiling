// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot decoding: the script's pages (or the serving daemon's `Inspect` reply) become a
//! [`Snapshot`] plus the caches the facets read.

use std::collections::HashMap;
use tessera_backend::IpcFault;
use tessera_core::WorkspaceId;
use tessera_core::workspace::workspace_count_or_one;

use futures_lite::future;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{OutputId, OutputInfo, Snapshot, WindowInfo, WindowMetadata};
use tessera_backend_bridge::{Page, WireScale, read_pages};
use tessera_core::geometry::{Point, Rect};
use tessera_core::layout::WindowId;

use super::{KWinIpcClient, KWinOutputGeometry};
use crate::error::KWinIpcError;
use crate::protocol::{
    BUS_NAME, INTERFACE, KWinCommand, KWinInspectReply, KWinResponse, KWinSnapshotPage,
    OBJECT_PATH, workspace_from_wire,
};

impl KWinIpcClient {
    pub(crate) fn fetch_snapshot_page(
        &self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<KWinSnapshotPage>, KWinIpcError> {
        let response = self.exchange(
            epoch,
            KWinCommand::RequestSnapshotPage {
                epoch,
                page_index,
                include_workspace_keys: true,
            },
        )?;
        match response {
            KWinResponse::SnapshotPage(page) => Ok(Page {
                epoch: page.epoch,
                page_index: page.page_index,
                total_pages: page.total_pages,
                window_count: page.windows.len(),
                payload: page,
            }),
            other => Err(KWinIpcError::Fault(IpcFault::Serialization(format!(
                "expected SnapshotPage, got {other:?}"
            )))),
        }
    }

    pub(crate) fn assemble_snapshot_pages(
        &self,
        epoch: u64,
        pages: Vec<KWinSnapshotPage>,
        update_live_caches: bool,
    ) -> Result<Snapshot, KWinIpcError> {
        let assembled = assemble(&pages, &self.kernel_ports)?;
        let mut state = self.shared.state();
        if update_live_caches {
            state.gate.replace_frames(assembled.frames);
            // A session that closed while the pages were read must not leave caches behind.
            if state.session.as_ref().is_some_and(|s| s.epoch == epoch) {
                state.metadata = assembled.metadata;
                state.pids = assembled.pids;
                state.output_geometries = assembled.geometries;
                state.latest_pages = pages;
            }
        } else {
            state.metadata = assembled.metadata;
            state.pids = assembled.pids;
        }
        drop(state);
        Ok(assembled.snapshot)
    }

    pub(super) fn read_pages(&self, epoch: u64) -> Result<Snapshot, KWinIpcError> {
        // The script picks `total_pages`, so the reader bounds the walk itself: by count in
        // `read_pages` and by time here, however slowly each page is answered.
        let clock = self.shared.clock.as_ref();
        let started = clock.now();
        let budget = self.shared.timeouts.snapshot_walk;

        let pages = read_pages(epoch, |page_index| {
            if clock.now().saturating_duration_since(started) > budget {
                return Err(KWinIpcError::Timeout);
            }
            self.fetch_snapshot_page(epoch, page_index)
        })?;
        self.assemble_snapshot_pages(epoch, pages, true)
    }

    /// Where the pointer is now: one exchange for the first snapshot page, which carries it,
    /// not a walk of the inventory. `None` when KWin gave the script no usable position.
    pub fn read_pointer(&self) -> Result<Option<Point>, KWinIpcError> {
        let epoch = self.connected_epoch()?;
        match self.exchange(
            epoch,
            KWinCommand::RequestSnapshotPage {
                epoch,
                page_index: 0,
                include_workspace_keys: true,
            },
        )? {
            KWinResponse::SnapshotPage(page) if page.epoch == epoch => {
                Ok(page.pointer.map(|p| Point::new(p.x, p.y)))
            }
            KWinResponse::SnapshotPage(page) => Err(KWinIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: epoch,
                active_epoch: page.epoch,
            })),
            other => Err(KWinIpcError::Fault(IpcFault::Serialization(format!(
                "expected SnapshotPage, got {other:?}"
            )))),
        }
    }

    /// Reads the raw snapshot pages from the running daemon serving [`BUS_NAME`].
    pub(crate) fn inspect_remote_pages(&self) -> Result<Vec<KWinSnapshotPage>, KWinIpcError> {
        let Some(bus) = &self.inspect_bus else {
            return Err(KWinIpcError::Fault(IpcFault::Disconnected));
        };
        let frame = call_daemon(bus, "Inspect")?;
        match serde_json::from_str::<KWinInspectReply>(&frame)
            .map_err(|error| KWinIpcError::Fault(IpcFault::Serialization(error.to_string())))?
        {
            KWinInspectReply::Pages(pages) => Ok(pages),
            KWinInspectReply::NoSnapshot => Err(KWinIpcError::Fault(IpcFault::Disconnected)),
        }
    }

    /// Reads the window inventory the daemon serving [`BUS_NAME`] last took from its script,
    /// through its read-only `Inspect` method. Nothing is claimed and nothing changes: no
    /// daemon, or a daemon whose script has not been read yet, is `Disconnected`.
    pub(super) fn inspect_remote(&self, _bus: &zbus::Connection) -> Result<Snapshot, KWinIpcError> {
        let pages = self.inspect_remote_pages()?;
        self.assemble_snapshot_pages(0, pages, false)
    }

    /// What the daemon serving [`BUS_NAME`] says its connected script can do, read through its
    /// read-only `InspectOperations` method; `None` for a client that does not inspect. Empty when
    /// no script is connected, or when the daemon predates the method: either way nothing is
    /// known to be available. A name this build does not know is skipped. `WindowPick` is never
    /// reported: it comes from KWin's own query, which only the daemon's process can ask.
    pub fn inspected_operations(&self) -> Option<Result<OperationSet, KWinIpcError>> {
        let bus = self.inspect_bus.as_ref()?;
        let frame = match call_daemon(bus, "InspectOperations") {
            Err(KWinIpcError::Bus(detail)) => {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::KWIN_WAYLAND_SLUG,
                    &format_args!(
                        "the running daemon does not report its operations detail={}",
                        detail
                    ),
                );
                return Some(Ok(OperationSet::empty()));
            }
            other => other,
        };
        Some(frame.and_then(|frame| {
            let names: Vec<String> = serde_json::from_str(&frame)
                .map_err(|error| KWinIpcError::Fault(IpcFault::Serialization(error.to_string())))?;
            Ok(BackendOperation::ALL
                .into_iter()
                .filter(|operation| names.iter().any(|name| name == operation.as_str()))
                .fold(OperationSet::empty(), OperationSet::with))
        }))
    }
}

/// Calls the read-only `method` of the daemon serving [`BUS_NAME`]; no daemon is `Disconnected`.
fn call_daemon(bus: &zbus::Connection, method: &str) -> Result<String, KWinIpcError> {
    let reply = future::block_on(bus.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        method,
        &(),
    ))
    .map_err(|error| match error {
        zbus::Error::FDO(fault)
            if matches!(
                *fault,
                zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_)
            ) =>
        {
            KWinIpcError::Fault(IpcFault::Disconnected)
        }
        other => KWinIpcError::Bus(other.to_string()),
    })?;
    reply
        .body()
        .deserialize()
        .map_err(|error| KWinIpcError::Bus(error.to_string()))
}

/// What one complete page walk says, before any of it is cached.
struct Assembled {
    snapshot: Snapshot,
    frames: HashMap<u64, Rect>,
    metadata: HashMap<WindowId, WindowMetadata>,
    pids: HashMap<WindowId, u32>,
    geometries: HashMap<OutputId, KWinOutputGeometry>,
}

fn assemble(
    pages: &[KWinSnapshotPage],
    kernel_ports: &std::path::Path,
) -> Result<Assembled, KWinIpcError> {
    let mut windows = Vec::new();
    let mut frames = HashMap::new();
    let mut metadata = HashMap::new();
    let mut pids = HashMap::new();
    let mut geometries = HashMap::new();
    let mut outputs: Vec<OutputInfo> = Vec::new();
    // The script's `id` is a positional index that shifts when a monitor goes; it only links
    // a window to its output within one snapshot. The identity is the connector name.
    let mut output_by_wire: HashMap<u64, OutputId> = HashMap::new();
    let first_page = pages.first().ok_or_else(|| {
        KWinIpcError::Fault(IpcFault::Serialization(
            "KWin reported no snapshot pages".to_owned(),
        ))
    })?;
    let focused_window = first_page.focused_window.map(WindowId::new);
    let active_workspace = workspace_from_wire(first_page.active_workspace)
        .ok_or_else(|| not_a_desktop(first_page.active_workspace))?;
    let workspaces_count = workspace_count_or_one(first_page.workspaces_count);

    for (page_index, page) in pages.iter().enumerate() {
        if page_index == 0 {
            geometries.clear();
            outputs = Vec::with_capacity(page.outputs.len());
            for output in &page.outputs {
                // A connector name is unique; a repeated one is told apart by its wire index.
                let repeated = |known: &OutputInfo| known.connector.as_ref() == Some(&output.name);
                let id = if outputs.iter().any(repeated) {
                    OutputId::from_stable_key(&format!("{}#{}", output.name, output.id))
                } else {
                    OutputId::from_stable_key(&output.name)
                };
                output_by_wire.insert(output.id, id);
                let scale = output.scale.and_then(WireScale::to_scale);
                let frame = output.geometry.and_then(|r| r.to_rect());
                geometries.insert(
                    id,
                    KWinOutputGeometry {
                        work_area: output.work_area.and_then(|r| r.to_rect()),
                        scale,
                    },
                );
                let identity = tessera_backend_bridge::kernel_edid(kernel_ports, &output.name);
                outputs.push(OutputInfo {
                    output: id,
                    // The connector KWin reports for the output.
                    connector: Some(output.name.clone()),
                    name: tessera_backend::EdidIdentity::name_on_screen(
                        identity.as_ref(),
                        &output.name,
                    ),
                    identity,
                    frame,
                    physical_size: tessera_core::PhysicalSize::Unknown(
                        tessera_core::PhysicalUnknown::Unsupported,
                    ),
                    primary: output.primary,
                    connected: true,
                });
            }
        }
        for window in &page.windows {
            if !crate::protocol::is_managed_window(window.window_type) {
                continue;
            }
            let Some(frame) = window.frame.and_then(|r| r.to_rect()) else {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::KWIN_WAYLAND_SLUG,
                    &format_args!("skipping window with an invalid frame window={}", window.id),
                );
                continue;
            };
            frames.insert(window.id, frame);
            let workspaces = window
                .workspaces
                .iter()
                .map(|&wire| workspace_from_wire(wire).ok_or_else(|| not_a_desktop(wire)))
                .collect::<Result<Vec<_>, _>>()?;
            let (state, membership) = window.state.observe_on(
                tessera_core::observed::Observed::Known(&workspaces),
                active_workspace,
            );
            let client = window.client_rect.and_then(|rect| rect.to_rect());
            windows.push(WindowInfo {
                window: WindowId::new(window.id),
                frame,
                client: client.unwrap_or(frame),
                membership,
                state,
                extents: client.and_then(|client| {
                    tessera_backend::facets::FrameExtents::between(frame, client)
                }),
                output: window
                    .output
                    .and_then(|wire| output_by_wire.get(&wire).copied()),
            });
            metadata.insert(
                WindowId::new(window.id),
                WindowMetadata {
                    pid: window.pid,
                    parent: window.parent.into(),
                    minimum_size: window.min_size.map(|[width, height]| {
                        tessera_backend::facets::MinimumClientSize { width, height }
                    }),
                    maximum_size: window.max_size.map(|[width, height]| {
                        tessera_backend::facets::MaximumClientSize { width, height }
                    }),
                    window_types: vec![window.window_type.window_type()],
                    ..WindowMetadata::from_app_id(window.title.clone(), window.app_id.clone())
                },
            );
            if let Some(pid) = window.pid {
                pids.insert(WindowId::new(window.id), pid);
            }
        }
    }

    let screen = bounding_box(&outputs).ok_or_else(|| {
        KWinIpcError::Fault(IpcFault::Serialization(
            "no valid output frame reported by KWin".to_owned(),
        ))
    })?;

    Ok(Assembled {
        snapshot: Snapshot {
            screen,
            active_window: focused_window
                .filter(|id| windows.iter().any(|window| window.window == *id)),
            windows,
            workspace: active_workspace,
            workspaces: (0..workspaces_count).map(WorkspaceId::new).collect(),
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: Vec::new(),
            workspace_keys: first_page.workspace_keys.clone(),
            outputs,
        },
        frames,
        metadata,
        pids,
        geometries,
    })
}

/// Bounding box of the outputs; `None` when none reports a usable frame.
fn bounding_box(outputs: &[OutputInfo]) -> Option<Rect> {
    Rect::bounding_box(outputs.iter().filter_map(|output| output.frame))
}

/// A desktop number the script reported that is no desktop: the page is malformed.
fn not_a_desktop(wire: u32) -> KWinIpcError {
    KWinIpcError::Fault(IpcFault::Serialization(format!(
        "desktop number {wire} is not a 1-based desktop"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn frame_and_client_rectangles_preserve_decoration_extents() {
        use tessera_backend::facets::FrameExtents;
        let cases = [
            (
                r#"{"x":10,"y":48,"width":500,"height":500}"#,
                Some(FrameExtents::new(0, 0, 28, 0)),
            ),
            (
                r#"{"x":10,"y":20,"width":500,"height":528}"#,
                Some(FrameExtents::default()),
            ),
            (
                r#"{"x":12,"y":44,"width":495,"height":500}"#,
                Some(FrameExtents::new(2, 3, 24, 4)),
            ),
            ("null", None),
            (r#"{"x":9,"y":20,"width":500,"height":528}"#, None),
        ];
        for (client, expected) in cases {
            for (fullscreen, maximized) in [(false, false), (true, false), (false, true)] {
                let page: KWinSnapshotPage = serde_json::from_str(&format!(
                r#"{{"epoch":1,"page_index":0,"total_pages":1,"windows":[{{"id":1,"window_type":"normal",
                "frame":{{"x":10,"y":20,"width":500,"height":528}},"client_rect":{client},
                "workspaces":[1],"state":{{"iconic":false,"fullscreen":{fullscreen},"modal":false,
                "sticky":false,"fixed_size":false,"maximized":{maximized}}},"title":null,"app_id":null,"parent":"none","min_size":[711,478],"max_size":[1000,500]}}],
                "outputs":[{{"id":1,"name":"test","geometry":{{"x":0,"y":0,"width":800,"height":600}},
                "work_area":null,"scale":1,"primary":true}}],"active_workspace":1,"workspaces_count":1,"focused_window":1}}"#
            )).unwrap();
                let assembled = assemble(&[page], Path::new("/no/ports")).unwrap();
                assert_eq!(assembled.snapshot.windows[0].extents, expected);
                let metadata = &assembled.metadata[&WindowId::new(1)];
                assert_eq!(metadata.minimum_size.map(|size| size.height), Some(478));
                assert_eq!(metadata.maximum_size.map(|size| size.height), Some(500));
            }
        }
    }

    /// A window's `parent` reaches its metadata as sent: a child on page 0 names its parent on
    /// page 1, and a child whose parent no page lists still names it (never "no parent").
    #[test]
    fn a_child_keeps_its_parent_id_across_pages_and_without_its_parent() {
        use tessera_core::observed::ParentRelation;
        let window = |id: u64, parent: &str| {
            format!(
                r#"{{"id":{id},"window_type":"normal",
                "frame":{{"x":0,"y":0,"width":100,"height":100}},"client_rect":null,
                "workspaces":[1],"state":{{"iconic":false,"fullscreen":false,"modal":false,
                "sticky":false,"fixed_size":false,"maximized":false}},
                "title":null,"app_id":null,"parent":{parent}}}"#
            )
        };
        let page = |index: usize, windows: &[String]| -> KWinSnapshotPage {
            serde_json::from_str(&format!(
                r#"{{"epoch":1,"page_index":{index},"total_pages":2,"windows":[{}],
                "outputs":[{{"id":1,"name":"test","geometry":{{"x":0,"y":0,"width":800,"height":600}},
                    "work_area":null,"scale":1,"primary":true}}],
                "active_workspace":1,"workspaces_count":1,"focused_window":null}}"#,
                windows.join(",")
            ))
            .unwrap()
        };
        let pages = [
            page(0, &[window(1, r#"{"id":3}"#), window(2, r#"{"id":99}"#)]),
            page(1, &[window(3, r#""none""#)]),
        ];
        let assembled = assemble(&pages, Path::new("/no/ports")).unwrap();
        let parent = |id: u64| assembled.metadata[&WindowId::new(id)].parent;
        assert_eq!(
            [parent(1), parent(2), parent(3)],
            [
                ParentRelation::Parent(WindowId::new(3)),
                ParentRelation::Parent(WindowId::new(99)),
                ParentRelation::KnownNone,
            ]
        );
    }
}

#[cfg(test)]
mod inventory_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn an_empty_snapshot_page_list_is_rejected() {
        assert!(matches!(
            assemble(&[], Path::new("/no/ports")),
            Err(KWinIpcError::Fault(IpcFault::Serialization(message)))
                if message == "KWin reported no snapshot pages"
        ));
    }

    /// Only a window core manages reaches the snapshot, and so the tiling: a dialog or utility
    /// is unmanaged (it floats), and a dock, the desktop, a tooltip, a menu, a notification and a
    /// splash are system surfaces.
    #[test]
    fn only_managed_windows_reach_the_snapshot_and_the_tiling() {
        let kinds = [
            "normal",
            "dialog",
            "utility",
            "toolbar",
            "splash",
            "notification",
            "popup_menu",
            "dropdown_menu",
            "menu",
            "tooltip",
            "dock",
            "desktop",
            "system",
        ];
        let windows = kinds
            .iter()
            .enumerate()
            .map(|(id, kind)| {
                format!(
                    r#"{{"id":{id},"window_type":"{kind}",
                    "frame":{{"x":0,"y":0,"width":100,"height":100}},"client_rect":null,
                    "workspaces":[1],"state":{{"iconic":false,"fullscreen":false,"modal":false,
                    "sticky":false,"fixed_size":false,"maximized":false}},
                    "title":null,"app_id":null,"parent":"none"}}"#
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let page: KWinSnapshotPage = serde_json::from_str(&format!(
            r#"{{"epoch":1,"page_index":0,"total_pages":1,"windows":[{windows}],
            "outputs":[{{"id":1,"name":"test","geometry":{{"x":0,"y":0,"width":800,"height":600}},
                "work_area":null,"scale":1,"primary":true}}],
            "active_workspace":1,"workspaces_count":1,"focused_window":1}}"#
        ))
        .unwrap();
        let assembled = assemble(&[page], Path::new("/no/ports")).unwrap();
        let ids = |windows: &mut dyn Iterator<Item = &WindowInfo>| {
            windows.map(|info| info.window).collect::<Vec<_>>()
        };
        assert_eq!(
            ids(&mut assembled.snapshot.windows.iter()),
            [WindowId::new(0)]
        );
        // The focused window is a dialog: unmanaged, so it is not the active window.
        assert_eq!(assembled.snapshot.active_window, None);
    }

    /// The keys of the desktops reach the inventory; a script that sends none leaves it empty.
    #[test]
    fn the_desktop_keys_of_the_first_page_are_in_the_inventory() {
        for (sent, want) in [(r#""workspace_keys":["d1"],"#, vec!["d1"]), ("", vec![])] {
            let page: KWinSnapshotPage = serde_json::from_str(&format!(
                r#"{{"epoch":1,"page_index":0,"total_pages":1,"windows":[],{sent}
                "outputs":[{{"id":1,"name":"test","geometry":{{"x":0,"y":0,"width":800,"height":600}},
                    "work_area":null,"scale":1,"primary":true}}],
                "active_workspace":1,"workspaces_count":1,"focused_window":null}}"#
            ))
            .unwrap();
            assert_eq!(
                assemble(&[page], Path::new("/no/ports"))
                    .unwrap()
                    .snapshot
                    .workspace_keys,
                want
            );
        }
    }
}

#[cfg(test)]
#[path = "snapshot/output_cases.rs"]
mod outputs_tests;
