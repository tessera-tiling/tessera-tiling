// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend_bridge::{CommandKind, WindowStateAction, WireRect};
use tessera_backend_gnome::protocol::*;

#[test]
fn gnome_command_kind_maps_exhaustively() {
    let frame = WireRect::new(0, 0, 100, 100);
    let cases: [(GnomeCommand, Option<CommandKind>); 9] = [
        (GnomeCommand::RequestWorkspaces { epoch: 1 }, None),
        (
            GnomeCommand::RequestInspection {
                epoch: 1,
                page_index: 0,
                include_titles: false,
            },
            None,
        ),
        (
            GnomeCommand::Handshake(HandshakePayload {
                protocol_version: PROTOCOL_VERSION,
                extension_uuid: EXTENSION_UUID.to_string(),
                session_epoch: 1,
                session_token: None,
                role: None,
                supported_operations: vec![],
            }),
            None,
        ),
        (
            GnomeCommand::RequestSnapshotPage {
                epoch: 1,
                page_index: 0,
                include_titles: false,
                include_workspace_spans: false,
                include_workspace_keys: true,
            },
            Some(CommandKind::RequestSnapshotPage),
        ),
        (
            GnomeCommand::MoveResizeWindow {
                epoch: 1,
                operation_id: 1,
                window_id: 1,
                frame,
            },
            Some(CommandKind::MoveResizeWindow),
        ),
        (
            GnomeCommand::SetWindowState {
                epoch: 1,
                operation_id: 1,
                window_id: 1,
                action: WindowStateAction::Maximize,
            },
            Some(CommandKind::SetWindowState),
        ),
        (
            GnomeCommand::FocusWindow {
                epoch: 1,
                operation_id: 1,
                window_id: 1,
            },
            Some(CommandKind::FocusWindow),
        ),
        (
            GnomeCommand::ActivateWorkspace {
                epoch: 1,
                operation_id: 1,
                workspace_id: 1,
            },
            Some(CommandKind::ActivateWorkspace),
        ),
        (
            GnomeCommand::MoveWindowToWorkspace {
                epoch: 1,
                operation_id: 1,
                window_id: 1,
                workspace_id: 1,
            },
            Some(CommandKind::MoveWindowToWorkspace),
        ),
    ];

    for (cmd, expected_kind) in cases {
        assert_eq!(cmd.kind(), expected_kind);
        if let Some(kind) = expected_kind {
            let json = serde_json::to_value(&cmd).expect("serializes");
            assert_eq!(json["op"].as_str().expect("op string"), kind.wire_name());
        }
    }
}

#[test]
fn a_frame_carries_the_token_beside_op_and_payload_and_reads_back() {
    let command = GnomeCommand::RequestSnapshotPage {
        epoch: 4,
        page_index: 1,
        include_titles: true,
        include_workspace_spans: false,
        include_workspace_keys: true,
    };
    let frame = command.to_frame(Some("abc")).unwrap();
    let wire: serde_json::Value = serde_json::from_slice(&frame).unwrap();
    assert_eq!(wire["op"], "request_snapshot_page");
    assert_eq!(wire["token"], "abc");
    assert_eq!(wire["payload"]["include_titles"], true);
    assert_eq!(
        GnomeCommand::from_frame(&frame).unwrap(),
        (command.clone(), Some("abc".to_owned()))
    );
    // Without a token (the handshake) the frame has none, and a bare command still parses.
    let bare = command.to_frame(None).unwrap();
    assert!(
        serde_json::from_slice::<serde_json::Value>(&bare)
            .unwrap()
            .get("token")
            .is_none()
    );
    assert_eq!(GnomeCommand::from_frame(&bare).unwrap(), (command, None));
    // The token is not a way to smuggle other fields: unknown ones are still refused.
    let extra = br#"{"op":"request_workspaces","payload":{"epoch":1,"x":1},"token":"t"}"#;
    assert!(GnomeCommand::from_frame(extra).is_err());
}
