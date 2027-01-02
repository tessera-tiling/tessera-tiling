// SPDX-License-Identifier: GPL-3.0-or-later
//! Executes the shipped extension (`extension.js` and the modules it imports) under `node` against
//! fake Shell objects (`tests/js/ops_*.mjs`, `tests/ops.mjs`): focus, workspace, move-to-workspace,
//! sticky and move/resize answer with the state read back, frames leave asynchronously, events
//! carry their epoch and seq, snapshots and inspection report the Shell's geometry, admission and
//! the socket path are guarded, and the extension enforces the policy this crate owns (protocol
//! version, refusal reasons, operations, limits). Node is required to run these tests.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tessera_backend_bridge::WireRect;
use tessera_backend_gnome::hotkeys::GnomeHotkeyDto;
use tessera_backend_gnome::integrity::SHIPPED_EXTENSION_FILES;
use tessera_backend_gnome::protocol::{
    GnomeCommand, HandshakePayload, PROTOCOL_VERSION, WindowStateAction, extension_policy,
};

const SCRIPTS: [&str; 7] = [
    "ops_state",
    "ops_move_resize",
    "ops_output",
    "ops_socket",
    "ops_events",
    "ops_geometry",
    "ops_auth",
];

fn manifest() -> PathBuf {
    crate::support::manifest_dir()
}

/// Runs `script` under node with the wire version of this build.
fn node(script: &Path, args: &[PathBuf]) -> Output {
    Command::new("node")
        .arg(script)
        .args(args)
        .env("TESSERA_PROTOCOL_VERSION", PROTOCOL_VERSION.to_string())
        .env("TESSERA_EXTENSION_CONTRACT", contract().to_string())
        .output()
        .unwrap_or_else(|err| panic!("node is required to run {}: {err}", script.display()))
}

/// Every command the daemon can send, so the extension is judged on each of them. The `match`
/// makes a new command a compile error here until it is listed.
fn every_command() -> Vec<GnomeCommand> {
    let frame = WireRect::new(0, 0, 1, 1);
    let commands = vec![
        GnomeCommand::Handshake(HandshakePayload {
            protocol_version: PROTOCOL_VERSION,
            extension_uuid: String::new(),
            session_epoch: 1,
            session_token: None,
            role: None,
            supported_operations: vec![],
        }),
        GnomeCommand::RequestSnapshotPage {
            epoch: 1,
            page_index: 0,
            include_titles: false,
            include_workspace_spans: false,
            include_workspace_keys: true,
        },
        GnomeCommand::MoveResizeWindow {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            frame,
        },
        GnomeCommand::SetWindowState {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            action: WindowStateAction::PinSticky,
        },
        GnomeCommand::FocusWindow {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
        },
        GnomeCommand::ActivateWorkspace {
            epoch: 1,
            operation_id: 1,
            workspace_id: 1,
        },
        GnomeCommand::MoveWindowToWorkspace {
            epoch: 1,
            operation_id: 1,
            window_id: 1,
            workspace_id: 1,
        },
        GnomeCommand::RequestWorkspaces { epoch: 1 },
        GnomeCommand::RequestPointer { epoch: 1 },
        GnomeCommand::RequestInspection {
            epoch: 1,
            include_titles: true,
            page_index: 0,
        },
        GnomeCommand::RegisterHotkeys {
            epoch: 1,
            operation_id: 1,
            hotkeys: vec![GnomeHotkeyDto {
                id: 3,
                accelerator: "<Alt><Shift>space".into(),
            }],
        },
        GnomeCommand::UnregisterHotkeys {
            epoch: 1,
            operation_id: 1,
        },
        GnomeCommand::PublishIndicator {
            epoch: 1,
            operation_id: 1,
            indicator: serde_json::json!({
                "seq": 1,
                "button_name": "Tessera",
                "tooltip": "",
                "icon_rgba": [],
                "organizing": true,
                "items": [{
                    "id": 1,
                    "kind": "submenu",
                    "label": "Layouts",
                    "enabled": true,
                    "children": [{
                        "id": 2,
                        "kind": "radio",
                        "label": "Grid",
                        "enabled": true,
                        "checked": true,
                    }],
                }],
            }),
        },
        GnomeCommand::RemoveIndicator {
            epoch: 1,
            operation_id: 1,
        },
    ];
    for command in &commands {
        match command {
            GnomeCommand::Handshake(_)
            | GnomeCommand::RequestSnapshotPage { .. }
            | GnomeCommand::MoveResizeWindow { .. }
            | GnomeCommand::SetWindowState { .. }
            | GnomeCommand::FocusWindow { .. }
            | GnomeCommand::ActivateWorkspace { .. }
            | GnomeCommand::MoveWindowToWorkspace { .. }
            | GnomeCommand::RequestWorkspaces { .. }
            | GnomeCommand::RequestPointer { .. }
            | GnomeCommand::RequestInspection { .. }
            | GnomeCommand::RegisterHotkeys { .. }
            | GnomeCommand::UnregisterHotkeys { .. }
            | GnomeCommand::PublishIndicator { .. }
            | GnomeCommand::RemoveIndicator { .. } => {}
        }
    }
    commands
}

