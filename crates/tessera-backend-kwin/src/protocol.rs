// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol data transfer objects for the versioned KWin Wayland script IPC.
//!
//! Every command belongs to a closed enum. No arbitrary string or JS evaluation is permitted.

use serde::{Deserialize, Serialize};
use tessera_backend::timing::{HELLO_BACKOFF_MAX, HELLO_BACKOFF_MIN, SESSION_LIVENESS};
use tessera_backend::{EventEffect, SequencedEvent};
pub use tessera_backend_bridge::CommandKind;
pub use tessera_backend_bridge::{
    Observation, OperationReply, WindowStateAction, WindowStateDto, WireParent, WireRect,
};
use tessera_backend_bridge::{WireScale, WireWindowType};
use tessera_core::WorkspaceId;

/// Wire protocol version of the KWin script IPC. The script sends it as a JSON
/// number, never as a string.
///
/// Version 8: an output may carry `identity`, the texts of its monitor. This build ignores it.
///
/// Version 7: `fixed_size` and `sticky` are `null` when KWin did not expose them.
///
/// Version 6: every window state fact is always present and `null` when the script did not read
/// it; snapshot windows carry `parent` ([`WireParent`], from `Window.transientFor`).
pub const PROTOCOL_VERSION: u32 = 8;

/// The versions a script may speak. An update of Tessera does not update the script the user
/// installed, so every released version stays here until its messages can no longer be served
/// safely. A version leaves this list only with a change that is not optional on the wire.
pub const ACCEPTED_PROTOCOL_VERSIONS: [u32; 2] = [7, PROTOCOL_VERSION];

/// The KWin script metadata identifier.
pub const SCRIPT_PLUGIN_ID: &str = "tessera-kwin-wayland";

/// Well-known name the daemon owns on the session bus.
pub const BUS_NAME: &str = "app.tesseratiling.Tessera.KWin";

/// The compositor's well-known bus name: the owner of it is the only peer the service serves.
pub use crate::origin::KWIN_NAME;

/// The interactive window query KWin serves on its own bus name.
/// <https://invent.kde.org/plasma/kwin/-/blob/master/src/dbusinterface.cpp> (`queryWindowInfo`
/// starts KWin's click selector; the reply is delayed until a click or Escape).
pub const KWIN_PATH: &str = "/KWin";

/// D-Bus interface name of the service (`Hello`, `Poll`, `Push`).
pub const INTERFACE: &str = "app.tesseratiling.Tessera.KWin1";

/// Object path of the service. Its interface is `app.tesseratiling.Tessera.KWin1` with
/// the methods `Hello`, `Poll` and `Push`, each taking and returning one JSON
/// string.
pub const OBJECT_PATH: &str = "/app/tesseratiling/Tessera/KWin";

/// `Denied` reason of a move/resize of a full-screen window (KWin v6.8.2 `xdgshellwindow.cpp:424`
/// `isMovable`, `:455` `isResizable`; `x11window.cpp:3313`, `:3356`).
pub const DENIED_FULLSCREEN: &str = "window_fullscreen";

/// How long the daemon waits on a silent session before it drops it; the script watches for the
/// same window, so both sides read this one value.
pub const LIVENESS_MS: u64 = SESSION_LIVENESS.as_millis() as u64;

/// Wire values derived from the shared core Hello retry policy.
pub const HELLO_BACKOFF_MIN_MS: u32 = HELLO_BACKOFF_MIN.as_millis() as u32;
pub const HELLO_BACKOFF_MAX_MS: u32 = HELLO_BACKOFF_MAX.as_millis() as u32;

/// `Denied` reason of a request to remove the border of a window that draws its own title bar
/// (`main.js`: `hasDecoration` is false while `noBorder` is too).
pub const DENIED_CLIENT_SIDE: &str = "client side decorated";

/// `Denied` reason of a move/resize of a window the compositor marks fixed (`main.js` `'window is fixed'`).
pub const DENIED_WINDOW_FIXED: &str = "window is fixed";

/// `Denied` reason of a command naming a window the script does not know (`main.js` `'unknown window'`).
pub const DENIED_UNKNOWN_WINDOW: &str = "unknown window";

/// `Denied` reason of a command naming a desktop the script does not know (`main.js` `'unknown workspace'`).
pub const DENIED_UNKNOWN_WORKSPACE: &str = "unknown workspace";

