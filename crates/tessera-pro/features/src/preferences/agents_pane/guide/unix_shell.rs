// SPDX-License-Identifier: Elastic-2.0
//! The commands that the user copies, run by the shell of the system. A stand-in for each client
//! writes down what it is started with.
use super::{AgentsPaneModel, Client, Platform};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use tessera_backend_test_support::assert_eq;

/// Writes at `path` a program that keeps its arguments, one on each line, in the home folder.
fn stand_in(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let script = "#!/bin/sh\nprintf '%s\\n' \"${0##*/}\" \"$@\" > \"$HOME/started\"\n";
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn the_copied_commands_start_each_client_with_the_program_as_one_argument() {
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    stand_in(&bin.join("claude"));
    stand_in(&bin.join("codex"));
    // Every character that a shell could take for its own.
    let program = home
        .path()
        .join("My \"Apps\" & $HOME `x`; it's (new)/tessera");
    stand_in(&program);
    let program = program.to_str().unwrap();
    let pane = AgentsPaneModel {
        program: program.to_owned(),
    };
    let started = |text: &str| {
        let output = Command::new("/bin/sh")
            .args(["-c", text])
            .env_clear()
            .env("PATH", &bin)
            .env("HOME", home.path())
            .current_dir(home.path())
            .output()
            .expect("the shell starts");
        assert!(output.status.success(), "{text}: {output:?}");
        let file = home.path().join("started");
        let lines = std::fs::read_to_string(&file).expect("the client was started");
        std::fs::remove_file(file).unwrap();
        lines.lines().map(str::to_owned).collect::<Vec<_>>()
    };

    for os in [Platform::Linux, Platform::MacOs] {
        for (client, name, options) in [
            (Client::Claude, "claude", &["--scope", "user"][..]),
            (Client::Codex, "codex", &[]),
        ] {
            let guide = client.guide(&pane, os, false);
            let mut expected = vec![name, "mcp", "add"];
            expected.extend(options);
            expected.extend(["tessera", program, "mcp"]);
            assert_eq!(started(&guide.text.unwrap()), expected);
            assert_eq!(started(guide.check.unwrap()), [name, "mcp", "list"]);
        }
        let guide = Client::Other.guide(&pane, os, false);
        assert_eq!(started(&guide.text.unwrap()), ["tessera", "mcp"]);
    }
}
