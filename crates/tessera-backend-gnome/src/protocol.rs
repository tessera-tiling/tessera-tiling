// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol data transfer objects for the versioned GNOME Shell IPC.
//!
//! Every command belongs to a closed enum. No arbitrary string or JS evaluation is permitted.
//!
//! The handshake is strict. In every other frame of the extension a field that this build does not
//! know is ignored, so an extension of a later release is served without it.

use crate::hotkeys::{GnomeHotkeyDto, GnomeHotkeysRegistered, GnomeHotkeysReleased};
use crate::indicator::{IndicatorPublished, IndicatorRemoved};
use serde::{Deserialize, Serialize};
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::{EventEffect, SequencedEvent};
pub use tessera_backend_bridge::CommandKind;
pub use tessera_backend_bridge::{Observation, OperationReply, WindowStateAction};
use tessera_backend_bridge::{WindowStateDto, WireParent, WireRect, WireScale, WireWindowType};
use tessera_core::model::WindowRole;

mod events;
mod policy;
pub use events::*;
pub use policy::*;

/// Wire protocol version of the GNOME Shell extension IPC.
///
/// Version 9: an output carries `identity`, the monitor behind the port. It is optional.
///
/// Version 8: `fixed_size` is `null` when the Shell did not read it, like every other state fact.
///
/// Version 7: every output carries `size_mm`, Mutter's millimetres or `null`.
///
/// Version 6: every window state fact is always present and `null` when the Shell did not read
/// it; snapshot and inspection windows carry `parent` ([`WireParent`]) instead of a `transient`
/// boolean.
///
/// Version 5: geometry signals carry absolute monotonic timestamps instead of elapsed time.
///
/// Version 4: the extension admits one controller at a time, bound by a per-session token
/// issued in the handshake ack and carried by every later request (`token` next to `op`);
/// window titles travel only when the request asks for them (`include_titles`). Reads added later
/// (workspaces, inspection, pointer) change no existing frame, so they do not move the version: an
/// extension without one never announces its operation and the adapter never offers it.
pub const PROTOCOL_VERSION: u32 = 9;

/// The versions an extension may speak. An update of Tessera does not update the extension the
/// user installed, so every released version stays here until its messages can no longer be served
/// safely. A version leaves this list only with a change that is not optional on the wire.
pub const ACCEPTED_PROTOCOL_VERSIONS: [u32; 2] = [8, PROTOCOL_VERSION];

/// The handshake refusal reason of an extension that already has a controller.
pub const REASON_CONTROLLER_BUSY: &str = "Controller already attached";

/// The refusal reason of a request whose session token is missing or wrong.
pub const REASON_INVALID_TOKEN: &str = "Invalid session token";

/// The handshake refusal reason of a peer whose `/proc/<pid>/exe` is not an admitted Tessera
/// executable.
pub const REASON_FOREIGN_PEER: &str = "Peer is not the Tessera executable";

/// The refusal reason of a read-only observer connection that asks for anything but a read.
pub const REASON_OBSERVER_READ_ONLY: &str = "Observer is read-only";

/// The handshake refusal reason of a hello that names a role the extension does not know.
pub const REASON_UNKNOWN_ROLE: &str = "Unknown role";

/// The refusal reason of a request that arrives before its connection's handshake.
pub const REASON_HANDSHAKE_REQUIRED: &str = "Handshake required";

/// The reasons `extension.js` gives for a refusal it can name besides the ones above. The client
/// matches them exactly, never by substring; any other reason stays
/// `DiagnosticCode::RequestFailed`.
pub const REASON_EXTENSION_DISABLED: &str = "Extension disabled";
pub const REASON_STALE_EPOCH: &str = "Stale epoch";
pub const REASON_WINDOW_NOT_FOUND: &str = "Window not found";
pub const REASON_WORKSPACE_NOT_FOUND: &str = "Workspace not found";
/// Refusals of the hotkey and indicator requests the extension words itself.
pub const REASON_HOTKEYS_MALFORMED: &str = "Malformed hotkeys";
pub const REASON_HOTKEYS_UNAVAILABLE: &str = "Hotkeys unavailable";
pub const REASON_INDICATOR_UNAVAILABLE: &str = "Indicator unavailable";
pub const REASON_INDICATOR_MALFORMED: &str = "Malformed indicator";
pub const REASON_INDICATOR_FAILED: &str = "Indicator failed";
/// The refusal reason of a pointer read the Shell could not answer with a point.
pub const REASON_POINTER_UNAVAILABLE: &str = "Pointer unavailable";