/// The app's 0-based workspace for a desktop number of the script (1-based); `None` for `0`,
/// which names no desktop. The one place the two numberings meet when decoding.
pub(crate) fn workspace_from_wire(wire: u32) -> Option<WorkspaceId> {
    wire.checked_sub(1).map(WorkspaceId::new)
}

/// The script's desktop number (1-based) for the app's workspace. Saturates: a number no
/// desktop has is refused by the script as an unknown workspace, as any other out-of-range one.
pub(crate) fn workspace_to_wire(workspace: WorkspaceId) -> u32 {
    workspace.raw().saturating_add(1)
}

/// An observation of the script in the app's workspace numbering. Desktop `0` names no desktop:
/// it becomes a number no workspace has, so it confirms nothing.
pub(crate) fn observation_from_wire(observed: Observation) -> Observation {
    let core = |wire: u32| workspace_from_wire(wire).map_or(u32::MAX, WorkspaceId::raw);
    match observed {
        Observation::Workspace { workspace_id } => Observation::Workspace {
            workspace_id: core(workspace_id),
        },
        Observation::WindowWorkspaces { workspace_ids } => Observation::WindowWorkspaces {
            workspace_ids: workspace_ids.into_iter().map(core).collect(),
        },
        other => other,
    }
}

/// First call of the script (`Hello`): what it speaks and what it can do.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloRequest {
    pub protocol_version: u32,
    pub script_plugin_id: String,
    pub supported_operations: Vec<String>,
}

/// The daemon's answer to an accepted `Hello`: the version it speaks and the
/// session epoch the script stamps on every later frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloAck {
    pub protocol_version: u32,
    pub session_epoch: u64,
}

/// Argument of `Poll`: the epoch the script learned from `Hello`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PollRequest {
    pub epoch: u64,
}

/// Closed enum of commands supported by the KWin integration.
///
/// Eval, arbitrary strings, shell commands, and filesystem paths are strictly excluded.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    tag = "op",
    content = "payload",
    rename_all = "snake_case"
)]
pub enum KWinCommand {
    // `Hello` is a method of the service, not a command.
    /// `include_workspace_keys` asks for `workspace_keys`; an older script ignores it.
    RequestSnapshotPage {
        epoch: u64,
        page_index: usize,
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
    /// Removes (`hidden`) or gives back the border of a window; read back as
    /// `Observation::Decoration`.
    SetWindowDecoration {
        epoch: u64,
        operation_id: u64,
        window_id: u64,
        hidden: bool,
    },
    /// Grabs every shortcut of `hotkeys`, replacing the set a former call grabbed.
    RegisterHotkeys {
        epoch: u64,
        operation_id: u64,
        hotkeys: Vec<WireHotkey>,
    },
    /// Lets go of every shortcut `RegisterHotkeys` grabbed.
    UnregisterHotkeys { epoch: u64, operation_id: u64 },
}

/// One shortcut the script is asked to grab: `id` names it in `HotkeyTriggered`, `sequence` is
/// the Qt key sequence (`Ctrl+Alt+K`) KWin's `registerShortcut` takes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireHotkey {
    pub id: u32,
    pub sequence: String,
}

/// The wire name of `RegisterHotkeys`.
pub const REGISTER_HOTKEYS: &str = "register_hotkeys";
/// The wire name of `UnregisterHotkeys`.
pub const UNREGISTER_HOTKEYS: &str = "unregister_hotkeys";

impl KWinCommand {
    /// The bridge command this is; `None` for the shortcut commands, which only the KWin script
    /// serves and so are not in the shared [`CommandKind`] list.
    pub const fn kind(&self) -> Option<CommandKind> {
        Some(match self {
            Self::RequestSnapshotPage { .. } => CommandKind::RequestSnapshotPage,
            Self::MoveResizeWindow { .. } => CommandKind::MoveResizeWindow,
            Self::SetWindowState { .. } => CommandKind::SetWindowState,
            Self::FocusWindow { .. } => CommandKind::FocusWindow,
            Self::ActivateWorkspace { .. } => CommandKind::ActivateWorkspace,
            Self::MoveWindowToWorkspace { .. } => CommandKind::MoveWindowToWorkspace,
            Self::SetWindowDecoration { .. } => CommandKind::SetWindowDecoration,
            Self::RegisterHotkeys { .. } | Self::UnregisterHotkeys { .. } => return None,
        })
    }
}

