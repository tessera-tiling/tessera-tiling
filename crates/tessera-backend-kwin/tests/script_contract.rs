// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! JS<->Rust contract for the shipped KWin script: the script this build ships (`package::main_js`)
//! runs under `node` against a fake KWin (`tests/js/contract.js`) and its replies are decoded
//! with the daemon's own types.

use std::io::Write;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use tessera_backend::{BackendOperation, OperationSet};
use tessera_backend_bridge::{WireRect, WireScale};
use tessera_backend_kwin::protocol::{
    ACCEPTED_PROTOCOL_VERSIONS, CommandKind, DENIED_CLIENT_SIDE, DENIED_FULLSCREEN,
    DENIED_UNKNOWN_WINDOW, DENIED_UNKNOWN_WORKSPACE, DENIED_WINDOW_FIXED, HelloRequest,
    KWinCommand, KWinPush, KWinResponse, Observation, OperationReply, PROTOCOL_VERSION,
    REGISTER_HOTKEYS, SCRIPT_PLUGIN_ID, UNREGISTER_HOTKEYS, WindowStateAction, WireHotkey,
    WirePoint,
};
use tessera_core::geometry::RationalScale;

use tessera_backend_test_support::add_unknown_fields;

use crate::node_script;

fn snapshot_command() -> KWinCommand {
    KWinCommand::RequestSnapshotPage {
        epoch: 7,
        page_index: 0,
        include_workspace_keys: true,
    }
}

fn set_state_of(window_id: u64, action: WindowStateAction) -> KWinCommand {
    KWinCommand::SetWindowState {
        epoch: 7,
        operation_id: 1,
        window_id,
        action,
    }
}

fn set_state(action: WindowStateAction) -> KWinCommand {
    set_state_of(1, action)
}

#[derive(Serialize)]
struct Scenario {
    world: &'static str,
    commands: Vec<KWinCommand>,
}

fn scenario(world: &'static str, commands: Vec<KWinCommand>) -> Scenario {
    Scenario { world, commands }
}

/// What `tests/js/contract.js` printed for one scenario, decoded with the daemon's types.
#[derive(Deserialize)]
struct Run {
    hello: HelloRequest,
    responses: Vec<KWinResponse>,
}

/// Runs main.js under `node` against a fake KWin: each scenario boots a fresh script, sends
/// its commands in order and returns the responses it pushed. A missing `node` fails.
fn run_script(scenarios: Vec<Scenario>) -> Vec<Run> {
    run_in(node_script::harness(&contract_js()), scenarios)
}

fn contract_js() -> std::path::PathBuf {
    node_script::manifest_dir().join("tests/js/contract.js")
}

fn run_in(node: node_script::Harness, scenarios: Vec<Scenario>) -> Vec<Run> {
    serde_json::from_value(raw_runs(node, scenarios))
        .expect("main.js replies decode as daemon types")
}

