// SPDX-License-Identifier: GPL-3.0-or-later
//! A scripted Shell for the workspace and inspection reads: a model of the workspaces and windows
//! the test edits between reads (GNOME workspaces are dynamic), answered over a socketpair. The
//! peer acknowledges the handshake with the operations the test chooses and may push events
//! ahead of its next answer, as the Shell does.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::thread;

use tessera_backend_bridge::WindowStateDto;
use tessera_backend_bridge::WireWindowType;
use tessera_backend_bridge::{WireParent, WireRect, WireScale};
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeEvent, GnomeInspectedWindowDto, GnomeInspectionPage, GnomeOutputDto,
    GnomePointerPage, GnomeResponse, GnomeSnapshotPage, GnomeWorkspaceDto, GnomeWorkspacesPage,
    HandshakePayload,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};

use crate::support::MockPeerVerifier;
use tessera_backend_gnome::doubles::peer::{ack_for_epoch, receive, send};

/// The Shell's state; the test edits it between reads.
pub struct Model {
    /// One name slot per workspace, in order.
    pub workspaces: Vec<Option<String>>,
    pub active: u32,
    pub windows: Vec<GnomeInspectedWindowDto>,
    pub outputs: Vec<GnomeOutputDto>,
    pub focused: Option<u64>,
    pub shell: Option<String>,
    /// Pushed (stamped with the epoch and the next seq) ahead of the next answer.
    pub push: Vec<PushedEvent>,
    /// Answer with an active index one past the last workspace.
    pub answer_with_wrong_active: bool,
    /// Stamp the answers with this epoch instead of the session's.
    pub reply_epoch: Option<u64>,
    /// Answer every read with a refusal carrying this reason.
    pub refuse_reads: Option<String>,
    /// Where the Shell says the pointer is.
    pub pointer: (i32, i32),
}

pub enum PushedEvent {
    WorkspacesChanged { active_workspace: u32 },
}

pub fn model() -> Model {
    Model {
        workspaces: vec![None, None],
        active: 0,
        windows: Vec::new(),
        outputs: vec![GnomeOutputDto {
            connector: "Virtual-1".into(),
            geometry: WireRect::new(0, 0, 1280, 720),
            work_area: WireRect::new(0, 32, 1280, 688),
            scale: WireScale(1.0),
            primary: true,
            spans_workspaces: false,
            size_mm: None,
        }],
        focused: None,
        shell: Some("GNOME Shell (Mutter 51.1)".into()),
        push: Vec::new(),
        answer_with_wrong_active: false,
        reply_epoch: None,
        refuse_reads: None,
        pointer: (1500, 300),
    }
}

pub fn window(id: u64, class: &str, window_type: WireWindowType) -> GnomeInspectedWindowDto {
    GnomeInspectedWindowDto {
        id,
        frame: WireRect::new(10, 20, 640, 480),
        workspace: Some(0),
        state: WindowStateDto::default(),
        title: Some(format!("title {id}")),
        wm_class: Some(class.into()),
        wm_instance: Some(class.to_lowercase()),
        window_type,
        parent: WireParent::None,
        pid: Some(4000 + u32::try_from(id).unwrap_or(0)),
    }
}

/// The operations a full extension of this protocol announces.
pub fn every_operation() -> Vec<String> {
    tessera_backend::BackendOperation::ALL
        .iter()
        .map(|op| op.as_str().to_owned())
        .collect()
}

/// The shared model of a [`ScriptedShell`].
pub type Handle = Arc<Mutex<Model>>;

pub struct ScriptedShell {
    pub model: Handle,
    pub client: GnomeIpcClient,
}