/// A point as it crosses the script IPC, in the coordinates the outputs' geometry uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WirePoint {
    pub x: i32,
    pub y: i32,
}

/// A paginated slice of windows reported by the KWin script.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct KWinSnapshotPage {
    pub epoch: u64,
    pub page_index: usize,
    pub total_pages: usize,
    pub windows: Vec<KWinWindowDto>,
    pub outputs: Vec<KWinOutputDto>,
    pub active_workspace: u32,
    pub workspaces_count: u32,
    /// What tells each workspace from the others while they exist, in order. Absent from an older
    /// script: a moved workspace then goes unnoticed.
    #[serde(default)]
    pub workspace_keys: Vec<String>,
    pub focused_window: Option<u64>,
    /// `workspace.cursorPos` when the script read it, on the first page only. Absent when KWin
    /// gave no usable position: the pointer read then reports unavailable, never a made-up point.
    #[serde(default)]
    pub pointer: Option<WirePoint>,
}

/// Answer of the read-only `Inspect` method: the pages of the daemon's latest complete snapshot,
/// or that it has none (no script session, or none read since it opened).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum KWinInspectReply {
    Pages(Vec<KWinSnapshotPage>),
    NoSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct KWinWindowDto {
    pub id: u64,
    pub window_type: WireWindowType,
    pub frame: Option<WireRect>,
    pub client_rect: Option<WireRect>,
    /// The 1-based desktops the window is on; empty for a window on every desktop.
    pub workspaces: Vec<u32>,
    pub state: WindowStateDto,
    pub title: Option<String>,
    pub app_id: Option<String>,
    /// `Window.transientFor`.
    pub parent: WireParent,
    #[serde(default)]
    pub output: Option<u64>,
    /// The owning process (`Window.pid`); absent when KWin reports none.
    #[serde(default)]
    pub pid: Option<u32>,
    /// The smallest client size the window accepts (`Window.minSize`), `[width, height]`; absent
    /// when KWin reports none (a zero size).
    #[serde(default)]
    pub min_size: Option<[u32; 2]>,
    /// The largest client size the window accepts (`Window.maxSize`); a zero axis is unlimited.
    #[serde(default)]
    pub max_size: Option<[u32; 2]>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct KWinOutputDto {
    pub id: u64,
    pub name: String,
    pub geometry: Option<WireRect>,
    pub work_area: Option<WireRect>,
    /// `Output.devicePixelRatio`, as KWin reports it; absent when KWin reports none.
    #[serde(default)]
    pub scale: Option<WireScale>,
    pub primary: bool,
}

/// Generic response from the script.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum KWinResponse {
    SnapshotPage(KWinSnapshotPage),
    OperationOutcome(OperationReply),
    Refused {
        reason: String,
    },
    /// The shortcuts `register_hotkeys` grabbed, by the id it was given.
    HotkeysRegistered {
        operation_id: u64,
        registered: Vec<u32>,
    },
    /// What `unregister_hotkeys` let go of: how many grabs.
    HotkeysReleased {
        operation_id: u64,
        released: u32,
    },
}

/// What the script hands to the daemon with `Push`: the answer to a command it
/// polled, or an event.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "frame", rename_all = "snake_case")]
pub enum KWinPush {
    /// `epoch` is the one the script learned from `Hello`.
    Response {
        epoch: u64,
        response: KWinResponse,
    },
    Event(KWinEvent),
}

/// The daemon's answer to `Hello`, `Poll` and `Push`. Refusals travel in-band:
/// KWin's `callDBus` runs the script's callback only for a successful reply, so
/// a D-Bus error would leave the script unable to react.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    tag = "type",
    content = "payload",
    rename_all = "snake_case"
)]
pub enum KWinReply {
    /// Answer to `Hello`.
    HelloAck(HelloAck),
    /// Answer to `Poll`: run this command, then `Push` its response.
    Command(KWinCommand),
    /// Answer to `Poll`: no command within the poll window; poll again.
    Idle,
    /// Answer to `Push`: the frame was taken.
    Accepted,
    /// The frame or the session is discarded; the script restarts with `Hello`.
    Refused { reason: String },
}