/// The commands a read-only observer connection may send: the reads of the inventory, the
/// workspaces and the window metadata. Everything else is refused with
/// [`REASON_OBSERVER_READ_ONLY`].
pub const OBSERVER_COMMANDS: [&str; 3] = [
    "request_snapshot_page",
    "request_workspaces",
    "request_inspection",
];

/// The operations the extension announces to an observer: the reads, never a mutation or a grab.
pub const OBSERVER_OPERATIONS: [BackendOperation; 10] = [
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowFocusRead,
    BackendOperation::WorkspaceEnumerate,
    BackendOperation::WorkspaceObserve,
    BackendOperation::WindowInspect,
    BackendOperation::OutputEnumerate,
    BackendOperation::OutputGeometryRead,
    BackendOperation::OutputObserve,
];

/// Concurrent peers the extension tracks; beyond it the oldest peer that has not handshaken makes room.
pub const MAX_CONNECTIONS: usize = 8;
/// Seconds from accept to a completed handshake before the extension drops the peer.
pub const HANDSHAKE_DEADLINE_S: u32 = 8;
/// Seconds a handshaken peer may stay silent: the protocol has no keepalive, so a daemon that only
/// listens is dropped too and the connector redials under a new epoch.
pub const IDLE_DEADLINE_S: u32 = 600;

/// The extension metadata identifier.
pub const EXTENSION_UUID: &str = "tessera-integration@tesseratiling.app";

/// Handshake message exchanged when the connection opens. The client proposes session epoch;
/// the extension echoes it in its acknowledgement and binds every event to that value.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandshakePayload {
    pub protocol_version: u32,
    pub extension_uuid: String,
    pub session_epoch: u64,
    /// Issued by the extension in its ack, absent in the daemon's hello: every request after the
    /// handshake must carry it, or the extension refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_token: Option<String>,
    /// The role the daemon asks for in its hello; absent is the controller. An observer is a
    /// read-only connection outside the controller slot and the token (snapshots, workspaces,
    /// inspections only); the extension refuses every other operation on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<HandshakeRole>,
    pub supported_operations: Vec<String>,
}

/// The non-default roles of a connection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandshakeRole {
    Observer,
}

/// Closed enum of commands supported by the GNOME Shell integration.
///
/// Eval, arbitrary strings, shell commands, and filesystem paths are strictly excluded.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    tag = "op",
    content = "payload",
    rename_all = "snake_case"
)]
pub enum GnomeCommand {
    Handshake(HandshakePayload),
    /// Reads one page of the managed windows. `include_titles` is the daemon asking for window
    /// titles; without it the extension sends `null` titles. `include_workspace_spans` asks for
    /// `spans_workspaces` of each output, and `include_workspace_keys` for `workspace_keys`; an
    /// older extension ignores both.
    RequestSnapshotPage {
        epoch: u64,
        page_index: usize,
        #[serde(default)]
        include_titles: bool,
        #[serde(default)]
        include_workspace_spans: bool,
        #[serde(default)]
        include_workspace_keys: bool,
    },
    MoveResizeWindow {
        epoch: u64,
        operation_id: u64,
        window_id: u64,
        frame: WireRect,
    },
    SetWindowState {
        epoch: u64,
        operation_id: u64,
        window_id: u64,
        action: WindowStateAction,
    },
    FocusWindow {
        epoch: u64,
        operation_id: u64,
        window_id: u64,
    },
    ActivateWorkspace {
        epoch: u64,
        operation_id: u64,
        workspace_id: u32,
    },
    MoveWindowToWorkspace {
        epoch: u64,
        operation_id: u64,
        window_id: u64,
        workspace_id: u32,
    },
    /// Reads the workspaces (index and name of each, the active one). Answered by
    /// [`GnomeResponse::Workspaces`]; serves `workspace_enumerate` and `workspace_observe`.
    RequestWorkspaces {
        epoch: u64,
    },
    /// Reads one page of the full window list (every client, tileable or not, with type, pid
    /// and class) plus, on page 0, the monitors and workspaces. Answered by
    /// [`GnomeResponse::Inspection`]; serves `window_inspect`.
    RequestInspection {
        epoch: u64,
        page_index: usize,
        #[serde(default)]
        include_titles: bool,
    },
    /// Reads where the pointer is (`global.get_pointer()`). Answered by
    /// [`GnomeResponse::Pointer`], or by a [`REASON_POINTER_UNAVAILABLE`] refusal when the Shell
    /// cannot tell; serves `pointer_read`.
    RequestPointer {
        epoch: u64,
    },
    /// Replaces the accelerators this connection has grabbed with `hotkeys`. Answered by
    /// [`GnomeResponse::HotkeysRegistered`]; serves `global_hotkey_register`.
    RegisterHotkeys {
        epoch: u64,
        operation_id: u64,
        hotkeys: Vec<GnomeHotkeyDto>,
    },
    /// Lets go of every accelerator this connection has grabbed. Answered by
    /// [`GnomeResponse::HotkeysReleased`]; serves `global_hotkey_unregister`.
    UnregisterHotkeys {
        epoch: u64,
        operation_id: u64,
    },
    /// Draws the panel indicator, or redraws it. Answered by
    /// [`GnomeResponse::IndicatorPublished`]; announced as `indicator_publish`.
    #[serde(rename = "indicator_publish")]
    PublishIndicator {
        epoch: u64,
        operation_id: u64,
        /// The opaque JSON the UI service composed; only its `seq` is read here.
        indicator: serde_json::Value,
    },
    /// Takes the panel indicator away. Answered by [`GnomeResponse::IndicatorRemoved`].
    #[serde(rename = "indicator_remove")]
    RemoveIndicator {
        epoch: u64,
        operation_id: u64,
    },
}

