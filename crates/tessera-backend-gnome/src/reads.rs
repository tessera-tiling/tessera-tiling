// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace, inspection and pointer reads of the extension.
//!
//! Neither read touches the client's snapshot state (frames, metadata, the resnapshot gate):
//! they are plain questions with plain answers, checked for epoch, shape and consistency here, so
//! a reply that contradicts itself is a protocol error and never an available workspace.

use tessera_backend::facets::OutputInfo;
use tessera_backend_bridge::{IpcFault, Page, read_pages};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Point;

use crate::client::{GnomeIpcClient, output_info};
use crate::error::GnomeIpcError;
use crate::protocol::{GnomeCommand, GnomeInspectedWindowDto, GnomeResponse, GnomeWorkspaceDto};

/// One workspace of the Shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceEntry {
    pub id: WorkspaceId,
    /// The name the Shell shows for it, when it reports one.
    pub name: Option<String>,
}

/// The Shell's workspaces and active workspace.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceRead {
    pub active: WorkspaceId,
    pub workspaces: Vec<WorkspaceEntry>,
}

/// Everything one inspection read returns.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectionRead {
    /// `GNOME Shell (Mutter <version>)`, as the Shell reports it.
    pub shell: Option<String>,
    pub workspaces: WorkspaceRead,
    pub focused_window: Option<u64>,
    pub outputs: Vec<OutputInfo>,
    pub windows: Vec<GnomeInspectedWindowDto>,
}

fn malformed(detail: impl Into<String>) -> GnomeIpcError {
    GnomeIpcError::Fault(IpcFault::Serialization(detail.into()))
}

/// A reply that is not the data asked for: the extension's refusal, or a malformed answer.
fn unexpected(expected: &str, reply: GnomeResponse) -> GnomeIpcError {
    match reply {
        GnomeResponse::Refused { reason, .. } => GnomeIpcError::Refused(reason),
        other => malformed(format!("expected {expected}, got {other:?}")),
    }
}

/// The workspaces of a reply, only when the list is non-empty, numbered `0..n` in order and the
/// active index is one of them: the Shell cannot be on a workspace it does not list.
fn workspace_read(
    active: u32,
    listed: Vec<GnomeWorkspaceDto>,
) -> Result<WorkspaceRead, GnomeIpcError> {
    if listed.is_empty() {
        return Err(malformed("the extension lists no workspace"));
    }
    for (position, entry) in listed.iter().enumerate() {
        if usize::try_from(entry.index).ok() != Some(position) {
            return Err(malformed(format!(
                "workspace {} is listed at position {position}",
                entry.index
            )));
        }
    }
    if usize::try_from(active).map_or(true, |active| active >= listed.len()) {
        return Err(malformed(format!(
            "active workspace {active} is not among the {} listed",
            listed.len()
        )));
    }
    Ok(WorkspaceRead {
        active: WorkspaceId::new(active),
        workspaces: listed
            .into_iter()
            .map(|entry| WorkspaceEntry {
                id: WorkspaceId::new(entry.index),
                name: entry.name,
            })
            .collect(),
    })
}