/// Asynchronous events emitted by the script to notify state changes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", content = "payload", rename_all = "snake_case")]
pub enum KWinEvent {
    WindowAppeared {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
    },
    WindowDisappeared {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
    },
    WindowFrameChanged {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        frame: Option<WireRect>,
    },
    WindowStateChanged {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        state: WindowStateDto,
    },
    ActiveWindowChanged {
        seq: u64,
        epoch: u64,
        window_id: Option<u64>,
        window_type: WireWindowType,
    },
    WorkspaceChanged {
        seq: u64,
        epoch: u64,
        workspace_id: u32,
    },
    OutputsChanged {
        seq: u64,
        epoch: u64,
    },
    /// The pointer moved onto a managed window other than the one it was over. Transient: it
    /// changes nothing in the inventory.
    PointerEntered {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
    },
    WindowResizeStarted {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        frame: Option<WireRect>,
    },
    WindowResizeFinished {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        frame: Option<WireRect>,
    },
    /// The user began moving a window with the pointer; `frame` is where it stands then.
    WindowDragStarted {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        frame: Option<WireRect>,
    },
    /// The user released a window moved with the pointer; `at` is the pointer then, when KWin
    /// gave a usable one.
    WindowDragFinished {
        seq: u64,
        epoch: u64,
        window_id: u64,
        window_type: WireWindowType,
        at: Option<WirePoint>,
    },
    /// A grabbed shortcut was pressed; `hotkey_id` is the id `register_hotkeys` gave it.
    HotkeyTriggered {
        seq: u64,
        epoch: u64,
        hotkey_id: u32,
    },
    SessionInvalidated {
        seq: u64,
        epoch: u64,
        reason: String,
    },
    /// The state a state command watches changed after the script answered it: what the
    /// script read then, for the daemon to judge. Never a verdict.
    OperationObserved {
        seq: u64,
        epoch: u64,
        operation_id: u64,
        observed: Observation,
    },
}

/// Whether the tiler manages a window of this type: core's verdict for its kind, so a dock, a
/// tooltip or a dialog never enters the snapshot or the events and nothing tiles it.
pub(crate) fn is_managed_window(window_type: WireWindowType) -> bool {
    use tessera_core::rules::{WindowTraits, managed_verdict};
    window_type
        .window_type()
        .kind()
        .is_some_and(|kind| managed_verdict(kind, WindowTraits::default()).is_managed())
}

impl KWinEvent {
    pub const fn seq(&self) -> u64 {
        match self {
            Self::WindowAppeared { seq, .. }
            | Self::WindowDisappeared { seq, .. }
            | Self::WindowFrameChanged { seq, .. }
            | Self::WindowStateChanged { seq, .. }
            | Self::ActiveWindowChanged { seq, .. }
            | Self::WorkspaceChanged { seq, .. }
            | Self::OutputsChanged { seq, .. }
            | Self::PointerEntered { seq, .. }
            | Self::WindowResizeStarted { seq, .. }
            | Self::WindowResizeFinished { seq, .. }
            | Self::WindowDragStarted { seq, .. }
            | Self::WindowDragFinished { seq, .. }
            | Self::HotkeyTriggered { seq, .. }
            | Self::SessionInvalidated { seq, .. }
            | Self::OperationObserved { seq, .. } => *seq,
        }
    }

    pub const fn epoch(&self) -> u64 {
        match self {
            Self::WindowAppeared { epoch, .. }
            | Self::WindowDisappeared { epoch, .. }
            | Self::WindowFrameChanged { epoch, .. }
            | Self::WindowStateChanged { epoch, .. }
            | Self::ActiveWindowChanged { epoch, .. }
            | Self::WorkspaceChanged { epoch, .. }
            | Self::OutputsChanged { epoch, .. }
            | Self::PointerEntered { epoch, .. }
            | Self::WindowResizeStarted { epoch, .. }
            | Self::WindowResizeFinished { epoch, .. }
            | Self::WindowDragStarted { epoch, .. }
            | Self::WindowDragFinished { epoch, .. }
            | Self::HotkeyTriggered { epoch, .. }
            | Self::SessionInvalidated { epoch, .. }
            | Self::OperationObserved { epoch, .. } => *epoch,
        }
    }
}