fn raw_runs(mut node: node_script::Harness, scenarios: Vec<Scenario>) -> serde_json::Value {
    let mut child = node
        .command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("`node` is required to run tests/js/contract.js");
    let input = serde_json::to_vec(&scenarios).expect("serializes");
    child
        .stdin
        .take()
        .expect("piped")
        .write_all(&input)
        .expect("node reads stdin");
    let output = child.wait_with_output().expect("node finishes");
    assert!(
        output.status.success(),
        "contract.js failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("contract.js prints the runs")
}

/// The observation and `unchanged` flag of the `index`th response.
fn only_observation(run: &Run, index: usize) -> (Observation, bool) {
    match &run.responses[index] {
        KWinResponse::OperationOutcome(OperationReply::AppliedState {
            observed,
            unchanged,
            ..
        }) => (observed.clone(), *unchanged),
        other => panic!("expected an observed state: {other:?}"),
    }
}

/// One value of every variant; `exhaustive` fails to compile when a variant is added, so the
/// samples (and with them this contract) are revisited.
fn commands() -> Vec<KWinCommand> {
    let frame = WireRect::new(0, 0, 1, 1);
    let all = vec![
        KWinCommand::RequestSnapshotPage {
            epoch: 1,
            page_index: 0,
            include_workspace_keys: true,
        },
        KWinCommand::MoveResizeWindow {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            frame,
        },
        KWinCommand::SetWindowState {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            action: WindowStateAction::Maximize,
        },
        KWinCommand::FocusWindow {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
        },
        KWinCommand::ActivateWorkspace {
            epoch: 1,
            operation_id: 1,
            workspace_id: 1,
        },
        KWinCommand::MoveWindowToWorkspace {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            workspace_id: 1,
        },
        KWinCommand::SetWindowDecoration {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            hidden: true,
        },
        KWinCommand::RegisterHotkeys {
            epoch: 1,
            operation_id: 1,
            hotkeys: vec![WireHotkey {
                id: 1,
                sequence: "Ctrl+K".to_owned(),
            }],
        },
        KWinCommand::UnregisterHotkeys {
            epoch: 1,
            operation_id: 1,
        },
    ];
    fn exhaustive(command: &KWinCommand) {
        match command {
            KWinCommand::RequestSnapshotPage { .. }
            | KWinCommand::MoveResizeWindow { .. }
            | KWinCommand::SetWindowState { .. }
            | KWinCommand::FocusWindow { .. }
            | KWinCommand::ActivateWorkspace { .. }
            | KWinCommand::MoveWindowToWorkspace { .. }
            | KWinCommand::SetWindowDecoration { .. }
            | KWinCommand::RegisterHotkeys { .. }
            | KWinCommand::UnregisterHotkeys { .. } => {}
        }
    }
    all.iter().for_each(exhaustive);
    all
}

fn wire_ops() -> Vec<String> {
    commands()
        .iter()
        .map(|command| {
            let json = serde_json::to_value(command).expect("serializes");
            json["op"].as_str().expect("tagged by op").to_owned()
        })
        .collect()
}

/// The wire tags come from serde; the typed operations cover the bridge contract.
#[test]
fn every_command_kind_has_its_wire_name_and_operations() {
    let kinds: Vec<_> = commands().iter().filter_map(KWinCommand::kind).collect();
    assert_eq!(kinds, CommandKind::ALL, "ALL follows the enum order");
    for (kind, wire) in kinds.iter().copied().zip(wire_ops()) {
        assert_eq!(kind.wire_name(), wire, "{kind:?} wire name vs serde tag");
    }
    // The shortcut commands are outside the shared list: only the script serves them.
    assert_eq!(
        wire_ops()[kinds.len()..],
        [REGISTER_HOTKEYS, UNREGISTER_HOTKEYS]
    );
    let operations = kinds
        .into_iter()
        .flat_map(CommandKind::operations)
        .copied()
        .fold(OperationSet::empty(), OperationSet::with);
    // The bridge set, plus the decoration read and set only the KWin script serves.
    assert_eq!(
        operations,
        tessera_backend_bridge::BRIDGE_OPERATIONS
            .with(BackendOperation::DecorationRead)
            .with(BackendOperation::DecorationSet)
    );
}

/// Each command advertises exactly the operations it performs. The union above stays intact
/// when two commands trade operations, so every command is pinned on its own here; the
/// daemon maps an announced command name to these operations, and a command that advertised
/// another's operation would be sent a request it never dispatches.
#[test]
fn every_command_advertises_only_its_own_operations() {
    use BackendOperation as Op;
    let expected: [(CommandKind, &[BackendOperation]); 7] = [
        (
            CommandKind::RequestSnapshotPage,
            &[
                Op::WindowEnumerate,
                Op::WindowObserve,
                Op::WindowGeometryRead,
                Op::WindowFocusRead,
                Op::OutputEnumerate,
                Op::OutputGeometryRead,
                Op::OutputObserve,
            ],
        ),
        (
            CommandKind::MoveResizeWindow,
            &[Op::WindowMove, Op::WindowResize],
        ),
        (
            CommandKind::SetWindowState,
            &[
                Op::WindowSticky,
                Op::WindowMaximize,
                Op::WindowUnmaximize,
                Op::WindowMinimize,
                Op::WindowFullscreen,
            ],
        ),
        (CommandKind::FocusWindow, &[Op::WindowFocusRequest]),
        (CommandKind::ActivateWorkspace, &[Op::WorkspaceActivate]),
        (
            CommandKind::MoveWindowToWorkspace,
            &[Op::WindowWorkspaceMove],
        ),
        (
            CommandKind::SetWindowDecoration,
            &[Op::DecorationRead, Op::DecorationSet],
        ),
    ];
    for (kind, own) in expected {
        assert_eq!(
            OperationSet::from_slice(kind.operations()),
            OperationSet::from_slice(own),
            "{kind:?} advertises its own operations",
        );
    }
    // Every command is pinned above; a new one is not covered until it is.
    let mut pinned: Vec<_> = expected.iter().map(|(kind, _)| *kind).collect();
    pinned.sort_by_key(|kind| kind.wire_name());
    let mut all: Vec<_> = CommandKind::ALL.to_vec();
    all.sort_by_key(|kind| kind.wire_name());
    assert_eq!(pinned, all, "every command kind is pinned");
}

/// Every command is announced in `Hello` (in enum order: it is the wire order) and answered
/// by a handler: none comes back as an unknown operation.
#[test]
fn the_handshake_list_is_every_command_and_main_js_dispatches_each() {
    let runs = run_script(vec![scenario("plain", commands())]);
    assert_eq!(
        runs[0].hello.supported_operations,
        [wire_ops(), vec!["window_resize_started".to_owned()]].concat(),
        "the script announces the commands and pointer resize events"
    );
    assert_eq!(
        runs[0].hello.protocol_version, PROTOCOL_VERSION,
        "the script speaks the daemon protocol version"
    );
    assert_eq!(runs[0].hello.script_plugin_id, SCRIPT_PLUGIN_ID);
    assert_eq!(runs[0].responses.len(), commands().len());
    for (command, response) in commands().iter().zip(&runs[0].responses) {
        assert!(
            !matches!(response, KWinResponse::Refused { .. }),
            "main.js announces {command:?} but does not dispatch it: {response:?}"
        );
    }
}

/// The script that 1.0.0-alpha.1 to alpha.7 and 1.0.0-beta.1 install, byte for byte as
/// `tessera-kwin-package` of beta.1 writes it. Those releases ship the same file.
pub(crate) const RELEASED_MAIN_JS: &[u8] = include_bytes!("released/main-protocol-7.js");

/// An update of Tessera leaves the script of the user in place. Every message of the released
/// script still decodes, every command of this build is one it dispatches, and it names no monitor.
#[test]
fn the_script_of_the_released_versions_still_speaks_with_this_build() {
    let node = node_script::harness_of(&contract_js(), RELEASED_MAIN_JS, 7);
    let runs = run_in(node, vec![scenario("plain", commands())]);
    assert_eq!(runs[0].hello.protocol_version, 7);
    assert!(ACCEPTED_PROTOCOL_VERSIONS.contains(&runs[0].hello.protocol_version));
    assert_eq!(runs[0].hello.script_plugin_id, SCRIPT_PLUGIN_ID);
    assert_eq!(runs[0].hello.supported_operations, wire_ops());
    assert_eq!(runs[0].responses.len(), commands().len());
    for (command, response) in commands().iter().zip(&runs[0].responses) {
        assert!(
            !matches!(response, KWinResponse::Refused { .. }),
            "the released script does not dispatch {command:?}: {response:?}"
        );
    }
    let KWinResponse::SnapshotPage(page) = &runs[0].responses[0] else {
        panic!(
            "a snapshot page answers the request: {:?}",
            runs[0].responses[0]
        );
    };
    assert_eq!(page.windows.len(), 1);
    assert_eq!(page.outputs.len(), 2);
}

/// KWin's first screen-order entry is primary; an absent order falls back to the first screen.
#[test]
fn primary_output_follows_screen_order_then_first_screen_fallback() {
    let runs = run_script(vec![
        scenario("one-screen", vec![snapshot_command()]),
        scenario("screen-order", vec![snapshot_command()]),
        scenario("no-screen-order", vec![snapshot_command()]),
        scenario("empty-screen-order", vec![snapshot_command()]),
        scenario("no-screens", vec![snapshot_command()]),
    ]);
    let outputs = |run: &Run| {
        let KWinResponse::SnapshotPage(page) = &run.responses[0] else {
            panic!("the snapshot page is the response");
        };
        page.outputs
            .iter()
            .map(|output| (output.name.clone(), output.primary))
            .collect::<Vec<_>>()
    };
    assert_eq!(outputs(&runs[0]), [("A".to_owned(), true)]);
    assert_eq!(
        outputs(&runs[1]),
        [("A".to_owned(), false), ("B".to_owned(), true)]
    );
    for run in &runs[2..4] {
        assert_eq!(
            outputs(run),
            [("A".to_owned(), true), ("B".to_owned(), false)]
        );
    }
    assert!(outputs(&runs[4]).is_empty());
}
/// A script of a later release may say more: what this build does not know is ignored.
#[test]
fn a_field_of_a_later_release_is_ignored() {
    let runs = raw_runs(
        node_script::harness(&contract_js()),
        vec![scenario("plain", commands())],
    );
    let responses = runs[0]["responses"].as_array().expect("the responses");
    let event = serde_json::json!({"kind": "event", "frame": {"event": "window_frame_changed", "payload": {
        "seq": 1, "epoch": 7, "window_id": 1, "window_type": "normal", "frame": {"x": 0, "y": 0, "width": 1, "height": 1}}}});
    let pushes = responses.iter().map(|response| {
        serde_json::json!({"kind": "response", "frame": {"epoch": 7, "response": response}})
    });
    for push in pushes.chain([event]) {
        let mut later = push.clone();
        add_unknown_fields(&mut later);
        let read = |frame| serde_json::from_value::<KWinPush>(frame).expect("a readable push");
        assert_eq!(read(later), read(push));
    }
}

/// Targets main.js cannot act on are refused with the reasons the protocol module names.
#[test]
fn the_unknown_target_denial_reasons_match_the_protocol_module() {
    let unknown_window = [
        KWinCommand::MoveResizeWindow {
            epoch: 7,
            operation_id: 1,
            window_id: 99,
            frame: WireRect::new(0, 0, 1, 1),
        },
        set_state_of(99, WindowStateAction::Maximize),
        set_state_of(99, WindowStateAction::PinSticky),
        KWinCommand::FocusWindow {
            epoch: 7,
            operation_id: 1,
            window_id: 99,
        },
        set_decoration_of(99, true),
    ];
    let unknown_workspace = [
        KWinCommand::ActivateWorkspace {
            epoch: 7,
            operation_id: 1,
            workspace_id: 99,
        },
        KWinCommand::MoveWindowToWorkspace {
            epoch: 7,
            operation_id: 1,
            window_id: 1,
            workspace_id: 99,
        },
    ];
    let resize = KWinCommand::MoveResizeWindow {
        epoch: 7,
        operation_id: 1,
        window_id: 1,
        frame: WireRect::new(0, 0, 1, 1),
    };
    let runs = run_script(vec![
        scenario("plain", unknown_window.to_vec()),
        scenario("plain", unknown_workspace.to_vec()),
        scenario("fixed", vec![resize.clone()]),
        scenario("fullscreen", vec![resize]),
    ]);
    let reasons = |run: &Run| -> Vec<String> {
        run.responses
            .iter()
            .map(|response| match response {
                KWinResponse::OperationOutcome(OperationReply::Denied { reason, .. }) => {
                    reason.clone()
                }
                other => panic!("expected a denial: {other:?}"),
            })
            .collect()
    };
    assert_eq!(reasons(&runs[0]), [DENIED_UNKNOWN_WINDOW; 5]);
    assert_eq!(reasons(&runs[1]), [DENIED_UNKNOWN_WORKSPACE; 2]);
    assert_eq!(reasons(&runs[2]), [DENIED_WINDOW_FIXED]);
    assert_eq!(reasons(&runs[3]), [DENIED_FULLSCREEN]);
}

#[test]
fn a_partial_maximize_is_removed_before_a_geometry_write() {
    let target = WireRect::new(20, 30, 90, 80);
    for world in ["maximized-horizontal", "maximized-vertical"] {
        let run = run_script(vec![scenario(
            world,
            vec![KWinCommand::MoveResizeWindow {
                epoch: 7,
                operation_id: 1,
                window_id: 1,
                frame: target,
            }],
        )]);
        let KWinResponse::OperationOutcome(OperationReply::Applied {
            observed_frame: Some(observed),
            ..
        }) = &run[0].responses[0]
        else {
            panic!(
                "{world}: expected frame observation: {:?}",
                run[0].responses
            );
        };
        assert_eq!(*observed, target, "{world}");
    }
}

#[test]
fn tiling_to_the_maximized_frame_does_not_keep_the_restore_size() {
    assert_tiling_at_maximized_size(WireRect::new(0, 0, 100, 100));
}

#[test]
fn tiling_at_the_maximized_size_on_another_output_keeps_the_requested_frame() {
    assert_tiling_at_maximized_size(WireRect::new(100, 0, 100, 100));
}

fn assert_tiling_at_maximized_size(target: WireRect) {
    let run = run_script(vec![scenario(
        "maximized-full",
        vec![KWinCommand::MoveResizeWindow {
            epoch: 7,
            operation_id: 1,
            window_id: 1,
            frame: target,
        }],
    )]);
    let [
        KWinResponse::OperationOutcome(OperationReply::Applied {
            observed_frame: Some(observed),
            ..
        }),
    ] = run[0].responses.as_slice()
    else {
        panic!("expected one observed frame: {:?}", run[0].responses);
    };
    assert_eq!(*observed, target);
}

/// Every window-state action is handled: none answers `unsupported`, and each reads back the
/// state it was meant to reach.
#[test]
fn the_window_state_actions_match() {
    let cases = [
        (
            WindowStateAction::Maximize,
            Observation::WindowState {
                maximized: true,
                minimized: false,
            },
        ),
        (
            WindowStateAction::Unmaximize,
            Observation::WindowState {
                maximized: false,
                minimized: false,
            },
        ),
        (
            WindowStateAction::Minimize,
            Observation::WindowState {
                maximized: false,
                minimized: true,
            },
        ),
        (
            WindowStateAction::PinSticky,
            Observation::Sticky {
                on_all_workspaces: true,
            },
        ),
        (
            WindowStateAction::UnpinSticky,
            Observation::Sticky {
                on_all_workspaces: false,
            },
        ),
        (
            WindowStateAction::EnterFullscreen,
            Observation::Fullscreen { fullscreen: true },
        ),
        (
            WindowStateAction::ExitFullscreen,
            Observation::Fullscreen { fullscreen: false },
        ),
    ];
    let scenarios = cases
        .iter()
        .map(|(action, _)| scenario("plain", vec![set_state(*action)]))
        .collect();
    for (run, (action, want)) in run_script(scenarios).iter().zip(&cases) {
        assert_eq!(&only_observation(run, 0).0, want, "{action:?}");
    }
}

/// The shared output contract is in `tests/support/script_behavior.rs`; this test pins that a
/// device pixel ratio becomes an exact scale and a missing one is unavailable, never 1x.
#[test]
fn main_js_sends_the_raw_scale_and_no_scale_for_a_missing_ratio() {
    let runs = run_script(vec![scenario("plain", vec![snapshot_command()])]);
    let Some(KWinResponse::SnapshotPage(page)) = runs[0].responses.first() else {
        panic!(
            "a snapshot page answers the request: {:?}",
            runs[0].responses
        );
    };
    let scales: Vec<_> = page
        .outputs
        .iter()
        .map(|output| output.scale.and_then(WireScale::to_scale))
        .collect();
    assert_eq!(scales, [Some(RationalScale::new(5, 4).unwrap()), None]);
    assert_eq!(page.workspace_keys, ["d1", "d2"]);
}

/// The first page carries `workspace.cursorPos` as the whole-pixel point the daemon decodes,
/// negative coordinates included (a monitor left of or above the origin).
#[test]
fn main_js_reports_the_cursor_position_on_the_first_page() {
    let runs = run_script(vec![scenario("plain", vec![snapshot_command()])]);
    let Some(KWinResponse::SnapshotPage(page)) = runs[0].responses.first() else {
        panic!(
            "a snapshot page answers the request: {:?}",
            runs[0].responses
        );
    };
    assert_eq!(page.pointer, Some(WirePoint { x: 640, y: -12 }));
}

/// Each state operation answers with the observation the daemon decodes (the typed decode
/// rejects an unknown kind or field); `unchanged` is what turns a repeat into a NoOp.
#[test]
fn main_js_replies_with_the_observation_each_state_operation_decodes() {
    let focus = KWinCommand::FocusWindow {
        epoch: 7,
        operation_id: 1,
        window_id: 1,
    };
    let activate = KWinCommand::ActivateWorkspace {
        epoch: 7,
        operation_id: 1,
        workspace_id: 2,
    };
    let move_to = KWinCommand::MoveWindowToWorkspace {
        epoch: 7,
        operation_id: 1,
        window_id: 1,
        workspace_id: 2,
    };
    let expected = [
        (focus, Observation::Focus { window_id: Some(1) }),
        (activate, Observation::Workspace { workspace_id: 2 }),
        (
            move_to,
            Observation::WindowWorkspaces {
                workspace_ids: vec![2],
            },
        ),
        (
            set_state(WindowStateAction::PinSticky),
            Observation::Sticky {
                on_all_workspaces: true,
            },
        ),
        (
            set_state(WindowStateAction::Maximize),
            Observation::WindowState {
                maximized: true,
                minimized: false,
            },
        ),
        (
            set_state(WindowStateAction::EnterFullscreen),
            Observation::Fullscreen { fullscreen: true },
        ),
        (
            set_decoration(true),
            Observation::Decoration {
                hidden: true,
                ours: true,
            },
        ),
    ];
    // Fails to compile when a kind is added, so the samples above are revisited.
    fn exhaustive(observation: &Observation) {
        match observation {
            Observation::Focus { .. }
            | Observation::Workspace { .. }
            | Observation::WindowWorkspaces { .. }
            | Observation::Sticky { .. }
            | Observation::Fullscreen { .. }
            | Observation::WindowState { .. }
            | Observation::Decoration { .. } => {}
        }
    }
    let scenarios = expected
        .iter()
        .map(|(command, _)| scenario("framed", vec![command.clone()]))
        .collect();
    for (run, (_, want)) in run_script(scenarios).iter().zip(&expected) {
        exhaustive(want);
        assert_eq!(&only_observation(run, 0).0, want);
    }
    let twice = run_script(vec![scenario(
        "plain",
        vec![
            set_state(WindowStateAction::Maximize),
            set_state(WindowStateAction::Maximize),
        ],
    )]);
    assert!(!only_observation(&twice[0], 0).1, "first maximize changes");
    assert!(only_observation(&twice[0], 1).1, "a repeat is `unchanged`");
}

fn set_decoration_of(window_id: u64, hidden: bool) -> KWinCommand {
    KWinCommand::SetWindowDecoration {
        epoch: 7,
        operation_id: 1,
        window_id,
        hidden,
    }
}

fn set_decoration(hidden: bool) -> KWinCommand {
    set_decoration_of(1, hidden)
}

fn decoration(hidden: bool, ours: bool) -> Observation {
    Observation::Decoration { hidden, ours }
}

/// The border is read back from KWin, never assumed: a hide and a restore of a window Tessera
/// decorated and undecorated report what KWin holds, a repeat is `unchanged`, a window that
/// draws its own title bar is refused, a window that was bare before is left
/// bare, and a full-screen window is refused before any write.
#[test]
fn main_js_reads_the_border_back_after_a_decoration_request() {
    let runs = run_script(vec![
        scenario(
            "framed",
            vec![
                set_decoration(true),
                set_decoration(true),
                set_decoration(false),
                set_decoration(false),
            ],
        ),
        scenario("clientside", vec![set_decoration(true)]),
        scenario("bare", vec![set_decoration(true), set_decoration(false)]),
        scenario(
            "fullscreen",
            vec![set_decoration(true), set_decoration(false)],
        ),
    ]);
    let observed = |run: usize, index: usize| only_observation(&runs[run], index);
    assert_eq!(observed(0, 0), (decoration(true, true), false));
    assert_eq!(observed(0, 1), (decoration(true, true), true));
    assert_eq!(observed(0, 2), (decoration(false, false), false));
    assert_eq!(observed(0, 3), (decoration(false, false), true));
    let KWinResponse::OperationOutcome(OperationReply::Denied { reason, .. }) =
        &runs[1].responses[0]
    else {
        panic!("a client-side hide is denied: {:?}", runs[1].responses[0]);
    };
    assert_eq!(reason, DENIED_CLIENT_SIDE);
    assert_eq!(observed(2, 0), (decoration(true, false), true));
    assert_eq!(observed(2, 1), (decoration(true, false), true));
    let KWinResponse::OperationOutcome(OperationReply::Denied { reason, .. }) =
        &runs[3].responses[0]
    else {
        panic!("a full-screen hide is denied: {:?}", runs[3].responses[0]);
    };
    assert_eq!(reason, DENIED_FULLSCREEN);
    // Nothing to give back: the restore of a window never hidden answers, unchanged.
    assert_eq!(observed(3, 1), (decoration(false, false), true));
}

#[test]
fn primary_output_follows_the_neutral_selector() {
    let mut script = tessera_backend_kwin::package::main_js().to_vec();
    script.extend_from_slice(
        b"\nfunction selectPrimaryOutput(order, screens) { return screens[1]; }\n",
    );
    let node = node_script::harness_of(&contract_js(), &script, PROTOCOL_VERSION);
    let runs = run_in(node, vec![scenario("plain", vec![snapshot_command()])]);
    let KWinResponse::SnapshotPage(page) = &runs[0].responses[0] else {
        panic!("the snapshot page is the response");
    };
    assert_eq!(
        page.outputs
            .iter()
            .map(|output| output.primary)
            .collect::<Vec<_>>(),
        [false, true]
    );
}