/// What `tests/ops.mjs` judges the extension against: the policy Rust owns and the commands the
/// daemon sends, as they are on the wire.
fn contract() -> serde_json::Value {
    serde_json::json!({
        "policy": extension_policy(),
        "resizeEvent": tessera_backend_bridge::POINTER_RESIZE_EVENT,
        "commands": every_command()
            .iter()
            .map(|command| serde_json::to_value(command).expect("a command serializes"))
            .collect::<Vec<_>>(),
    })
}

fn check(script: &str, output: &Output) {
    assert!(
        output.status.success(),
        "{script} failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn state_operations_answer_with_the_state_read_back_from_the_shell() {
    let manifest = manifest();
    for script in SCRIPTS {
        let path = manifest.join(format!("tests/js/{script}.mjs"));
        let output = node(&path, &[manifest.join("extension/extension.js")]);
        check(&format!("{script}.mjs"), &output);
    }
}

/// What the installer writes is what runs: a copy made only of the shipped files loads the
/// extension and serves commands, so a module that `extension.js` imports and this build does not
/// ship fails here instead of in the user's Shell.
#[test]
fn the_shipped_files_alone_run_the_extension() {
    let installed = tempfile::tempdir().expect("tempdir");
    for file in SHIPPED_EXTENSION_FILES {
        std::fs::write(installed.path().join(file.name), file.bytes).expect("write");
    }
    let script = manifest().join("tests/js/ops_state.mjs");
    let output = node(&script, &[installed.path().join("extension.js")]);
    check("ops_state.mjs on the shipped files alone", &output);
}

/// The extension runs inside the Shell and carries its own copy of the policy Rust owns (`policy.js`);
/// this test is what keeps the copy honest. When it fails after a change to that policy, regenerate
/// the block between the `GENERATED POLICY` markers of `policy.js` (and `metadata.json`'s
/// `protocol-version`) from `print_extension_policy`.
#[test]
fn the_extension_enforces_the_policy_rust_owns() {
    let manifest = manifest();
    let output = node(
        &manifest.join("tests/ops.mjs"),
        &[
            manifest.join("extension/extension.js"),
            manifest.join("extension/metadata.json"),
        ],
    );
    check(
        "ops.mjs (regenerate the POLICY block with `cargo test -p tessera-backend-gnome --test gnome_behavior -- --ignored --nocapture print_extension_policy`)",
        &output,
    );
}

/// A syntax error in an extension file that no test imports still breaks the extension in the Shell.
#[test]
fn every_extension_file_parses() {
    let dir = manifest().join("extension");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("extension dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "js"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no extension/*.js file found");
    for file in files {
        let output = node(Path::new("--check"), std::slice::from_ref(&file));
        check(&format!("node --check {}", file.display()), &output);
    }
}

#[test]
fn the_shipped_policy_matches_the_generated_module() {
    let shipped = include_str!("../extension/policy.js");
    let start = shipped.find("export const POLICY = ").unwrap();
    let end = shipped.find("\n// END GENERATED POLICY").unwrap();
    assert_eq!(
        &shipped[start..end],
        tessera_backend_gnome::protocol::extension_policy_module()
    );
}

/// Prints the `POLICY` block of `policy.js`; run it after a change to the policy Rust owns.
#[test]
#[ignore = "generator: run with --ignored print_extension_policy after changing the policy Rust owns"]
fn print_extension_policy() {
    println!(
        "{}",
        tessera_backend_gnome::protocol::extension_policy_module()
    );
}

/// The shipped `prelude.js` carries the DTO helpers the bridge renders, unchanged.
#[test]
fn the_shipped_prelude_carries_the_helpers_the_bridge_renders() {
    let shipped = SHIPPED_EXTENSION_FILES
        .iter()
        .find(|file| file.name == "prelude.js")
        .expect("prelude.js is shipped");
    let shipped = std::str::from_utf8(shipped.bytes).expect("prelude.js is UTF-8");
    let start = shipped
        .find("// `print_extension_prelude`")
        .and_then(|at| shipped[at..].find('\n').map(|end| at + end + 1))
        .expect("prelude.js opens the generated block");
    let end = shipped
        .find("// END GENERATED PRELUDE")
        .expect("prelude.js closes the generated block");
    assert_eq!(
        &shipped[start..end],
        tessera_backend_bridge::render_prelude_module(),
        "regenerate the block: cargo test -p tessera-backend-gnome --test js_ops -- --ignored --nocapture print_extension_prelude"
    );
}

/// Prints the generated block of `prelude.js`; run it after a change to the bridge's DTO helpers.
#[test]
#[ignore = "generator: run with --ignored print_extension_prelude after changing the shared DTO helpers"]
fn print_extension_prelude() {
    print!("{}", tessera_backend_bridge::render_prelude_module());
}