impl GnomeCommand {
    /// The command as one wire frame: the JSON of the command with the session `token` beside
    /// `op` and `payload` (a handshake carries none).
    pub fn to_frame(&self, token: Option<&str>) -> Result<Vec<u8>, serde_json::Error> {
        let mut value = serde_json::to_value(self)?;
        if let (Some(token), Some(map)) = (token, value.as_object_mut()) {
            map.insert("token".to_owned(), token.into());
        }
        serde_json::to_vec(&value)
    }

    /// Reads a wire frame back into the command and its session token, if it carried one.
    pub fn from_frame(frame: &[u8]) -> Result<(Self, Option<String>), serde_json::Error> {
        let mut value: serde_json::Value = serde_json::from_slice(frame)?;
        let token = value
            .as_object_mut()
            .and_then(|map| map.remove("token"))
            .and_then(|token| token.as_str().map(str::to_owned));
        Ok((serde_json::from_value(value)?, token))
    }

    /// Maps each dispatched command variant to its [`CommandKind`].
    ///
    /// Returns `None` for [`GnomeCommand::Handshake`], which is the connection handshake
    /// rather than a dispatched compositor operation.
    pub const fn kind(&self) -> Option<CommandKind> {
        match self {
            // The reads below are GNOME-specific: they are not kinds of the shared bridge
            // (`CommandKind::ALL` is what the KWin script announces), so they have none.
            Self::Handshake(_)
            | Self::RequestWorkspaces { .. }
            | Self::RegisterHotkeys { .. }
            | Self::UnregisterHotkeys { .. }
            | Self::PublishIndicator { .. }
            | Self::RemoveIndicator { .. }
            | Self::RequestPointer { .. }
            | Self::RequestInspection { .. } => None,
            Self::RequestSnapshotPage { .. } => Some(CommandKind::RequestSnapshotPage),
            Self::MoveResizeWindow { .. } => Some(CommandKind::MoveResizeWindow),
            Self::SetWindowState { .. } => Some(CommandKind::SetWindowState),
            Self::FocusWindow { .. } => Some(CommandKind::FocusWindow),
            Self::ActivateWorkspace { .. } => Some(CommandKind::ActivateWorkspace),
            Self::MoveWindowToWorkspace { .. } => Some(CommandKind::MoveWindowToWorkspace),
        }
    }
}

/// A paginated slice of windows reported by the GNOME Shell extension.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeSnapshotPage {
    pub epoch: u64,
    pub page_index: usize,
    pub total_pages: usize,
    pub windows: Vec<GnomeWindowDto>,
    pub outputs: Vec<GnomeOutputDto>,
    pub active_workspace: u32,
    pub workspaces_count: u32,
    /// What tells each workspace from the others while they exist, in order. Absent from an older
    /// extension: a moved workspace then goes unnoticed.
    #[serde(default)]
    pub workspace_keys: Vec<String>,
    pub focused_window: Option<u64>,
}