impl GnomeIpcClient {
    /// Asks the Shell for its workspaces and the active one.
    pub fn fetch_workspaces(&mut self) -> Result<WorkspaceRead, GnomeIpcError> {
        if !self.is_connected() {
            return Err(GnomeIpcError::Fault(IpcFault::Disconnected));
        }
        let epoch = self.epoch();
        let reply = self.exchange(
            &GnomeCommand::RequestWorkspaces { epoch },
            "Workspaces",
            &|r| matches!(r, GnomeResponse::Workspaces(_)),
        )?;
        let GnomeResponse::Workspaces(page) = reply else {
            return Err(unexpected("Workspaces", reply));
        };
        if page.epoch != epoch {
            return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: page.epoch,
                active_epoch: epoch,
            }));
        }
        workspace_read(page.active, page.workspaces)
    }

    /// Reads every page of the full window list, plus the monitors and workspaces of page 0.
    pub fn fetch_inspection(&mut self) -> Result<InspectionRead, GnomeIpcError> {
        if !self.is_connected() {
            return Err(GnomeIpcError::Fault(IpcFault::Disconnected));
        }
        let epoch = self.epoch();
        let pages = read_pages(epoch, |page_index| {
            let command = GnomeCommand::RequestInspection {
                epoch,
                page_index,
                include_titles: true,
            };
            let reply = self.exchange(&command, "Inspection", &|r| {
                matches!(r, GnomeResponse::Inspection(_))
            })?;
            let GnomeResponse::Inspection(page) = reply else {
                return Err(unexpected("Inspection", reply));
            };
            Ok(Page {
                epoch: page.epoch,
                page_index: page.page_index,
                total_pages: page.total_pages,
                window_count: page.windows.len(),
                payload: page,
            })
        })?;
        let mut windows = Vec::new();
        let mut first = None;
        for (page_index, page) in pages.into_iter().enumerate() {
            windows.extend(page.windows);
            if page_index == 0 {
                first = Some((
                    page.shell,
                    workspace_read(page.active_workspace, page.workspaces)?,
                    page.focused_window,
                    page.outputs,
                ));
            }
        }
        let (shell, workspaces, focused_window, listed_outputs) =
            first.ok_or_else(|| malformed("the extension sent no inspection page"))?;
        let outputs = listed_outputs
            .iter()
            .filter_map(|output| output_info(output, &self.kernel_ports))
            .collect();
        Ok(InspectionRead {
            shell,
            workspaces,
            focused_window,
            outputs,
            windows,
        })
    }

    /// Asks the Shell where the pointer is, in the Shell's global coordinates.
    pub fn fetch_pointer(&mut self) -> Result<Point, GnomeIpcError> {
        if !self.is_connected() {
            return Err(GnomeIpcError::Fault(IpcFault::Disconnected));
        }
        let epoch = self.epoch();
        let reply = self.exchange(&GnomeCommand::RequestPointer { epoch }, "Pointer", &|r| {
            matches!(r, GnomeResponse::Pointer(_))
        })?;
        let GnomeResponse::Pointer(page) = reply else {
            return Err(unexpected("Pointer", reply));
        };
        if page.epoch != epoch {
            return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: page.epoch,
                active_epoch: epoch,
            }));
        }
        Ok(Point::new(page.x, page.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::GnomeOutputDto;
    use tessera_backend_bridge::{WireRect, WireScale};

    fn entry(index: u32) -> GnomeWorkspaceDto {
        GnomeWorkspaceDto { index, name: None }
    }

    #[test]
    fn an_output_with_a_degenerate_work_area_is_still_listed() {
        let rect = |width, height| WireRect {
            x: 0,
            y: 0,
            width,
            height,
        };
        let output = GnomeOutputDto {
            identity: None,
            connector: "DP-1".into(),
            geometry: rect(1920, 1080),
            work_area: rect(0, 0),
            scale: WireScale(0.0),
            primary: true,
            spans_workspaces: false,
            size_mm: None,
        };
        let listed: Vec<_> = [output]
            .iter()
            .filter_map(|output| output_info(output, std::path::Path::new("/no/ports")))
            .collect();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "DP-1");
    }

    #[test]
    fn an_empty_workspace_list_is_malformed() {
        assert!(workspace_read(0, vec![]).is_err());
    }

    #[test]
    fn an_active_workspace_outside_the_list_is_malformed() {
        assert!(workspace_read(2, vec![entry(0), entry(1)]).is_err());
    }

    #[test]
    fn a_list_not_numbered_in_order_is_malformed() {
        assert!(workspace_read(0, vec![entry(1), entry(0)]).is_err());
    }

    #[test]
    fn a_consistent_list_reads_back_with_its_names() {
        let read = workspace_read(
            1,
            vec![
                GnomeWorkspaceDto {
                    index: 0,
                    name: Some("Work".into()),
                },
                entry(1),
            ],
        )
        .expect("consistent");
        assert_eq!(read.active, WorkspaceId::new(1));
        assert_eq!(read.workspaces.len(), 2);
        assert_eq!(read.workspaces[0].name.as_deref(), Some("Work"));
    }
}