impl SequencedEvent for KWinEvent {
    fn command_only(&self) -> bool {
        matches!(self, Self::OperationObserved { .. })
    }

    fn seq(&self) -> u64 {
        KWinEvent::seq(self)
    }

    fn effect(&self) -> EventEffect {
        match self {
            Self::WindowFrameChanged {
                window_id, frame, ..
            } => EventEffect::Frame {
                window: *window_id,
                frame: frame.and_then(|frame| frame.to_rect()),
            },
            Self::WindowDisappeared { window_id, .. } => {
                EventEffect::Disappeared { window: *window_id }
            }
            Self::SessionInvalidated { .. } => EventEffect::Invalidated,
            _ => EventEffect::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_backend_bridge::WireOperationResult;

    #[test]
    fn a_null_frame_or_geometry_decodes_as_absent_not_as_an_error() {
        // The script sends `null` for a window or output it cannot read (main.js). The DTOs must
        // accept that as `None`; the client then skips the window and keeps the output untiled.
        let window: KWinWindowDto = serde_json::from_str(
            r#"{"id":7,"window_type":"normal","frame":null,"client_rect":null,"workspaces":[1],
                "state":{"iconic":false,"fullscreen":false,"modal":false,"sticky":false,"fixed_size":false,"maximized":false},
                "title":null,"app_id":null,"parent":"none","output":null}"#,
        )
        .expect("a null frame is a valid DTO");
        assert_eq!(window.frame, None);

        let output: KWinOutputDto = serde_json::from_str(
            r#"{"id":1,"name":"DP-1","geometry":null,"work_area":null,"scale":1.25,"primary":true}"#,
        )
        .expect("a null geometry is a valid DTO");
        assert_eq!(output.geometry, None);
        assert_eq!(output.scale, Some(WireScale(1.25)));
    }

    #[test]
    fn an_applied_reply_with_an_observed_state_decodes_to_applied_state() {
        let state: OperationReply = serde_json::from_str(
            r#"{"status":"applied","detail":{"operation_id":3,"observed_frame":null,"observed_state":{"kind":"workspace","workspace_id":2},"unchanged":true}}"#,
        )
        .expect("a decodable reply");
        assert_eq!(
            state,
            OperationReply::AppliedState {
                operation_id: 3,
                observed: Observation::Workspace { workspace_id: 2 },
                unchanged: true,
            }
        );
        let unflagged: OperationReply = serde_json::from_str(
            r#"{"status":"applied","detail":{"operation_id":3,"observed_frame":null,"observed_state":{"kind":"workspace","workspace_id":2}}}"#,
        )
        .expect("a decodable reply");
        assert!(matches!(
            unflagged,
            OperationReply::AppliedState {
                unchanged: false,
                ..
            }
        ));
    }

    /// `floating` and `fullscreen` are not wire operations, so the request is refused
    /// as unsupported before it can reach the script.
    #[test]
    fn floating_and_fullscreen_are_refused_as_unsupported_on_the_wire() {
        for action in ["fullscreen", "floating", "unfullscreen", "float"] {
            let command = serde_json::json!({"op": "set_window_state", "payload": {
                "epoch": 1, "operation_id": 1, "window_id": 10, "action": action}});
            assert!(
                serde_json::from_value::<KWinCommand>(command).is_err(),
                "{action}"
            );
        }
    }

    #[test]
    fn an_applied_reply_with_both_a_frame_and_a_state_confirms_nothing() {
        let wire = WireOperationResult::Applied {
            operation_id: 5,
            observed_frame: Some(WireRect::new(0, 0, 10, 10)),
            signal_monotonic_us: None,
            observed_state: Some(Observation::Focus { window_id: Some(3) }),
            unchanged: false,
        };
        assert_eq!(
            OperationReply::from(wire),
            OperationReply::Applied {
                operation_id: 5,
                observed_frame: None,
                signal_monotonic_us: None
            }
        );
    }

    #[test]
    fn a_disappeared_window_is_reported_to_the_core_as_gone() {
        let event = KWinEvent::WindowDisappeared {
            seq: 4,
            epoch: 1,
            window_id: 77,
            window_type: WireWindowType::Normal,
        };
        assert_eq!(event.effect(), EventEffect::Disappeared { window: 77 });
    }
}