/// Where the pointer is, in the Shell's global coordinates: the space the monitors' geometry uses,
/// so no translation stands between this point and an output's frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomePointerPage {
    pub epoch: u64,
    pub x: i32,
    pub y: i32,
}

/// One workspace as the extension lists it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeWorkspaceDto {
    pub index: u32,
    /// The name the Shell shows; `None` when it reports none.
    #[serde(default)]
    pub name: Option<String>,
}

/// The current workspaces and active workspace.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeWorkspacesPage {
    pub epoch: u64,
    pub active: u32,
    pub workspaces: Vec<GnomeWorkspaceDto>,
}

/// One client window of an inspection: unlike the snapshot's, it is listed whatever its type.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeInspectedWindowDto {
    pub id: u64,
    pub frame: WireRect,
    pub workspace: Option<u32>,
    pub state: WindowStateDto,
    pub title: Option<String>,
    pub wm_class: Option<String>,
    pub wm_instance: Option<String>,
    pub window_type: WireWindowType,
    /// `Meta.Window.get_transient_for()`.
    pub parent: WireParent,
    /// The process that owns the window; `None` when the Shell reports none.
    #[serde(default)]
    pub pid: Option<u32>,
}

/// One page of an inspection. Page 0 also carries the monitors, the workspaces and the shell.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeInspectionPage {
    pub epoch: u64,
    pub page_index: usize,
    pub total_pages: usize,
    pub windows: Vec<GnomeInspectedWindowDto>,
    #[serde(default)]
    pub outputs: Vec<GnomeOutputDto>,
    #[serde(default)]
    pub workspaces: Vec<GnomeWorkspaceDto>,
    pub active_workspace: u32,
    pub focused_window: Option<u64>,
    /// `GNOME Shell <version>`, as the Shell reports it.
    #[serde(default)]
    pub shell: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeWindowDto {
    pub id: u64,
    pub frame: WireRect,
    pub client_rect: Option<WireRect>,
    pub workspace: Option<u32>,
    pub state: WindowStateDto,
    pub title: Option<String>,
    pub app_id: Option<String>,
    /// `Meta.Window.get_transient_for()`.
    pub parent: WireParent,
    #[serde(default)]
    pub output: Option<String>,
    /// The process that owns the window; `None` when the Shell reports none.
    #[serde(default)]
    pub pid: Option<u32>,
    /// The smallest frame of the window, from `Meta.Window.get_min_size`, `[width, height]`.
    #[serde(default)]
    pub min_size: Option<[u32; 2]>,
    /// The largest frame of the window; a zero axis is unlimited.
    #[serde(default)]
    pub max_size: Option<[u32; 2]>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GnomeOutputDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<[String; 3]>,
    pub connector: String,
    pub geometry: WireRect,
    pub work_area: WireRect,
    /// `Meta.Display.get_monitor_scale`, as Mutter reports it.
    pub scale: WireScale,
    pub primary: bool,
    /// Whether this output shows the same windows on every workspace; an older extension does not
    /// say, and then no output does.
    #[serde(default)]
    pub spans_workspaces: bool,
    /// `width-mm`, `height-mm` of Mutter's `DisplayConfig.GetCurrentState`, `[width, height]`;
    /// `None` when Mutter reported none.
    #[serde(default)]
    pub size_mm: Option<[u32; 2]>,
}