impl ScriptedShell {
    /// A connected client whose peer announced `operations`.
    pub fn start(operations: Vec<String>) -> Self {
        let model = Arc::new(Mutex::new(model()));
        let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
        let shared = Arc::clone(&model);
        let thread = thread::spawn(move || {
            let GnomeCommand::Handshake(hello) = receive(&mut server_sock) else {
                panic!("handshake expected");
            };
            let epoch = hello.session_epoch;
            let ack = HandshakePayload {
                supported_operations: operations,
                ..hello
            };
            send(&mut server_sock, &ack_for_epoch(ack, epoch));
            let mut seq = 1;
            while let Ok(bytes) = read_frame(&mut server_sock) {
                let command = GnomeCommand::from_frame(&bytes)
                    .map(|(command, _)| command)
                    .expect("a command");
                let mut model = shared.lock().unwrap();
                for pushed in model.push.drain(..) {
                    let PushedEvent::WorkspacesChanged { active_workspace } = pushed;
                    let event = GnomeEvent::WorkspacesChanged {
                        seq,
                        epoch,
                        active_workspace,
                    };
                    seq += 1;
                    write_frame(&mut server_sock, &serde_json::to_vec(&event).unwrap()).unwrap();
                }
                let reply = match command {
                    _ if model.refuse_reads.is_some() => GnomeResponse::Refused {
                        reason: model.refuse_reads.clone().unwrap(),
                        protocol_version: None,
                    },
                    GnomeCommand::RequestWorkspaces { epoch: asked } => {
                        assert_eq!(asked, epoch, "the read carries the session epoch");
                        GnomeResponse::Workspaces(GnomeWorkspacesPage {
                            epoch: model.reply_epoch.unwrap_or(epoch),
                            active: active(&model),
                            workspaces: listed(&model),
                        })
                    }
                    GnomeCommand::RequestSnapshotPage {
                        epoch: asked,
                        page_index,
                        ..
                    } => {
                        assert_eq!(asked, epoch, "the read carries the session epoch");
                        GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                            epoch: model.reply_epoch.unwrap_or(epoch),
                            page_index,
                            total_pages: 1,
                            windows: Vec::new(),
                            outputs: if page_index == 0 {
                                model.outputs.clone()
                            } else {
                                Vec::new()
                            },
                            active_workspace: active(&model),
                            workspaces_count: u32::try_from(model.workspaces.len())
                                .expect("small fixture workspace count"),
                            workspace_keys: Vec::new(),
                            focused_window: model.focused,
                        })
                    }
                    GnomeCommand::RequestPointer { epoch: asked } => {
                        assert_eq!(asked, epoch, "the read carries the session epoch");
                        GnomeResponse::Pointer(GnomePointerPage {
                            epoch: model.reply_epoch.unwrap_or(epoch),
                            x: model.pointer.0,
                            y: model.pointer.1,
                        })
                    }
                    GnomeCommand::RequestInspection {
                        epoch: asked,
                        page_index,
                        ..
                    } => {
                        assert_eq!(asked, epoch, "the read carries the session epoch");
                        let first = page_index == 0;
                        GnomeResponse::Inspection(GnomeInspectionPage {
                            epoch: model.reply_epoch.unwrap_or(epoch),
                            page_index,
                            total_pages: 1,
                            windows: model.windows.clone(),
                            outputs: if first { model.outputs.clone() } else { vec![] },
                            workspaces: if first { listed(&model) } else { vec![] },
                            active_workspace: active(&model),
                            focused_window: model.focused,
                            shell: if first { model.shell.clone() } else { None },
                        })
                    }
                    other => panic!("the scripted Shell does not answer {other:?}"),
                };
                write_frame(&mut server_sock, &serde_json::to_vec(&reply).unwrap()).unwrap();
            }
        });
        let mut client = GnomeIpcClient::new();
        client
            .connect(
                UnixTransport::new(client_sock),
                &MockPeerVerifier { reported_uid: 1000 },
                1000,
            )
            .expect("connect");
        // Ends with the client's socket: no join needed.
        drop(thread);
        Self { model, client }
    }

    /// The model the test edits between reads.
    pub fn handle(&self) -> Handle {
        Arc::clone(&self.model)
    }
}

fn active(model: &Model) -> u32 {
    if model.answer_with_wrong_active {
        u32::try_from(model.workspaces.len()).unwrap()
    } else {
        model.active
    }
}

fn listed(model: &Model) -> Vec<GnomeWorkspaceDto> {
    model
        .workspaces
        .iter()
        .enumerate()
        .map(|(index, name)| GnomeWorkspaceDto {
            index: u32::try_from(index).unwrap(),
            name: name.clone(),
        })
        .collect()
}