/// Generic response from the extension.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum GnomeResponse {
    HandshakeAck(HandshakePayload),
    Workspaces(GnomeWorkspacesPage),
    Pointer(GnomePointerPage),
    Inspection(GnomeInspectionPage),
    HotkeysRegistered(GnomeHotkeysRegistered),
    HotkeysReleased(GnomeHotkeysReleased),
    IndicatorPublished(IndicatorPublished),
    IndicatorRemoved(IndicatorRemoved),
    SnapshotPage(GnomeSnapshotPage),
    OperationOutcome(OperationReply),
    Refused {
        reason: String,
        #[serde(default)]
        protocol_version: Option<u32>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hello_has_no_token_and_an_ack_carries_it() {
        let hello = HandshakePayload {
            protocol_version: PROTOCOL_VERSION,
            extension_uuid: EXTENSION_UUID.to_owned(),
            session_epoch: 1,
            session_token: None,
            role: None,
            supported_operations: vec![],
        };
        assert!(
            serde_json::to_value(&hello)
                .unwrap()
                .get("session_token")
                .is_none()
        );
        let ack: HandshakePayload = serde_json::from_str(
            r#"{"protocol_version":5,"extension_uuid":"u","session_epoch":2,
                "session_token":"00ff","supported_operations":[]}"#,
        )
        .unwrap();
        assert_eq!(ack.session_token.as_deref(), Some("00ff"));
        // An ack of the previous protocol has no token: it decodes as none, and the client refuses it.
        let old: HandshakePayload = serde_json::from_str(
            r#"{"protocol_version":3,"extension_uuid":"u","session_epoch":2,"supported_operations":[]}"#,
        )
        .unwrap();
        assert_eq!(old.session_token, None);
    }

    #[test]
    fn a_workspaces_reply_and_event_decode_to_their_typed_forms() {
        let reply: GnomeResponse = serde_json::from_str(
            r#"{"type":"workspaces","payload":{"epoch":4,"active":1,
                "workspaces":[{"index":0,"name":"Work"},{"index":1}]}}"#,
        )
        .unwrap();
        let GnomeResponse::Workspaces(page) = reply else {
            panic!("not a workspaces reply");
        };
        assert_eq!(page.active, 1);
        assert_eq!(page.workspaces[0].name.as_deref(), Some("Work"));
        assert_eq!(page.workspaces[1].name, None);

        let event: GnomeEvent = serde_json::from_str(
            r#"{"event":"workspaces_changed","payload":{"seq":3,"epoch":4,"active_workspace":2}}"#,
        )
        .unwrap();
        assert_eq!((event.seq(), event.epoch()), (3, 4));
    }

    #[test]
    fn policy_js_carries_the_policy_rust_owns() {
        let shipped = include_str!("../extension/policy.js");
        let start = shipped
            .find("export const POLICY = ")
            .expect("policy.js declares POLICY");
        let end = shipped
            .find("\n// END GENERATED POLICY")
            .expect("policy.js closes the generated block");
        assert_eq!(
            &shipped[start..end],
            extension_policy_module(),
            "regenerate the block: cargo test -p tessera-backend-gnome --test gnome_behavior -- --ignored --nocapture print_extension_policy"
        );
    }

    #[test]
    fn snapshot_window_types_follow_core_tileability() {
        assert_eq!(
            extension_policy()["snapshot_window_types"],
            serde_json::json!(["normal"])
        );
    }

    #[test]
    fn gnome_dialog_types_map_to_core_floating_roles() {
        assert_eq!(
            WireWindowType::Dialog.core_role(),
            Some(tessera_core::model::WindowRole::Dialog)
        );
        assert_eq!(
            WireWindowType::ModalDialog.core_role(),
            Some(tessera_core::model::WindowRole::Modal)
        );
    }

    #[test]
    fn the_observer_role_is_on_the_wire_only_when_asked_for() {
        let hello = |role| {
            serde_json::to_value(HandshakePayload {
                protocol_version: PROTOCOL_VERSION,
                extension_uuid: EXTENSION_UUID.to_string(),
                session_epoch: 1,
                session_token: None,
                role,
                supported_operations: vec![],
            })
            .unwrap()
        };
        assert_eq!(hello(Some(HandshakeRole::Observer))["role"], "observer");
        assert!(
            hello(None).get("role").is_none(),
            "the controller's hello is unchanged"
        );
        // An ack without a role or token still decodes (an observer's ack carries no token).
        let ack: HandshakePayload = serde_json::from_str(
            r#"{"protocol_version":5,"extension_uuid":"u","session_epoch":2,"supported_operations":[]}"#,
        )
        .unwrap();
        assert_eq!((ack.role, ack.session_token), (None, None));
    }

    #[test]
    fn extension_policy_canonicalizes_non_text_key_aliases() {
        let policy = extension_policy();
        let hotkeys = &policy["hotkeys"];
        assert_eq!(hotkeys["key_names"]["next"], "page_down");
        assert_eq!(hotkeys["key_names"]["prior"], "page_up");

        let non_text_keysyms: Vec<_> = hotkeys["non_text_keysyms"]
            .as_array()
            .expect("GNOME hotkey policy has a non-text keysym list")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert!(non_text_keysyms.contains(&"page_down"));
        assert!(non_text_keysyms.contains(&"page_up"));
        assert!(!non_text_keysyms.contains(&"next"));
        assert!(!non_text_keysyms.contains(&"prior"));
    }
}
